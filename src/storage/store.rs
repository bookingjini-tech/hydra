#![allow(dead_code)]

use crate::model::{LogRecord, Service, Span};
use crate::storage::backend::{LogQuery, StorageBackend, TraceQuery};
use crate::storage::memory::MemoryBackend;
use std::sync::Arc;

/// Thread-safe store that wraps a StorageBackend
#[derive(Clone)]
pub struct Store {
    backend: Arc<dyn StorageBackend>,
}

impl Store {
    /// Create a new store with the default MemoryBackend
    pub fn new() -> Self {
        Self {
            backend: Arc::new(MemoryBackend::new()),
        }
    }

    /// Create a store with a specific backend
    pub fn with_backend(backend: Arc<dyn StorageBackend>) -> Self {
        Self { backend }
    }

    /// Get the underlying backend (for flush on shutdown, etc.)
    pub fn backend(&self) -> &Arc<dyn StorageBackend> {
        &self.backend
    }

    pub fn insert_span(&self, span: Span) {
        let backend = self.backend.clone();
        tokio::spawn(async move {
            if let Err(e) = backend.insert_span(span).await {
                tracing::error!("Failed to insert span: {}", e);
            }
        });
    }

    pub fn insert_log(&self, log: LogRecord) {
        let backend = self.backend.clone();
        tokio::spawn(async move {
            if let Err(e) = backend.insert_log(log).await {
                tracing::error!("Failed to insert log: {}", e);
            }
        });
    }

    pub async fn get_recent_spans(&self, limit: usize) -> Vec<Span> {
        let query = TraceQuery {
            service: None,
            from: None,
            to: None,
            limit,
            min_duration_ms: None,
            status_error: None,
        };
        self.backend.query_traces(query).await.unwrap_or_default()
    }

    pub async fn get_recent_logs(&self, limit: usize) -> Vec<LogRecord> {
        let query = LogQuery {
            service: None,
            from: None,
            to: None,
            limit,
            severity: None,
            trace_id: None,
            search: None,
        };
        self.backend.query_logs(query).await.unwrap_or_default()
    }

    pub async fn query_traces(&self, query: TraceQuery) -> Vec<Span> {
        self.backend.query_traces(query).await.unwrap_or_default()
    }

    pub async fn query_logs(&self, query: LogQuery) -> Vec<LogRecord> {
        self.backend.query_logs(query).await.unwrap_or_default()
    }

    pub async fn get_trace(&self, trace_id: &str) -> Option<Vec<Span>> {
        self.backend.get_trace(trace_id).await.ok().flatten()
    }

    pub async fn get_logs_for_trace(&self, trace_id: &str) -> Vec<LogRecord> {
        self.backend.get_logs_for_trace(trace_id).await.unwrap_or_default()
    }

    pub async fn get_services(&self) -> Vec<Service> {
        self.backend.get_services().await.unwrap_or_default()
    }

    pub async fn get_service(&self, name: &str) -> Option<Service> {
        self.backend.get_service(name).await.ok().flatten()
    }

    pub async fn flush(&self) -> anyhow::Result<()> {
        self.backend.flush().await
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SpanKind, SpanStatus, StatusCode, Severity};
    use chrono::Utc;
    use std::collections::HashMap;

    fn make_span(trace_id: &str, span_id: &str, service: &str, is_error: bool) -> Span {
        Span {
            trace_id: trace_id.to_string(),
            span_id: span_id.to_string(),
            parent_span_id: None,
            name: "test-span".to_string(),
            service_name: service.to_string(),
            kind: SpanKind::Server,
            start_time: Utc::now(),
            end_time: Utc::now(),
            duration_ms: 10.0,
            status: SpanStatus {
                code: if is_error {
                    StatusCode::Error
                } else {
                    StatusCode::Ok
                },
                message: None,
            },
            attributes: HashMap::new(),
        }
    }

    fn make_log(service: &str, severity: Severity, trace_id: Option<&str>) -> LogRecord {
        LogRecord {
            timestamp: Utc::now(),
            service_name: service.to_string(),
            severity,
            body: "test log message".to_string(),
            trace_id: trace_id.map(|s| s.to_string()),
            span_id: None,
            attributes: HashMap::new(),
        }
    }

    #[tokio::test]
    async fn test_insert_and_retrieve_span() {
        let store = Store::new();
        let span = make_span("trace-1", "span-1", "api-gateway", false);

        store.insert_span(span.clone());
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        let spans = store.get_recent_spans(10).await;
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].trace_id, "trace-1");
    }

    #[tokio::test]
    async fn test_insert_and_retrieve_log() {
        let store = Store::new();
        let log = make_log("api-gateway", Severity::Info, None);

        store.insert_log(log);
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        let logs = store.get_recent_logs(10).await;
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].service_name, "api-gateway");
    }

    #[tokio::test]
    async fn test_service_auto_discovery() {
        let store = Store::new();

        store.insert_span(make_span("t1", "s1", "service-a", false));
        store.insert_span(make_span("t2", "s2", "service-b", false));
        store.insert_log(make_log("service-a", Severity::Info, None));
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        let services = store.get_services().await;
        assert_eq!(services.len(), 2);

        let svc_a = store.get_service("service-a").await.unwrap();
        assert_eq!(svc_a.span_count, 1);
        assert_eq!(svc_a.log_count, 1);
    }

    #[tokio::test]
    async fn test_error_counting() {
        let store = Store::new();

        store.insert_span(make_span("t1", "s1", "api", false));
        store.insert_span(make_span("t2", "s2", "api", true)); // error
        store.insert_log(make_log("api", Severity::Error, None)); // error
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        let svc = store.get_service("api").await.unwrap();
        assert_eq!(svc.span_count, 2);
        assert_eq!(svc.error_count, 2); // 1 span error + 1 log error
    }

    #[tokio::test]
    async fn test_trace_lookup() {
        let store = Store::new();

        store.insert_span(make_span("trace-abc", "span-1", "svc", false));
        store.insert_span(make_span("trace-abc", "span-2", "svc", false));
        store.insert_span(make_span("trace-xyz", "span-3", "svc", false));
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        let trace = store.get_trace("trace-abc").await.unwrap();
        assert_eq!(trace.len(), 2);

        assert!(store.get_trace("nonexistent").await.is_none());
    }

    #[tokio::test]
    async fn test_logs_for_trace() {
        let store = Store::new();

        store.insert_log(make_log("svc", Severity::Info, Some("trace-123")));
        store.insert_log(make_log("svc", Severity::Warn, Some("trace-123")));
        store.insert_log(make_log("svc", Severity::Info, Some("trace-456")));
        store.insert_log(make_log("svc", Severity::Info, None));
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        let logs = store.get_logs_for_trace("trace-123").await;
        assert_eq!(logs.len(), 2);
    }

    #[tokio::test]
    async fn test_recent_order_newest_first() {
        let store = Store::new();

        store.insert_span(make_span("t1", "first", "svc", false));
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        store.insert_span(make_span("t2", "second", "svc", false));
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        store.insert_span(make_span("t3", "third", "svc", false));
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        let spans = store.get_recent_spans(10).await;
        assert_eq!(spans[0].span_id, "third");
        assert_eq!(spans[1].span_id, "second");
        assert_eq!(spans[2].span_id, "first");
    }

    #[tokio::test]
    async fn test_limit_parameter() {
        let store = Store::new();

        for i in 0..10 {
            store.insert_span(make_span(&format!("t{}", i), &format!("s{}", i), "svc", false));
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        let spans = store.get_recent_spans(3).await;
        assert_eq!(spans.len(), 3);
    }
}

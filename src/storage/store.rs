#![allow(dead_code)]

use crate::model::{LogRecord, Service, Severity, Span, StatusCode};
use crate::storage::RingBuffer;
use chrono::Utc;
use dashmap::DashMap;
use parking_lot::RwLock;
use std::sync::Arc;

const MAX_SPANS: usize = 10_000;
const MAX_LOGS: usize = 50_000;

/// Thread-safe in-memory store
#[derive(Clone)]
pub struct Store {
    inner: Arc<StoreInner>,
}

struct StoreInner {
    spans: RwLock<RingBuffer<Span>>,
    logs: RwLock<RingBuffer<LogRecord>>,
    services: DashMap<String, Service>,
    /// trace_id -> spans for quick lookup
    traces: DashMap<String, Vec<Span>>,
}

impl Store {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(StoreInner {
                spans: RwLock::new(RingBuffer::new(MAX_SPANS)),
                logs: RwLock::new(RingBuffer::new(MAX_LOGS)),
                services: DashMap::new(),
                traces: DashMap::new(),
            }),
        }
    }

    pub fn insert_span(&self, span: Span) {
        let service_name = span.service_name.clone();
        let trace_id = span.trace_id.clone();
        let is_error = span.status.code == StatusCode::Error;

        // Update service stats
        self.inner
            .services
            .entry(service_name.clone())
            .and_modify(|s| {
                s.last_seen = Utc::now();
                s.span_count += 1;
                if is_error {
                    s.error_count += 1;
                }
            })
            .or_insert_with(|| {
                let mut svc = Service::new(service_name);
                svc.span_count = 1;
                if is_error {
                    svc.error_count = 1;
                }
                svc
            });

        // Add to trace index
        self.inner
            .traces
            .entry(trace_id)
            .or_default()
            .push(span.clone());

        // Add to ring buffer
        self.inner.spans.write().push(span);
    }

    pub fn insert_log(&self, log: LogRecord) {
        let service_name = log.service_name.clone();
        let is_error = log.severity >= Severity::Error;

        // Update service stats
        self.inner
            .services
            .entry(service_name.clone())
            .and_modify(|s| {
                s.last_seen = Utc::now();
                s.log_count += 1;
                if is_error {
                    s.error_count += 1;
                }
            })
            .or_insert_with(|| {
                let mut svc = Service::new(service_name);
                svc.log_count = 1;
                if is_error {
                    svc.error_count = 1;
                }
                svc
            });

        self.inner.logs.write().push(log);
    }

    pub fn get_recent_spans(&self, limit: usize) -> Vec<Span> {
        self.inner
            .spans
            .read()
            .to_vec_rev()
            .into_iter()
            .take(limit)
            .collect()
    }

    pub fn get_recent_logs(&self, limit: usize) -> Vec<LogRecord> {
        self.inner
            .logs
            .read()
            .to_vec_rev()
            .into_iter()
            .take(limit)
            .collect()
    }

    pub fn get_trace(&self, trace_id: &str) -> Option<Vec<Span>> {
        self.inner.traces.get(trace_id).map(|v| v.clone())
    }

    pub fn get_logs_for_trace(&self, trace_id: &str) -> Vec<LogRecord> {
        self.inner
            .logs
            .read()
            .iter()
            .filter(|log| log.trace_id.as_deref() == Some(trace_id))
            .cloned()
            .collect()
    }

    pub fn get_services(&self) -> Vec<Service> {
        self.inner
            .services
            .iter()
            .map(|entry| entry.value().clone())
            .collect()
    }

    pub fn get_service(&self, name: &str) -> Option<Service> {
        self.inner.services.get(name).map(|s| s.clone())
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
    use crate::model::{SpanKind, SpanStatus};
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

    #[test]
    fn test_insert_and_retrieve_span() {
        let store = Store::new();
        let span = make_span("trace-1", "span-1", "api-gateway", false);

        store.insert_span(span.clone());

        let spans = store.get_recent_spans(10);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].trace_id, "trace-1");
    }

    #[test]
    fn test_insert_and_retrieve_log() {
        let store = Store::new();
        let log = make_log("api-gateway", Severity::Info, None);

        store.insert_log(log);

        let logs = store.get_recent_logs(10);
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].service_name, "api-gateway");
    }

    #[test]
    fn test_service_auto_discovery() {
        let store = Store::new();

        store.insert_span(make_span("t1", "s1", "service-a", false));
        store.insert_span(make_span("t2", "s2", "service-b", false));
        store.insert_log(make_log("service-a", Severity::Info, None));

        let services = store.get_services();
        assert_eq!(services.len(), 2);

        let svc_a = store.get_service("service-a").unwrap();
        assert_eq!(svc_a.span_count, 1);
        assert_eq!(svc_a.log_count, 1);
    }

    #[test]
    fn test_error_counting() {
        let store = Store::new();

        store.insert_span(make_span("t1", "s1", "api", false));
        store.insert_span(make_span("t2", "s2", "api", true)); // error
        store.insert_log(make_log("api", Severity::Error, None)); // error

        let svc = store.get_service("api").unwrap();
        assert_eq!(svc.span_count, 2);
        assert_eq!(svc.error_count, 2); // 1 span error + 1 log error
    }

    #[test]
    fn test_trace_lookup() {
        let store = Store::new();

        store.insert_span(make_span("trace-abc", "span-1", "svc", false));
        store.insert_span(make_span("trace-abc", "span-2", "svc", false));
        store.insert_span(make_span("trace-xyz", "span-3", "svc", false));

        let trace = store.get_trace("trace-abc").unwrap();
        assert_eq!(trace.len(), 2);

        assert!(store.get_trace("nonexistent").is_none());
    }

    #[test]
    fn test_logs_for_trace() {
        let store = Store::new();

        store.insert_log(make_log("svc", Severity::Info, Some("trace-123")));
        store.insert_log(make_log("svc", Severity::Warn, Some("trace-123")));
        store.insert_log(make_log("svc", Severity::Info, Some("trace-456")));
        store.insert_log(make_log("svc", Severity::Info, None));

        let logs = store.get_logs_for_trace("trace-123");
        assert_eq!(logs.len(), 2);
    }

    #[test]
    fn test_recent_order_newest_first() {
        let store = Store::new();

        store.insert_span(make_span("t1", "first", "svc", false));
        store.insert_span(make_span("t2", "second", "svc", false));
        store.insert_span(make_span("t3", "third", "svc", false));

        let spans = store.get_recent_spans(10);
        assert_eq!(spans[0].span_id, "third");
        assert_eq!(spans[1].span_id, "second");
        assert_eq!(spans[2].span_id, "first");
    }

    #[test]
    fn test_limit_parameter() {
        let store = Store::new();

        for i in 0..10 {
            store.insert_span(make_span(&format!("t{}", i), &format!("s{}", i), "svc", false));
        }

        let spans = store.get_recent_spans(3);
        assert_eq!(spans.len(), 3);
    }
}

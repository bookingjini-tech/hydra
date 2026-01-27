//! In-memory storage backend

use crate::model::{LogRecord, Service, Severity, Span, StatusCode};
use crate::storage::backend::{LogQuery, StorageBackend, StorageStats, TraceQuery};
use crate::storage::RingBuffer;
use anyhow::Result;
use async_trait::async_trait;
use chrono::Utc;
use dashmap::DashMap;
use parking_lot::RwLock;
use std::sync::Arc;

const MAX_SPANS: usize = 10_000;
const MAX_LOGS: usize = 50_000;

/// In-memory storage backend using ring buffers
#[derive(Clone)]
pub struct MemoryBackend {
    inner: Arc<MemoryInner>,
}

struct MemoryInner {
    spans: RwLock<RingBuffer<Span>>,
    logs: RwLock<RingBuffer<LogRecord>>,
    services: DashMap<String, Service>,
    traces: DashMap<String, Vec<Span>>,
}

impl MemoryBackend {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(MemoryInner {
                spans: RwLock::new(RingBuffer::new(MAX_SPANS)),
                logs: RwLock::new(RingBuffer::new(MAX_LOGS)),
                services: DashMap::new(),
                traces: DashMap::new(),
            }),
        }
    }
    
    fn update_service_for_span(&self, span: &Span) {
        let service_name = span.service_name.clone();
        let is_error = span.status.code == StatusCode::Error;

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
    }
    
    fn update_service_for_log(&self, log: &LogRecord) {
        let service_name = log.service_name.clone();
        let is_error = log.severity >= Severity::Error;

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
    }
}

impl Default for MemoryBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl StorageBackend for MemoryBackend {
    async fn insert_span(&self, span: Span) -> Result<()> {
        let trace_id = span.trace_id.clone();
        
        // Update service stats
        self.update_service_for_span(&span);
        
        // Add to trace index
        self.inner
            .traces
            .entry(trace_id)
            .or_default()
            .push(span.clone());
        
        // Add to ring buffer
        self.inner.spans.write().push(span);
        
        Ok(())
    }
    
    async fn insert_spans(&self, spans: Vec<Span>) -> Result<()> {
        for span in spans {
            self.insert_span(span).await?;
        }
        Ok(())
    }
    
    async fn insert_log(&self, log: LogRecord) -> Result<()> {
        // Update service stats
        self.update_service_for_log(&log);
        
        // Add to ring buffer
        self.inner.logs.write().push(log);
        
        Ok(())
    }
    
    async fn insert_logs(&self, logs: Vec<LogRecord>) -> Result<()> {
        for log in logs {
            self.insert_log(log).await?;
        }
        Ok(())
    }
    
    async fn query_traces(&self, query: TraceQuery) -> Result<Vec<Span>> {
        let spans = self.inner.spans.read();
        let limit = if query.limit == 0 { 100 } else { query.limit };
        
        let result: Vec<Span> = spans
            .iter_rev()
            .filter(|span| {
                // Filter by service
                if let Some(ref svc) = query.service {
                    if &span.service_name != svc {
                        return false;
                    }
                }
                
                // Filter by time range
                if let Some(from) = query.from {
                    if span.start_time < from {
                        return false;
                    }
                }
                if let Some(to) = query.to {
                    if span.start_time > to {
                        return false;
                    }
                }
                
                // Filter by duration
                if let Some(min_dur) = query.min_duration_ms {
                    if span.duration_ms < min_dur {
                        return false;
                    }
                }
                
                // Filter by error status
                if let Some(true) = query.status_error {
                    if span.status.code != StatusCode::Error {
                        return false;
                    }
                }
                
                true
            })
            .take(limit)
            .cloned()
            .collect();
        
        Ok(result)
    }
    
    async fn get_trace(&self, trace_id: &str) -> Result<Option<Vec<Span>>> {
        Ok(self.inner.traces.get(trace_id).map(|v| v.clone()))
    }
    
    async fn query_logs(&self, query: LogQuery) -> Result<Vec<LogRecord>> {
        let logs = self.inner.logs.read();
        let limit = if query.limit == 0 { 100 } else { query.limit };
        
        let result: Vec<LogRecord> = logs
            .iter_rev()
            .filter(|log| {
                // Filter by service
                if let Some(ref svc) = query.service {
                    if &log.service_name != svc {
                        return false;
                    }
                }
                
                // Filter by time range
                if let Some(from) = query.from {
                    if log.timestamp < from {
                        return false;
                    }
                }
                if let Some(to) = query.to {
                    if log.timestamp > to {
                        return false;
                    }
                }
                
                // Filter by severity
                if let Some(ref sev) = query.severity {
                    let log_sev = format!("{:?}", log.severity).to_uppercase();
                    if &log_sev != sev {
                        return false;
                    }
                }
                
                // Filter by trace_id
                if let Some(ref tid) = query.trace_id {
                    if log.trace_id.as_deref() != Some(tid.as_str()) {
                        return false;
                    }
                }
                
                // Filter by search text
                if let Some(ref search) = query.search {
                    if !log.body.to_lowercase().contains(&search.to_lowercase()) {
                        return false;
                    }
                }
                
                true
            })
            .take(limit)
            .cloned()
            .collect();
        
        Ok(result)
    }
    
    async fn get_logs_for_trace(&self, trace_id: &str) -> Result<Vec<LogRecord>> {
        let logs = self.inner.logs.read();
        
        let result: Vec<LogRecord> = logs
            .iter()
            .filter(|log| log.trace_id.as_deref() == Some(trace_id))
            .cloned()
            .collect();
        
        Ok(result)
    }
    
    async fn get_services(&self) -> Result<Vec<Service>> {
        Ok(self.inner
            .services
            .iter()
            .map(|entry| entry.value().clone())
            .collect())
    }
    
    async fn get_service(&self, name: &str) -> Result<Option<Service>> {
        Ok(self.inner.services.get(name).map(|s| s.clone()))
    }
    
    async fn flush(&self) -> Result<()> {
        // No-op for memory backend
        Ok(())
    }
    
    async fn stats(&self) -> Result<StorageStats> {
        Ok(StorageStats {
            span_count: self.inner.spans.read().len(),
            log_count: self.inner.logs.read().len(),
            service_count: self.inner.services.len(),
            buffer_size_bytes: 0, // Could estimate if needed
            storage_type: "memory".to_string(),
        })
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SpanKind, SpanStatus, StatusCode};
    use std::collections::HashMap;

    fn make_span(trace_id: &str, span_id: &str, service: &str, duration_ms: f64, is_error: bool) -> Span {
        Span {
            trace_id: trace_id.to_string(),
            span_id: span_id.to_string(),
            parent_span_id: None,
            name: "test-operation".to_string(),
            service_name: service.to_string(),
            kind: SpanKind::Server,
            start_time: Utc::now(),
            end_time: Utc::now(),
            duration_ms,
            status: SpanStatus {
                code: if is_error { StatusCode::Error } else { StatusCode::Ok },
                message: None,
            },
            attributes: HashMap::new(),
        }
    }

    fn make_log(service: &str, severity: Severity, trace_id: Option<&str>, body: &str) -> LogRecord {
        LogRecord {
            timestamp: Utc::now(),
            service_name: service.to_string(),
            severity,
            body: body.to_string(),
            trace_id: trace_id.map(|s| s.to_string()),
            span_id: None,
            attributes: HashMap::new(),
        }
    }

    #[tokio::test]
    async fn test_insert_and_query_spans() {
        let backend = MemoryBackend::new();
        
        backend.insert_span(make_span("t1", "s1", "api-gateway", 100.0, false)).await.unwrap();
        backend.insert_span(make_span("t2", "s2", "api-gateway", 200.0, false)).await.unwrap();
        backend.insert_span(make_span("t3", "s3", "payment-svc", 150.0, true)).await.unwrap();
        
        // Query all
        let query = TraceQuery { limit: 10, ..Default::default() };
        let results = backend.query_traces(query).await.unwrap();
        assert_eq!(results.len(), 3);
        
        // Query by service
        let query = TraceQuery { 
            service: Some("api-gateway".to_string()), 
            limit: 10, 
            ..Default::default() 
        };
        let results = backend.query_traces(query).await.unwrap();
        assert_eq!(results.len(), 2);
        
        // Query errors only
        let query = TraceQuery { 
            status_error: Some(true), 
            limit: 10, 
            ..Default::default() 
        };
        let results = backend.query_traces(query).await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].service_name, "payment-svc");
    }

    #[tokio::test]
    async fn test_insert_and_query_logs() {
        let backend = MemoryBackend::new();
        
        backend.insert_log(make_log("api", Severity::Info, None, "Request received")).await.unwrap();
        backend.insert_log(make_log("api", Severity::Error, Some("t1"), "Connection failed")).await.unwrap();
        backend.insert_log(make_log("db", Severity::Warn, None, "Slow query detected")).await.unwrap();
        
        // Query all
        let query = LogQuery { limit: 10, ..Default::default() };
        let results = backend.query_logs(query).await.unwrap();
        assert_eq!(results.len(), 3);
        
        // Query by severity
        let query = LogQuery { 
            severity: Some("ERROR".to_string()), 
            limit: 10, 
            ..Default::default() 
        };
        let results = backend.query_logs(query).await.unwrap();
        assert_eq!(results.len(), 1);
        
        // Query by search text
        let query = LogQuery { 
            search: Some("connection".to_string()), 
            limit: 10, 
            ..Default::default() 
        };
        let results = backend.query_logs(query).await.unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[0].body.contains("Connection"));
    }

    #[tokio::test]
    async fn test_get_trace() {
        let backend = MemoryBackend::new();
        
        backend.insert_span(make_span("trace-abc", "span-1", "svc", 10.0, false)).await.unwrap();
        backend.insert_span(make_span("trace-abc", "span-2", "svc", 20.0, false)).await.unwrap();
        backend.insert_span(make_span("trace-xyz", "span-3", "svc", 30.0, false)).await.unwrap();
        
        let trace = backend.get_trace("trace-abc").await.unwrap();
        assert!(trace.is_some());
        assert_eq!(trace.unwrap().len(), 2);
        
        let missing = backend.get_trace("nonexistent").await.unwrap();
        assert!(missing.is_none());
    }

    #[tokio::test]
    async fn test_get_logs_for_trace() {
        let backend = MemoryBackend::new();
        
        backend.insert_log(make_log("svc", Severity::Info, Some("t1"), "Log 1")).await.unwrap();
        backend.insert_log(make_log("svc", Severity::Info, Some("t1"), "Log 2")).await.unwrap();
        backend.insert_log(make_log("svc", Severity::Info, Some("t2"), "Log 3")).await.unwrap();
        backend.insert_log(make_log("svc", Severity::Info, None, "Log 4")).await.unwrap();
        
        let logs = backend.get_logs_for_trace("t1").await.unwrap();
        assert_eq!(logs.len(), 2);
    }

    #[tokio::test]
    async fn test_service_discovery() {
        let backend = MemoryBackend::new();
        
        backend.insert_span(make_span("t1", "s1", "service-a", 10.0, false)).await.unwrap();
        backend.insert_span(make_span("t2", "s2", "service-b", 20.0, true)).await.unwrap();
        backend.insert_log(make_log("service-a", Severity::Error, None, "Error")).await.unwrap();
        
        let services = backend.get_services().await.unwrap();
        assert_eq!(services.len(), 2);
        
        let svc_a = backend.get_service("service-a").await.unwrap().unwrap();
        assert_eq!(svc_a.span_count, 1);
        assert_eq!(svc_a.log_count, 1);
        assert_eq!(svc_a.error_count, 1); // From error log
        
        let svc_b = backend.get_service("service-b").await.unwrap().unwrap();
        assert_eq!(svc_b.error_count, 1); // From error span
    }

    #[tokio::test]
    async fn test_query_with_duration_filter() {
        let backend = MemoryBackend::new();
        
        backend.insert_span(make_span("t1", "s1", "svc", 50.0, false)).await.unwrap();
        backend.insert_span(make_span("t2", "s2", "svc", 150.0, false)).await.unwrap();
        backend.insert_span(make_span("t3", "s3", "svc", 500.0, false)).await.unwrap();
        
        let query = TraceQuery { 
            min_duration_ms: Some(100.0), 
            limit: 10, 
            ..Default::default() 
        };
        let results = backend.query_traces(query).await.unwrap();
        assert_eq!(results.len(), 2);
    }

    #[tokio::test]
    async fn test_stats() {
        let backend = MemoryBackend::new();
        
        backend.insert_span(make_span("t1", "s1", "svc", 10.0, false)).await.unwrap();
        backend.insert_span(make_span("t2", "s2", "svc", 20.0, false)).await.unwrap();
        backend.insert_log(make_log("svc", Severity::Info, None, "test")).await.unwrap();
        
        let stats = backend.stats().await.unwrap();
        assert_eq!(stats.span_count, 2);
        assert_eq!(stats.log_count, 1);
        assert_eq!(stats.service_count, 1);
        assert_eq!(stats.storage_type, "memory");
    }

    #[tokio::test]
    async fn test_results_ordered_newest_first() {
        let backend = MemoryBackend::new();
        
        backend.insert_span(make_span("t1", "first", "svc", 10.0, false)).await.unwrap();
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        backend.insert_span(make_span("t2", "second", "svc", 20.0, false)).await.unwrap();
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        backend.insert_span(make_span("t3", "third", "svc", 30.0, false)).await.unwrap();
        
        let query = TraceQuery { limit: 10, ..Default::default() };
        let results = backend.query_traces(query).await.unwrap();
        
        assert_eq!(results[0].span_id, "third");
        assert_eq!(results[1].span_id, "second");
        assert_eq!(results[2].span_id, "first");
    }

    #[tokio::test]
    async fn test_limit_parameter() {
        let backend = MemoryBackend::new();
        
        for i in 0..20 {
            backend.insert_span(make_span(&format!("t{}", i), &format!("s{}", i), "svc", 10.0, false)).await.unwrap();
        }
        
        let query = TraceQuery { limit: 5, ..Default::default() };
        let results = backend.query_traces(query).await.unwrap();
        assert_eq!(results.len(), 5);
    }
}

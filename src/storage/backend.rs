//! Storage backend trait and implementations

#![allow(dead_code)]

use crate::model::{LogRecord, Span, Service};
use anyhow::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};

/// Query parameters for traces
#[derive(Debug, Clone, Default)]
pub struct TraceQuery {
    pub service: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub min_duration_ms: Option<f64>,
    pub status_error: Option<bool>,
    pub limit: usize,
}

/// Query parameters for logs
#[derive(Debug, Clone, Default)]
pub struct LogQuery {
    pub service: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub severity: Option<String>,
    pub search: Option<String>,
    pub trace_id: Option<String>,
    pub limit: usize,
}

/// Storage backend trait - abstraction over different storage implementations
#[async_trait]
pub trait StorageBackend: Send + Sync {
    /// Insert a span
    async fn insert_span(&self, span: Span) -> Result<()>;
    
    /// Insert multiple spans (batch)
    async fn insert_spans(&self, spans: Vec<Span>) -> Result<()>;
    
    /// Insert a log record
    async fn insert_log(&self, log: LogRecord) -> Result<()>;
    
    /// Insert multiple log records (batch)
    async fn insert_logs(&self, logs: Vec<LogRecord>) -> Result<()>;
    
    /// Query traces with filters
    async fn query_traces(&self, query: TraceQuery) -> Result<Vec<Span>>;
    
    /// Get a specific trace by ID
    async fn get_trace(&self, trace_id: &str) -> Result<Option<Vec<Span>>>;
    
    /// Query logs with filters
    async fn query_logs(&self, query: LogQuery) -> Result<Vec<LogRecord>>;
    
    /// Get logs for a specific trace
    async fn get_logs_for_trace(&self, trace_id: &str) -> Result<Vec<LogRecord>>;
    
    /// Get all discovered services
    async fn get_services(&self) -> Result<Vec<Service>>;
    
    /// Get a specific service by name
    async fn get_service(&self, name: &str) -> Result<Option<Service>>;
    
    /// Flush any buffered data to persistent storage
    async fn flush(&self) -> Result<()>;
    
    /// Get storage statistics
    async fn stats(&self) -> Result<StorageStats>;
}

/// Storage statistics
#[derive(Debug, Clone, Default)]
pub struct StorageStats {
    pub span_count: usize,
    pub log_count: usize,
    pub service_count: usize,
    pub buffer_size_bytes: usize,
    pub storage_type: String,
}

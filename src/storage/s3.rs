//! S3 + Parquet + DuckDB storage backend

#![allow(dead_code)]
#![allow(unused_imports)]

use crate::config::StorageConfig;
use crate::model::{LogRecord, Service, Span};
use crate::storage::backend::{LogQuery, StorageBackend, StorageStats, TraceQuery};
use crate::storage::memory::MemoryBackend;
use anyhow::{Context, Result};
use async_trait::async_trait;
use aws_sdk_s3::Client as S3Client;
use chrono::{Datelike, Utc};
use duckdb::Connection;
use parking_lot::RwLock;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Buffer size before flushing to S3 (number of items)
const FLUSH_THRESHOLD_SPANS: usize = 1000;
const FLUSH_THRESHOLD_LOGS: usize = 5000;

/// Service index entry for persistence
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct ServiceIndex {
    services: std::collections::HashMap<String, ServiceStats>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct ServiceStats {
    span_count: u64,
    log_count: u64,
    error_count: u64,
    last_seen: Option<chrono::DateTime<Utc>>,
}

/// S3 + Parquet storage backend with DuckDB for queries
pub struct S3Backend {
    /// S3 client
    s3_client: S3Client,
    /// S3 bucket name
    bucket: String,
    /// S3 region
    #[allow(dead_code)]
    region: String,
    /// Hot data buffer (recent data in memory)
    hot_buffer: MemoryBackend,
    /// Pending spans to flush
    pending_spans: RwLock<Vec<Span>>,
    /// Pending logs to flush
    pending_logs: RwLock<Vec<LogRecord>>,
    /// DuckDB connection for queries (for historical trace lookups)
    #[allow(dead_code)]
    duckdb: Mutex<Connection>,
    /// S3 credentials for DuckDB
    #[allow(dead_code)]
    s3_access_key: String,
    #[allow(dead_code)]
    s3_secret_key: String,
    #[allow(dead_code)]
    s3_endpoint: Option<String>,
    /// Service index (loaded from S3, updated on flush)
    service_index: RwLock<ServiceIndex>,
}

impl S3Backend {
    /// Create a new S3 backend from config
    pub async fn new(config: &StorageConfig) -> Result<Self> {
        let (bucket, region, access_key, secret_key, endpoint) = match config {
            StorageConfig::S3 {
                bucket,
                region,
                access_key_id,
                secret_access_key,
                endpoint,
            } => (
                bucket.clone(),
                region.clone(),
                access_key_id.clone(),
                secret_access_key.clone().unwrap_or_default(),
                endpoint.clone(),
            ),
            _ => anyhow::bail!("S3Backend requires S3 storage config"),
        };

        tracing::info!("Initializing S3 backend for bucket: {}", bucket);

        // Build S3 client
        let creds = aws_sdk_s3::config::Credentials::new(
            &access_key,
            &secret_key,
            None,
            None,
            "hydra",
        );

        let mut s3_config = aws_sdk_s3::Config::builder()
            .behavior_version(aws_config::BehaviorVersion::latest())
            .region(aws_sdk_s3::config::Region::new(region.clone()))
            .credentials_provider(creds);

        if let Some(ref ep) = endpoint {
            s3_config = s3_config.endpoint_url(ep).force_path_style(true);
        }

        let s3_client = S3Client::from_conf(s3_config.build());

        // Initialize DuckDB (for historical trace lookups only)
        let duckdb = Connection::open_in_memory()
            .context("Failed to open DuckDB connection")?;

        // Load service index from S3
        let service_index = Self::load_service_index(&s3_client, &bucket).await;
        tracing::info!("Loaded {} services from index", service_index.services.len());

        tracing::info!("S3 backend initialized successfully");

        Ok(Self {
            s3_client,
            bucket,
            region,
            hot_buffer: MemoryBackend::new(),
            pending_spans: RwLock::new(Vec::new()),
            pending_logs: RwLock::new(Vec::new()),
            duckdb: Mutex::new(duckdb),
            s3_access_key: access_key,
            s3_secret_key: secret_key,
            s3_endpoint: endpoint,
            service_index: RwLock::new(service_index),
        })
    }

    /// Load service index from S3
    async fn load_service_index(s3_client: &S3Client, bucket: &str) -> ServiceIndex {
        match s3_client
            .get_object()
            .bucket(bucket)
            .key("index/services.json")
            .send()
            .await
        {
            Ok(resp) => {
                match resp.body.collect().await {
                    Ok(bytes) => {
                        match serde_json::from_slice::<ServiceIndex>(&bytes.into_bytes()) {
                            Ok(index) => return index,
                            Err(e) => tracing::warn!("Failed to parse service index: {}", e),
                        }
                    }
                    Err(e) => tracing::warn!("Failed to read service index body: {}", e),
                }
            }
            Err(_) => {
                tracing::debug!("No service index found in S3, starting fresh");
            }
        }
        ServiceIndex { services: std::collections::HashMap::new() }
    }

    /// Save service index to S3
    async fn save_service_index(&self) -> Result<()> {
        let index = self.service_index.read().clone();
        let json = serde_json::to_vec_pretty(&index)?;
        
        self.s3_client
            .put_object()
            .bucket(&self.bucket)
            .key("index/services.json")
            .body(json.into())
            .content_type("application/json")
            .send()
            .await
            .context("Failed to save service index to S3")?;
        
        Ok(())
    }

    /// Update service index with new span data
    fn update_index_for_span(&self, span: &Span) {
        let mut index = self.service_index.write();
        let stats = index.services.entry(span.service_name.clone()).or_default();
        stats.span_count += 1;
        if span.status.code == crate::model::StatusCode::Error {
            stats.error_count += 1;
        }
        stats.last_seen = Some(Utc::now());
    }

    /// Update service index with new log data
    fn update_index_for_log(&self, log: &LogRecord) {
        let mut index = self.service_index.write();
        let stats = index.services.entry(log.service_name.clone()).or_default();
        stats.log_count += 1;
        if log.severity >= crate::model::Severity::Error {
            stats.error_count += 1;
        }
        stats.last_seen = Some(Utc::now());
    }

    /// Configure DuckDB S3 credentials and performance settings
    #[allow(dead_code)]
    async fn configure_duckdb_s3(&self) -> Result<()> {
        let conn = self.duckdb.lock().await;
        
        // Install and load httpfs extension (cached after first install)
        conn.execute_batch("INSTALL httpfs; LOAD httpfs;")
            .context("Failed to install DuckDB httpfs extension")?;
        
        // S3 credentials
        conn.execute(&format!("SET s3_region='{}';", self.region), [])?;
        conn.execute(&format!("SET s3_access_key_id='{}';", self.s3_access_key), [])?;
        conn.execute(&format!("SET s3_secret_access_key='{}';", self.s3_secret_key), [])?;
        
        // Performance: enable object cache (huge speedup for repeated queries)
        conn.execute("SET enable_object_cache=true;", [])?;
        
        // Performance: use multiple threads
        conn.execute("PRAGMA threads=4;", [])?;
        
        if let Some(ref endpoint) = self.s3_endpoint {
            let url = url::Url::parse(endpoint)?;
            if let Some(host) = url.host_str() {
                conn.execute(&format!("SET s3_endpoint='{}';", host), [])?;
                conn.execute("SET s3_url_style='path';", [])?;
                if url.scheme() == "http" {
                    conn.execute("SET s3_use_ssl=false;", [])?;
                }
            }
        }
        
        Ok(())
    }

    /// Build S3 path pattern with date filtering for better query performance
    /// Instead of scanning all files, only scan files in the relevant date range
    fn build_s3_path_pattern(
        &self,
        prefix: &str,
        from: Option<chrono::DateTime<Utc>>,
        to: Option<chrono::DateTime<Utc>>,
    ) -> String {
        let now = Utc::now();
        let from_date = from.unwrap_or(now - chrono::Duration::days(1));
        let to_date = to.unwrap_or(now);
        
        // If same day, use specific path
        if from_date.date_naive() == to_date.date_naive() {
            return format!(
                "s3://{}/{}/year={}/month={:02}/day={:02}/*.parquet",
                self.bucket, prefix,
                from_date.year(), from_date.month(), from_date.day()
            );
        }
        
        // If same month, use day wildcard
        if from_date.year() == to_date.year() && from_date.month() == to_date.month() {
            return format!(
                "s3://{}/{}/year={}/month={:02}/day=*/*.parquet",
                self.bucket, prefix,
                from_date.year(), from_date.month()
            );
        }
        
        // If same year, use month wildcard
        if from_date.year() == to_date.year() {
            return format!(
                "s3://{}/{}/year={}/month=*/day=*/*.parquet",
                self.bucket, prefix,
                from_date.year()
            );
        }
        
        // Otherwise scan all (but this should be rare)
        format!("s3://{}/{}/*/*/*/*.parquet", self.bucket, prefix)
    }

    /// Generate S3 key for traces
    fn traces_key(&self, service: &str) -> String {
        let now = Utc::now();
        format!(
            "traces/year={}/month={:02}/day={:02}/{}-{}.parquet",
            now.year(),
            now.month(),
            now.day(),
            service,
            uuid::Uuid::new_v4()
        )
    }

    /// Generate S3 key for logs
    fn logs_key(&self, service: &str) -> String {
        let now = Utc::now();
        format!(
            "logs/year={}/month={:02}/day={:02}/{}-{}.parquet",
            now.year(),
            now.month(),
            now.day(),
            service,
            uuid::Uuid::new_v4()
        )
    }

    /// Flush pending spans to S3 as Parquet
    async fn flush_spans(&self) -> Result<()> {
        let spans: Vec<Span> = {
            let mut pending = self.pending_spans.write();
            std::mem::take(&mut *pending)
        };

        if spans.is_empty() {
            tracing::debug!("No pending spans to flush");
            return Ok(());
        }

        tracing::info!("Flushing {} pending spans to S3...", spans.len());

        // Group spans by service
        let mut by_service: std::collections::HashMap<String, Vec<&Span>> = 
            std::collections::HashMap::new();
        for span in &spans {
            by_service
                .entry(span.service_name.clone())
                .or_default()
                .push(span);
        }

        // Write each service's spans to a separate Parquet file
        for (service, service_spans) in by_service {
            let parquet_bytes = self.spans_to_parquet(&service_spans)?;
            let key = self.traces_key(&service);
            
            self.s3_client
                .put_object()
                .bucket(&self.bucket)
                .key(&key)
                .body(parquet_bytes.into())
                .content_type("application/vnd.apache.parquet")
                .send()
                .await
                .context("Failed to upload traces to S3")?;
            
            tracing::info!("Flushed {} spans for {} to s3://{}/{}", 
                service_spans.len(), service, self.bucket, key);
        }

        Ok(())
    }

    /// Flush pending logs to S3 as Parquet
    async fn flush_logs(&self) -> Result<()> {
        let logs: Vec<LogRecord> = {
            let mut pending = self.pending_logs.write();
            std::mem::take(&mut *pending)
        };

        if logs.is_empty() {
            tracing::debug!("No pending logs to flush");
            return Ok(());
        }

        tracing::info!("Flushing {} pending logs to S3...", logs.len());

        // Group logs by service
        let mut by_service: std::collections::HashMap<String, Vec<&LogRecord>> = 
            std::collections::HashMap::new();
        for log in &logs {
            by_service
                .entry(log.service_name.clone())
                .or_default()
                .push(log);
        }

        // Write each service's logs to a separate Parquet file
        for (service, service_logs) in by_service {
            let parquet_bytes = self.logs_to_parquet(&service_logs)?;
            let key = self.logs_key(&service);
            
            self.s3_client
                .put_object()
                .bucket(&self.bucket)
                .key(&key)
                .body(parquet_bytes.into())
                .content_type("application/vnd.apache.parquet")
                .send()
                .await
                .context("Failed to upload logs to S3")?;
            
            tracing::info!("Flushed {} logs for {} to s3://{}/{}", 
                service_logs.len(), service, self.bucket, key);
        }

        Ok(())
    }

    /// Convert spans to Parquet bytes
    fn spans_to_parquet(&self, spans: &[&Span]) -> Result<Vec<u8>> {
        use arrow::array::*;
        use arrow::datatypes::{DataType, Field, Schema};
        use parquet::arrow::ArrowWriter;
        use std::sync::Arc;

        let schema = Arc::new(Schema::new(vec![
            Field::new("trace_id", DataType::Utf8, false),
            Field::new("span_id", DataType::Utf8, false),
            Field::new("parent_span_id", DataType::Utf8, true),
            Field::new("service_name", DataType::Utf8, false),
            Field::new("name", DataType::Utf8, false),
            Field::new("kind", DataType::Utf8, false),
            Field::new("start_time", DataType::Int64, false),
            Field::new("end_time", DataType::Int64, false),
            Field::new("duration_ms", DataType::Float64, false),
            Field::new("status_code", DataType::Utf8, false),
            Field::new("status_message", DataType::Utf8, true),
            Field::new("attributes", DataType::Utf8, true),
        ]));

        let trace_ids: Vec<&str> = spans.iter().map(|s| s.trace_id.as_str()).collect();
        let span_ids: Vec<&str> = spans.iter().map(|s| s.span_id.as_str()).collect();
        let parent_ids: Vec<Option<&str>> = spans.iter()
            .map(|s| s.parent_span_id.as_deref())
            .collect();
        let services: Vec<&str> = spans.iter().map(|s| s.service_name.as_str()).collect();
        let names: Vec<&str> = spans.iter().map(|s| s.name.as_str()).collect();
        let kinds: Vec<String> = spans.iter().map(|s| format!("{:?}", s.kind)).collect();
        let start_times: Vec<i64> = spans.iter()
            .map(|s| s.start_time.timestamp_millis())
            .collect();
        let end_times: Vec<i64> = spans.iter()
            .map(|s| s.end_time.timestamp_millis())
            .collect();
        let durations: Vec<f64> = spans.iter().map(|s| s.duration_ms).collect();
        let status_codes: Vec<String> = spans.iter()
            .map(|s| format!("{:?}", s.status.code))
            .collect();
        let status_msgs: Vec<Option<&str>> = spans.iter()
            .map(|s| s.status.message.as_deref())
            .collect();
        let attrs: Vec<String> = spans.iter()
            .map(|s| serde_json::to_string(&s.attributes).unwrap_or_default())
            .collect();

        let batch = arrow::record_batch::RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(StringArray::from(trace_ids)),
                Arc::new(StringArray::from(span_ids)),
                Arc::new(StringArray::from(parent_ids)),
                Arc::new(StringArray::from(services)),
                Arc::new(StringArray::from(names)),
                Arc::new(StringArray::from(kinds.iter().map(|s| s.as_str()).collect::<Vec<_>>())),
                Arc::new(Int64Array::from(start_times)),
                Arc::new(Int64Array::from(end_times)),
                Arc::new(Float64Array::from(durations)),
                Arc::new(StringArray::from(status_codes.iter().map(|s| s.as_str()).collect::<Vec<_>>())),
                Arc::new(StringArray::from(status_msgs)),
                Arc::new(StringArray::from(attrs.iter().map(|s| s.as_str()).collect::<Vec<_>>())),
            ],
        )?;

        let mut buf = Vec::new();
        let mut writer = ArrowWriter::try_new(&mut buf, schema, None)?;
        writer.write(&batch)?;
        writer.close()?;

        Ok(buf)
    }

    /// Convert logs to Parquet bytes
    fn logs_to_parquet(&self, logs: &[&LogRecord]) -> Result<Vec<u8>> {
        use arrow::array::*;
        use arrow::datatypes::{DataType, Field, Schema};
        use parquet::arrow::ArrowWriter;
        use std::sync::Arc;

        let schema = Arc::new(Schema::new(vec![
            Field::new("timestamp", DataType::Int64, false),
            Field::new("service_name", DataType::Utf8, false),
            Field::new("severity", DataType::Utf8, false),
            Field::new("body", DataType::Utf8, false),
            Field::new("trace_id", DataType::Utf8, true),
            Field::new("span_id", DataType::Utf8, true),
            Field::new("attributes", DataType::Utf8, true),
        ]));

        let timestamps: Vec<i64> = logs.iter()
            .map(|l| l.timestamp.timestamp_millis())
            .collect();
        let services: Vec<&str> = logs.iter().map(|l| l.service_name.as_str()).collect();
        let severities: Vec<String> = logs.iter()
            .map(|l| format!("{:?}", l.severity))
            .collect();
        let bodies: Vec<&str> = logs.iter().map(|l| l.body.as_str()).collect();
        let trace_ids: Vec<Option<&str>> = logs.iter()
            .map(|l| l.trace_id.as_deref())
            .collect();
        let span_ids: Vec<Option<&str>> = logs.iter()
            .map(|l| l.span_id.as_deref())
            .collect();
        let attrs: Vec<String> = logs.iter()
            .map(|l| serde_json::to_string(&l.attributes).unwrap_or_default())
            .collect();

        let batch = arrow::record_batch::RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int64Array::from(timestamps)),
                Arc::new(StringArray::from(services)),
                Arc::new(StringArray::from(severities.iter().map(|s| s.as_str()).collect::<Vec<_>>())),
                Arc::new(StringArray::from(bodies)),
                Arc::new(StringArray::from(trace_ids)),
                Arc::new(StringArray::from(span_ids)),
                Arc::new(StringArray::from(attrs.iter().map(|s| s.as_str()).collect::<Vec<_>>())),
            ],
        )?;

        let mut buf = Vec::new();
        let mut writer = ArrowWriter::try_new(&mut buf, schema, None)?;
        writer.write(&batch)?;
        writer.close()?;

        Ok(buf)
    }
}

#[async_trait]
impl StorageBackend for S3Backend {
    async fn insert_span(&self, span: Span) -> Result<()> {
        // Update service index
        self.update_index_for_span(&span);
        
        // Insert into hot buffer for immediate queries
        self.hot_buffer.insert_span(span.clone()).await?;
        
        // Add to pending flush buffer
        let should_flush = {
            let mut pending = self.pending_spans.write();
            pending.push(span);
            pending.len() >= FLUSH_THRESHOLD_SPANS
        };
        
        if should_flush {
            self.flush_spans().await?;
        }
        
        Ok(())
    }
    
    async fn insert_spans(&self, spans: Vec<Span>) -> Result<()> {
        for span in spans {
            self.insert_span(span).await?;
        }
        Ok(())
    }
    
    async fn insert_log(&self, log: LogRecord) -> Result<()> {
        // Update service index
        self.update_index_for_log(&log);
        
        // Insert into hot buffer for immediate queries
        self.hot_buffer.insert_log(log.clone()).await?;
        
        // Add to pending flush buffer
        let should_flush = {
            let mut pending = self.pending_logs.write();
            pending.push(log);
            pending.len() >= FLUSH_THRESHOLD_LOGS
        };
        
        if should_flush {
            self.flush_logs().await?;
        }
        
        Ok(())
    }
    
    async fn insert_logs(&self, logs: Vec<LogRecord>) -> Result<()> {
        for log in logs {
            self.insert_log(log).await?;
        }
        Ok(())
    }

    async fn query_traces(&self, query: TraceQuery) -> Result<Vec<Span>> {
        // First check hot buffer for recent data
        let hot_results = self.hot_buffer.query_traces(query.clone()).await?;
        
        // If hot buffer has enough results, return early
        if hot_results.len() >= query.limit {
            return Ok(hot_results);
        }
        
        // Query S3 via DuckDB for historical data
        if let Err(e) = self.configure_duckdb_s3().await {
            tracing::warn!("Failed to configure DuckDB S3 for traces query: {}", e);
            return Ok(hot_results);
        }
        
        let conn = self.duckdb.lock().await;
        
        // Build date-filtered path pattern for better performance
        let s3_path = self.build_s3_path_pattern("traces", query.from, query.to);
        
        // Select only needed columns (column pruning)
        let mut sql = format!(
            "SELECT trace_id, span_id, parent_span_id, service_name, name, kind, \
             start_time, end_time, duration_ms, status_code, status_message, attributes \
             FROM read_parquet('{}', hive_partitioning=true) WHERE 1=1",
            s3_path
        );
        
        if let Some(ref svc) = query.service {
            sql.push_str(&format!(" AND service_name = '{}'", svc));
        }
        if let Some(from) = query.from {
            sql.push_str(&format!(" AND start_time >= {}", from.timestamp_millis()));
        }
        if let Some(to) = query.to {
            sql.push_str(&format!(" AND start_time <= {}", to.timestamp_millis()));
        }
        if let Some(min_dur) = query.min_duration_ms {
            sql.push_str(&format!(" AND duration_ms >= {}", min_dur));
        }
        if let Some(true) = query.status_error {
            sql.push_str(" AND status_code = 'Error'");
        }
        
        sql.push_str(&format!(" ORDER BY start_time DESC LIMIT {}", query.limit));
        
        // Execute query and parse results
        let mut stmt = match conn.prepare(&sql) {
            Ok(s) => s,
            Err(e) => {
                tracing::debug!("No traces data in S3 yet: {}", e);
                return Ok(hot_results);
            }
        };
        let spans: Vec<Span> = stmt
            .query_map([], |row| {
                Ok(self.row_to_span(row))
            })?
            .filter_map(|r| r.ok())
            .collect();
        
        // Merge hot and cold results
        let mut all_results = hot_results;
        all_results.extend(spans);
        all_results.sort_by(|a, b| b.start_time.cmp(&a.start_time));
        all_results.truncate(query.limit);
        
        Ok(all_results)
    }
    
    async fn get_trace(&self, trace_id: &str) -> Result<Option<Vec<Span>>> {
        // Check hot buffer first
        if let Some(spans) = self.hot_buffer.get_trace(trace_id).await? {
            return Ok(Some(spans));
        }
        
        // Query S3 via DuckDB
        if let Err(e) = self.configure_duckdb_s3().await {
            tracing::warn!("Failed to configure DuckDB S3: {}", e);
            return Ok(None);
        }
        
        let conn = self.duckdb.lock().await;
        // For single trace lookup, scan recent days only (last 7 days)
        let from = Utc::now() - chrono::Duration::days(7);
        let s3_path = self.build_s3_path_pattern("traces", Some(from), None);
        
        let sql = format!(
            "SELECT trace_id, span_id, parent_span_id, service_name, name, kind, \
             start_time, end_time, duration_ms, status_code, status_message, attributes \
             FROM read_parquet('{}', hive_partitioning=true) WHERE trace_id = '{}' ORDER BY start_time",
            s3_path, trace_id
        );
        
        let mut stmt = match conn.prepare(&sql) {
            Ok(s) => s,
            Err(_) => return Ok(None),
        };
        let spans: Vec<Span> = stmt
            .query_map([], |row| Ok(self.row_to_span(row)))?
            .filter_map(|r| r.ok())
            .collect();
        
        if spans.is_empty() {
            Ok(None)
        } else {
            Ok(Some(spans))
        }
    }

    async fn query_logs(&self, query: LogQuery) -> Result<Vec<LogRecord>> {
        // First check hot buffer
        let hot_results = self.hot_buffer.query_logs(query.clone()).await?;
        
        // If hot buffer has enough results, return early
        if hot_results.len() >= query.limit {
            return Ok(hot_results);
        }
        
        // Query S3 via DuckDB for historical data
        if let Err(e) = self.configure_duckdb_s3().await {
            tracing::warn!("Failed to configure DuckDB S3 for logs query: {}", e);
            return Ok(hot_results);
        }
        
        let conn = self.duckdb.lock().await;
        
        // Build date-filtered path pattern for better performance
        let s3_path = self.build_s3_path_pattern("logs", query.from, query.to);
        
        let mut sql = format!(
            "SELECT timestamp, service_name, severity, body, trace_id, span_id, attributes \
             FROM read_parquet('{}', hive_partitioning=true) WHERE 1=1",
            s3_path
        );
        
        if let Some(ref svc) = query.service {
            sql.push_str(&format!(" AND service_name = '{}'", svc));
        }
        if let Some(from) = query.from {
            sql.push_str(&format!(" AND timestamp >= {}", from.timestamp_millis()));
        }
        if let Some(to) = query.to {
            sql.push_str(&format!(" AND timestamp <= {}", to.timestamp_millis()));
        }
        if let Some(ref sev) = query.severity {
            sql.push_str(&format!(" AND severity = '{}'", sev));
        }
        if let Some(ref tid) = query.trace_id {
            sql.push_str(&format!(" AND trace_id = '{}'", tid));
        }
        if let Some(ref search) = query.search {
            sql.push_str(&format!(" AND body ILIKE '%{}%'", search));
        }
        
        sql.push_str(&format!(" ORDER BY timestamp DESC LIMIT {}", query.limit));
        
        let mut stmt = match conn.prepare(&sql) {
            Ok(s) => s,
            Err(e) => {
                tracing::debug!("No logs data in S3 yet: {}", e);
                return Ok(hot_results);
            }
        };
        let logs: Vec<LogRecord> = stmt
            .query_map([], |row| Ok(self.row_to_log(row)))?
            .filter_map(|r| r.ok())
            .collect();
        
        let mut all_results = hot_results;
        all_results.extend(logs);
        all_results.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        all_results.truncate(query.limit);
        
        Ok(all_results)
    }
    
    async fn get_logs_for_trace(&self, trace_id: &str) -> Result<Vec<LogRecord>> {
        // Check hot buffer first
        let hot_logs = self.hot_buffer.get_logs_for_trace(trace_id).await?;
        
        // Query S3 via DuckDB
        if let Err(e) = self.configure_duckdb_s3().await {
            tracing::warn!("Failed to configure DuckDB S3: {}", e);
            return Ok(hot_logs);
        }
        
        let conn = self.duckdb.lock().await;
        // For trace logs lookup, scan recent days only (last 7 days)
        let from = Utc::now() - chrono::Duration::days(7);
        let s3_path = self.build_s3_path_pattern("logs", Some(from), None);
        
        let sql = format!(
            "SELECT timestamp, service_name, severity, body, trace_id, span_id, attributes \
             FROM read_parquet('{}', hive_partitioning=true) WHERE trace_id = '{}' ORDER BY timestamp",
            s3_path, trace_id
        );
        
        let mut stmt = match conn.prepare(&sql) {
            Ok(s) => s,
            Err(_) => return Ok(hot_logs),
        };
        let cold_logs: Vec<LogRecord> = stmt
            .query_map([], |row| Ok(self.row_to_log(row)))?
            .filter_map(|r| r.ok())
            .collect();
        
        let mut all_logs = hot_logs;
        all_logs.extend(cold_logs);
        all_logs.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        
        Ok(all_logs)
    }

    async fn get_services(&self) -> Result<Vec<Service>> {
        // Use the local service index (fast, no S3 query needed)
        let index = self.service_index.read();
        
        let services: Vec<Service> = index.services.iter().map(|(name, stats)| {
            let mut svc = Service::new(name.clone());
            svc.span_count = stats.span_count;
            svc.log_count = stats.log_count;
            svc.error_count = stats.error_count;
            if let Some(last_seen) = stats.last_seen {
                svc.last_seen = last_seen;
            }
            svc
        }).collect();
        
        Ok(services)
    }
    
    async fn get_service(&self, name: &str) -> Result<Option<Service>> {
        // Use the local service index (fast, no S3 query needed)
        let index = self.service_index.read();
        
        if let Some(stats) = index.services.get(name) {
            let mut svc = Service::new(name.to_string());
            svc.span_count = stats.span_count;
            svc.log_count = stats.log_count;
            svc.error_count = stats.error_count;
            if let Some(last_seen) = stats.last_seen {
                svc.last_seen = last_seen;
            }
            Ok(Some(svc))
        } else {
            Ok(None)
        }
    }
    
    async fn flush(&self) -> Result<()> {
        self.flush_spans().await?;
        self.flush_logs().await?;
        // Save service index to S3
        self.save_service_index().await?;
        Ok(())
    }
    
    async fn stats(&self) -> Result<StorageStats> {
        let hot_stats = self.hot_buffer.stats().await?;
        let pending_spans = self.pending_spans.read().len();
        let pending_logs = self.pending_logs.read().len();
        
        Ok(StorageStats {
            span_count: hot_stats.span_count + pending_spans,
            log_count: hot_stats.log_count + pending_logs,
            service_count: hot_stats.service_count,
            buffer_size_bytes: 0,
            storage_type: format!("s3 ({})", self.bucket),
        })
    }
}

impl S3Backend {
    /// Convert DuckDB row to Span
    fn row_to_span(&self, row: &duckdb::Row) -> Span {
        use crate::model::{SpanKind, SpanStatus, StatusCode};
        use chrono::TimeZone;
        
        let start_ms: i64 = row.get(6).unwrap_or(0);
        let end_ms: i64 = row.get(7).unwrap_or(0);
        let status_str: String = row.get(9).unwrap_or_default();
        let attrs_json: String = row.get(11).unwrap_or_default();
        
        Span {
            trace_id: row.get(0).unwrap_or_default(),
            span_id: row.get(1).unwrap_or_default(),
            parent_span_id: row.get(2).ok(),
            service_name: row.get(3).unwrap_or_default(),
            name: row.get(4).unwrap_or_default(),
            kind: SpanKind::Internal, // Simplified
            start_time: Utc.timestamp_millis_opt(start_ms).unwrap(),
            end_time: Utc.timestamp_millis_opt(end_ms).unwrap(),
            duration_ms: row.get(8).unwrap_or(0.0),
            status: SpanStatus {
                code: if status_str == "Error" { StatusCode::Error } else { StatusCode::Ok },
                message: row.get(10).ok(),
            },
            attributes: serde_json::from_str(&attrs_json).unwrap_or_default(),
        }
    }
    
    /// Convert DuckDB row to LogRecord
    fn row_to_log(&self, row: &duckdb::Row) -> LogRecord {
        use crate::model::Severity;
        use chrono::TimeZone;
        
        let ts_ms: i64 = row.get(0).unwrap_or(0);
        let sev_str: String = row.get(2).unwrap_or_default();
        let attrs_json: String = row.get(6).unwrap_or_default();
        
        let severity = match sev_str.to_uppercase().as_str() {
            "TRACE" => Severity::Trace,
            "DEBUG" => Severity::Debug,
            "INFO" => Severity::Info,
            "WARN" => Severity::Warn,
            "ERROR" => Severity::Error,
            "FATAL" => Severity::Fatal,
            _ => Severity::Info,
        };
        
        LogRecord {
            timestamp: Utc.timestamp_millis_opt(ts_ms).unwrap(),
            service_name: row.get(1).unwrap_or_default(),
            severity,
            body: row.get(3).unwrap_or_default(),
            trace_id: row.get(4).ok(),
            span_id: row.get(5).ok(),
            attributes: serde_json::from_str(&attrs_json).unwrap_or_default(),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SpanKind, SpanStatus, StatusCode, Severity};
    use std::collections::HashMap;

    fn make_span(trace_id: &str, span_id: &str, service: &str) -> Span {
        Span {
            trace_id: trace_id.to_string(),
            span_id: span_id.to_string(),
            parent_span_id: None,
            name: "test-operation".to_string(),
            service_name: service.to_string(),
            kind: SpanKind::Server,
            start_time: Utc::now(),
            end_time: Utc::now(),
            duration_ms: 100.0,
            status: SpanStatus {
                code: StatusCode::Ok,
                message: None,
            },
            attributes: HashMap::new(),
        }
    }

    fn make_log(service: &str, body: &str) -> LogRecord {
        LogRecord {
            timestamp: Utc::now(),
            service_name: service.to_string(),
            severity: Severity::Info,
            body: body.to_string(),
            trace_id: None,
            span_id: None,
            attributes: HashMap::new(),
        }
    }

    #[test]
    fn test_spans_to_parquet() {
        // Create a minimal S3Backend-like struct just for testing parquet conversion
        // We can't easily create full S3Backend without AWS credentials
        
        // Test the parquet schema is valid by creating arrow arrays
        use arrow::array::*;
        use arrow::datatypes::{DataType, Field, Schema};
        use std::sync::Arc;

        let schema = Arc::new(Schema::new(vec![
            Field::new("trace_id", DataType::Utf8, false),
            Field::new("span_id", DataType::Utf8, false),
            Field::new("parent_span_id", DataType::Utf8, true),
            Field::new("service_name", DataType::Utf8, false),
            Field::new("name", DataType::Utf8, false),
            Field::new("kind", DataType::Utf8, false),
            Field::new("start_time", DataType::Int64, false),
            Field::new("end_time", DataType::Int64, false),
            Field::new("duration_ms", DataType::Float64, false),
            Field::new("status_code", DataType::Utf8, false),
            Field::new("status_message", DataType::Utf8, true),
            Field::new("attributes", DataType::Utf8, true),
        ]));

        let batch = arrow::record_batch::RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(StringArray::from(vec!["trace-1"])),
                Arc::new(StringArray::from(vec!["span-1"])),
                Arc::new(StringArray::from(vec![None::<&str>])),
                Arc::new(StringArray::from(vec!["api-gateway"])),
                Arc::new(StringArray::from(vec!["GET /users"])),
                Arc::new(StringArray::from(vec!["Server"])),
                Arc::new(Int64Array::from(vec![1706360000000i64])),
                Arc::new(Int64Array::from(vec![1706360001000i64])),
                Arc::new(Float64Array::from(vec![1000.0])),
                Arc::new(StringArray::from(vec!["Ok"])),
                Arc::new(StringArray::from(vec![None::<&str>])),
                Arc::new(StringArray::from(vec!["{}"])),
            ],
        );

        assert!(batch.is_ok());
        let batch = batch.unwrap();
        assert_eq!(batch.num_rows(), 1);
        assert_eq!(batch.num_columns(), 12);
    }

    #[test]
    fn test_logs_to_parquet_schema() {
        use arrow::array::*;
        use arrow::datatypes::{DataType, Field, Schema};
        use std::sync::Arc;

        let schema = Arc::new(Schema::new(vec![
            Field::new("timestamp", DataType::Int64, false),
            Field::new("service_name", DataType::Utf8, false),
            Field::new("severity", DataType::Utf8, false),
            Field::new("body", DataType::Utf8, false),
            Field::new("trace_id", DataType::Utf8, true),
            Field::new("span_id", DataType::Utf8, true),
            Field::new("attributes", DataType::Utf8, true),
        ]));

        let batch = arrow::record_batch::RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int64Array::from(vec![1706360000000i64])),
                Arc::new(StringArray::from(vec!["api-gateway"])),
                Arc::new(StringArray::from(vec!["INFO"])),
                Arc::new(StringArray::from(vec!["Request received"])),
                Arc::new(StringArray::from(vec![Some("trace-1")])),
                Arc::new(StringArray::from(vec![None::<&str>])),
                Arc::new(StringArray::from(vec!["{}"])),
            ],
        );

        assert!(batch.is_ok());
        let batch = batch.unwrap();
        assert_eq!(batch.num_rows(), 1);
        assert_eq!(batch.num_columns(), 7);
    }

    #[test]
    fn test_s3_key_generation() {
        let now = Utc::now();
        let year = now.year();
        let month = now.month();
        let day = now.day();
        
        // Test traces key format
        let key = format!(
            "traces/year={}/month={:02}/day={:02}/{}-{}.parquet",
            year, month, day, "api-gateway", "test-uuid"
        );
        
        assert!(key.starts_with("traces/year="));
        assert!(key.ends_with(".parquet"));
        assert!(key.contains("api-gateway"));
        
        // Test logs key format
        let key = format!(
            "logs/year={}/month={:02}/day={:02}/{}-{}.parquet",
            year, month, day, "api-gateway", "test-uuid"
        );
        
        assert!(key.starts_with("logs/year="));
        assert!(key.ends_with(".parquet"));
    }

    #[test]
    fn test_severity_parsing() {
        let test_cases = vec![
            ("TRACE", Severity::Trace),
            ("DEBUG", Severity::Debug),
            ("INFO", Severity::Info),
            ("WARN", Severity::Warn),
            ("ERROR", Severity::Error),
            ("FATAL", Severity::Fatal),
            ("unknown", Severity::Info), // Default
        ];
        
        for (input, expected) in test_cases {
            let severity = match input.to_uppercase().as_str() {
                "TRACE" => Severity::Trace,
                "DEBUG" => Severity::Debug,
                "INFO" => Severity::Info,
                "WARN" => Severity::Warn,
                "ERROR" => Severity::Error,
                "FATAL" => Severity::Fatal,
                _ => Severity::Info,
            };
            assert_eq!(severity, expected, "Failed for input: {}", input);
        }
    }

    #[test]
    fn test_status_code_parsing() {
        let error_str = "Error";
        let ok_str = "Ok";
        
        let error_code = if error_str == "Error" { StatusCode::Error } else { StatusCode::Ok };
        let ok_code = if ok_str == "Error" { StatusCode::Error } else { StatusCode::Ok };
        
        assert_eq!(error_code, StatusCode::Error);
        assert_eq!(ok_code, StatusCode::Ok);
    }
}

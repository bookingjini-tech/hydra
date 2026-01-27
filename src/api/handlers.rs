//! HTTP request handlers

use crate::api::keys::{validate_admin_key, ErrorResponse};
use crate::model::{LogRecord, Service, Span};
use crate::storage::Store;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode, Uri},
    response::{Html, IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use rust_embed::Embed;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Embed)]
#[folder = "ui/dist"]
struct UiAssets;

/// Query parameters for traces
#[derive(Debug, Deserialize, ToSchema)]
pub struct TraceQueryParams {
    /// Filter by service name
    pub service: Option<String>,
    /// Start time (ISO 8601)
    pub from: Option<DateTime<Utc>>,
    /// End time (ISO 8601)
    pub to: Option<DateTime<Utc>>,
    /// Minimum duration in milliseconds
    pub min_duration_ms: Option<f64>,
    /// Filter by error status only
    pub errors_only: Option<bool>,
    /// Maximum results
    #[serde(default = "default_limit")]
    pub limit: usize,
}

/// Query parameters for logs
#[derive(Debug, Deserialize, ToSchema)]
pub struct LogQueryParams {
    /// Filter by service name
    pub service: Option<String>,
    /// Start time (ISO 8601)
    pub from: Option<DateTime<Utc>>,
    /// End time (ISO 8601)
    pub to: Option<DateTime<Utc>>,
    /// Filter by severity (TRACE, DEBUG, INFO, WARN, ERROR, FATAL)
    pub severity: Option<String>,
    /// Search in log body
    pub search: Option<String>,
    /// Filter by trace ID
    pub trace_id: Option<String>,
    /// Maximum results
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    100
}

/// Health check response
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    /// Service status
    pub status: String,
    /// Storage backend type
    pub storage: String,
    /// Current server timestamp
    pub timestamp: DateTime<Utc>,
}

/// Get health status
#[utoipa::path(
    get,
    path = "/api/health",
    responses(
        (status = 200, description = "Service is healthy", body = HealthResponse)
    ),
    tag = "Health"
)]
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
        storage: "memory".to_string(), // TODO: get from config
        timestamp: Utc::now(),
    })
}

/// List all discovered services
#[utoipa::path(
    get,
    path = "/api/services",
    responses(
        (status = 200, description = "List of services", body = Vec<Service>),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("admin_key" = [])),
    tag = "Query"
)]
pub async fn list_services(
    headers: HeaderMap,
    State(store): State<Store>,
) -> Result<Json<Vec<Service>>, (StatusCode, Json<ErrorResponse>)> {
    validate_admin_key(&headers)?;
    Ok(Json(store.get_services().await))
}

/// Query traces with filters
#[utoipa::path(
    get,
    path = "/api/traces",
    params(
        ("service" = Option<String>, Query, description = "Filter by service name"),
        ("from" = Option<String>, Query, description = "Start time (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End time (ISO 8601)"),
        ("min_duration_ms" = Option<f64>, Query, description = "Minimum duration in ms"),
        ("errors_only" = Option<bool>, Query, description = "Only return errors"),
        ("limit" = Option<usize>, Query, description = "Maximum results (default: 100)")
    ),
    responses(
        (status = 200, description = "List of traces", body = Vec<Span>),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("admin_key" = [])),
    tag = "Query"
)]
pub async fn list_spans(
    headers: HeaderMap,
    State(store): State<Store>,
    Query(params): Query<TraceQueryParams>,
) -> Result<Json<Vec<Span>>, (StatusCode, Json<ErrorResponse>)> {
    validate_admin_key(&headers)?;
    
    use crate::storage::TraceQuery;
    
    let query = TraceQuery {
        service: params.service,
        from: params.from,
        to: params.to,
        min_duration_ms: params.min_duration_ms,
        status_error: params.errors_only,
        limit: params.limit,
    };
    
    Ok(Json(store.query_traces(query).await))
}

/// Query logs with filters
#[utoipa::path(
    get,
    path = "/api/logs",
    params(
        ("service" = Option<String>, Query, description = "Filter by service name"),
        ("from" = Option<String>, Query, description = "Start time (ISO 8601)"),
        ("to" = Option<String>, Query, description = "End time (ISO 8601)"),
        ("severity" = Option<String>, Query, description = "Filter by severity"),
        ("search" = Option<String>, Query, description = "Search in log body"),
        ("trace_id" = Option<String>, Query, description = "Filter by trace ID"),
        ("limit" = Option<usize>, Query, description = "Maximum results (default: 100)")
    ),
    responses(
        (status = 200, description = "List of logs", body = Vec<LogRecord>),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("admin_key" = [])),
    tag = "Query"
)]
pub async fn list_logs(
    headers: HeaderMap,
    State(store): State<Store>,
    Query(params): Query<LogQueryParams>,
) -> Result<Json<Vec<LogRecord>>, (StatusCode, Json<ErrorResponse>)> {
    validate_admin_key(&headers)?;
    
    use crate::storage::LogQuery;
    
    let query = LogQuery {
        service: params.service,
        from: params.from,
        to: params.to,
        severity: params.severity,
        search: params.search,
        trace_id: params.trace_id,
        limit: params.limit,
    };
    
    Ok(Json(store.query_logs(query).await))
}

/// Trace response with spans and related logs
#[derive(Serialize, ToSchema)]
pub struct TraceResponse {
    /// Trace ID
    pub trace_id: String,
    /// All spans in this trace
    pub spans: Vec<Span>,
    /// Related logs
    pub logs: Vec<LogRecord>,
}

/// Get a single trace by ID with all spans and related logs
#[utoipa::path(
    get,
    path = "/api/traces/{trace_id}",
    params(
        ("trace_id" = String, Path, description = "Trace ID to retrieve")
    ),
    responses(
        (status = 200, description = "Trace found", body = TraceResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Trace not found")
    ),
    security(("admin_key" = [])),
    tag = "Query"
)]
pub async fn get_trace(
    headers: HeaderMap,
    State(store): State<Store>,
    Path(trace_id): Path<String>,
) -> Result<Json<TraceResponse>, (StatusCode, Json<ErrorResponse>)> {
    validate_admin_key(&headers)?;
    
    let spans = store.get_trace(&trace_id).await.unwrap_or_default();
    let logs = store.get_logs_for_trace(&trace_id).await;

    // Return 404 only if we have neither spans nor logs
    if spans.is_empty() && logs.is_empty() {
        return Err((StatusCode::NOT_FOUND, Json(ErrorResponse { error: "Trace not found".to_string() })));
    }

    Ok(Json(TraceResponse {
        trace_id,
        spans,
        logs,
    }))
}

pub async fn serve_ui(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');

    // Try to serve the exact file
    if let Some(content) = UiAssets::get(path) {
        let mime = mime_guess::from_path(path).first_or_octet_stream();
        return (
            [(header::CONTENT_TYPE, mime.as_ref())],
            content.data.into_owned(),
        )
            .into_response();
    }

    // Fallback to index.html for SPA routing
    match UiAssets::get("index.html") {
        Some(content) => Html(String::from_utf8_lossy(&content.data).to_string()).into_response(),
        None => (StatusCode::OK, Html(include_str!("../../ui/fallback.html"))).into_response(),
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trace_query_params_defaults() {
        let json = r#"{}"#;
        let params: TraceQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.limit, 100);
        assert!(params.service.is_none());
        assert!(params.from.is_none());
        assert!(params.errors_only.is_none());
    }

    #[test]
    fn test_trace_query_params_with_values() {
        let json = r#"{"service": "api-gateway", "limit": 50, "errors_only": true}"#;
        let params: TraceQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.service, Some("api-gateway".to_string()));
        assert_eq!(params.limit, 50);
        assert_eq!(params.errors_only, Some(true));
    }

    #[test]
    fn test_log_query_params_defaults() {
        let json = r#"{}"#;
        let params: LogQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.limit, 100);
        assert!(params.service.is_none());
        assert!(params.severity.is_none());
        assert!(params.search.is_none());
    }

    #[test]
    fn test_log_query_params_with_values() {
        let json = r#"{"service": "api", "severity": "ERROR", "search": "connection"}"#;
        let params: LogQueryParams = serde_json::from_str(json).unwrap();
        assert_eq!(params.service, Some("api".to_string()));
        assert_eq!(params.severity, Some("ERROR".to_string()));
        assert_eq!(params.search, Some("connection".to_string()));
    }

    #[test]
    fn test_health_response_serialization() {
        let response = HealthResponse {
            status: "healthy".to_string(),
            storage: "memory".to_string(),
            timestamp: Utc::now(),
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("healthy"));
        assert!(json.contains("memory"));
        assert!(json.contains("timestamp"));
    }

    #[test]
    fn test_trace_response_serialization() {
        let response = TraceResponse {
            trace_id: "abc123".to_string(),
            spans: vec![],
            logs: vec![],
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("abc123"));
        assert!(json.contains("spans"));
        assert!(json.contains("logs"));
    }
}

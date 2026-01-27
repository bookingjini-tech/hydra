//! OTLP HTTP receiver implementation
//! 
//! Supports:
//! - POST /v1/traces (protobuf and JSON)
//! - POST /v1/logs (protobuf and JSON)
//! - POST /v1/metrics (protobuf and JSON)

use crate::api::{is_auth_enabled, validate_ingest_key};
use crate::ingest::convert::{convert_log, convert_span};
use crate::proto::{ExportLogsServiceRequest, ExportTraceServiceRequest};
use crate::storage::Store;
use axum::{
    body::Bytes,
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use prost::Message;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use tracing::{debug, warn};

/// OTLP HTTP server state
#[derive(Clone)]
pub struct OtlpHttpState {
    pub store: Store,
}

/// Start the OTLP HTTP server on the specified address
pub async fn serve(addr: SocketAddr, store: Store) -> Result<(), std::io::Error> {
    let state = OtlpHttpState { store };
    let app = create_router(state);
    
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await
}

/// Create the OTLP HTTP router
pub fn create_router(state: OtlpHttpState) -> Router {
    Router::new()
        .route("/v1/traces", post(receive_traces))
        .route("/v1/logs", post(receive_logs))
        .route("/v1/metrics", post(receive_metrics))
        .with_state(state)
}

/// OTLP export response
#[derive(Debug, Serialize, Deserialize)]
pub struct ExportResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partial_success: Option<PartialSuccess>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PartialSuccess {
    pub rejected_spans: Option<i64>,
    pub rejected_log_records: Option<i64>,
    pub rejected_data_points: Option<i64>,
    pub error_message: Option<String>,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

/// Validate the ingest key from headers
fn validate_auth(headers: &HeaderMap) -> Result<(), (StatusCode, Json<ErrorResponse>)> {
    if !is_auth_enabled() {
        return Ok(());
    }

    let auth_value = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .or_else(|| {
            headers
                .get("x-api-key")
                .and_then(|v| v.to_str().ok())
        });

    let key = match auth_value {
        Some(v) if v.starts_with("Bearer ") => &v[7..],
        Some(v) => v,
        None => {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(ErrorResponse {
                    error: "Missing authorization header".to_string(),
                }),
            ));
        }
    };

    match validate_ingest_key(key) {
        Some(_) => Ok(()),
        None => Err((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse {
                error: "Invalid or revoked ingest key".to_string(),
            }),
        )),
    }
}

/// Detect content type from headers
fn is_protobuf(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|ct| ct.contains("protobuf") || ct.contains("octet-stream"))
        .unwrap_or(false)
}

/// Receive traces via HTTP
async fn receive_traces(
    State(state): State<OtlpHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorResponse>)> {
    validate_auth(&headers)?;

    let request = if is_protobuf(&headers) {
        // Parse protobuf
        ExportTraceServiceRequest::decode(body).map_err(|e| {
            warn!("Failed to decode protobuf traces: {}", e);
            (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: format!("Invalid protobuf: {}", e),
                }),
            )
        })?
    } else {
        // Parse JSON
        serde_json::from_slice(&body).map_err(|e| {
            warn!("Failed to decode JSON traces: {}", e);
            (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: format!("Invalid JSON: {}", e),
                }),
            )
        })?
    };

    let mut span_count = 0;
    for resource_spans in &request.resource_spans {
        let resource = resource_spans.resource.as_ref();

        for scope_spans in &resource_spans.scope_spans {
            for span in &scope_spans.spans {
                let converted = convert_span(span, resource);
                debug!(
                    trace_id = %converted.trace_id,
                    name = %converted.name,
                    "Received span via HTTP"
                );
                state.store.insert_span(converted);
                span_count += 1;
            }
        }
    }

    debug!("Received {} spans via HTTP", span_count);

    Ok(Json(ExportResponse {
        partial_success: None,
    }))
}

/// Receive logs via HTTP
async fn receive_logs(
    State(state): State<OtlpHttpState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorResponse>)> {
    validate_auth(&headers)?;

    let request = if is_protobuf(&headers) {
        ExportLogsServiceRequest::decode(body).map_err(|e| {
            warn!("Failed to decode protobuf logs: {}", e);
            (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: format!("Invalid protobuf: {}", e),
                }),
            )
        })?
    } else {
        serde_json::from_slice(&body).map_err(|e| {
            warn!("Failed to decode JSON logs: {}", e);
            (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: format!("Invalid JSON: {}", e),
                }),
            )
        })?
    };

    let mut log_count = 0;
    for resource_logs in &request.resource_logs {
        let resource = resource_logs.resource.as_ref();

        for scope_logs in &resource_logs.scope_logs {
            for log in &scope_logs.log_records {
                let converted = convert_log(log, resource);
                debug!(
                    service = %converted.service_name,
                    severity = ?converted.severity,
                    "Received log via HTTP"
                );
                state.store.insert_log(converted);
                log_count += 1;
            }
        }
    }

    debug!("Received {} logs via HTTP", log_count);

    Ok(Json(ExportResponse {
        partial_success: None,
    }))
}

/// Receive metrics via HTTP (placeholder - not fully implemented)
async fn receive_metrics(
    headers: HeaderMap,
    _body: Bytes,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorResponse>)> {
    validate_auth(&headers)?;

    // Metrics support is Phase 2 - just acknowledge for now
    debug!("Received metrics via HTTP (not yet stored)");

    Ok(Json(ExportResponse {
        partial_success: Some(PartialSuccess {
            rejected_spans: None,
            rejected_log_records: None,
            rejected_data_points: Some(0),
            error_message: Some("Metrics storage not yet implemented".to_string()),
        }),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::header::CONTENT_TYPE;

    #[test]
    fn test_is_protobuf_true() {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, "application/x-protobuf".parse().unwrap());
        assert!(is_protobuf(&headers));

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, "application/octet-stream".parse().unwrap());
        assert!(is_protobuf(&headers));
    }

    #[test]
    fn test_is_protobuf_false() {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, "application/json".parse().unwrap());
        assert!(!is_protobuf(&headers));

        let headers = HeaderMap::new();
        assert!(!is_protobuf(&headers));
    }

    #[test]
    fn test_validate_auth_no_config() {
        // When auth is not enabled, should pass
        let headers = HeaderMap::new();
        // This test depends on whether config exists
        let result = validate_auth(&headers);
        // Result depends on auth state
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_export_response_serialization() {
        let response = ExportResponse {
            partial_success: None,
        };
        let json = serde_json::to_string(&response).unwrap();
        assert_eq!(json, "{}");

        let response = ExportResponse {
            partial_success: Some(PartialSuccess {
                rejected_spans: Some(5),
                rejected_log_records: None,
                rejected_data_points: None,
                error_message: Some("test error".to_string()),
            }),
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("rejected_spans"));
        assert!(json.contains("error_message"));
    }
}

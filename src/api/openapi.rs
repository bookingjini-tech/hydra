//! OpenAPI specification generation

#![allow(dead_code)]

use crate::api::handlers::{self, HealthResponse, TraceQueryParams, LogQueryParams, TraceResponse};
use crate::api::keys::{CreateKeyRequest, CreateKeyResponse, KeyInfo, ErrorResponse};
use crate::model::{LogRecord, Service, Severity, Span, SpanKind, SpanStatus, StatusCode};
use utoipa::openapi::security::{ApiKey, ApiKeyValue, SecurityScheme};
use utoipa::{Modify, OpenApi};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Hydra Observability API",
        version = "1.0.0",
        description = "Production-ready observability platform API for traces, logs, and metrics.",
        license(name = "MIT", url = "https://opensource.org/licenses/MIT"),
        contact(name = "Hydra Team")
    ),
    servers(
        (url = "http://localhost:8080", description = "Local development"),
    ),
    paths(
        handlers::health,
        handlers::list_services,
        handlers::list_spans,
        handlers::list_logs,
        handlers::get_trace,
        create_key,
        list_keys,
        revoke_key,
    ),
    components(
        schemas(
            // Models
            Span, SpanKind, SpanStatus, StatusCode,
            LogRecord, Severity,
            Service,
            // Request/Response types
            HealthResponse, TraceResponse,
            TraceQueryParams, LogQueryParams,
            CreateKeyRequest, CreateKeyResponse, KeyInfo, ErrorResponse,
        )
    ),
    modifiers(&SecurityAddon),
    tags(
        (name = "Health", description = "Health check endpoints"),
        (name = "Query", description = "Query traces, logs, and services"),
        (name = "Keys", description = "API key management (admin only)"),
    )
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "admin_key",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new("Authorization"))),
            );
        }
    }
}

// Dummy path functions for OpenAPI - actual implementations are in keys.rs
#[utoipa::path(
    post,
    path = "/api/keys",
    request_body = CreateKeyRequest,
    responses(
        (status = 200, description = "Key created successfully", body = CreateKeyResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("admin_key" = [])),
    tag = "Keys"
)]
async fn create_key() {}

#[utoipa::path(
    get,
    path = "/api/keys",
    responses(
        (status = 200, description = "List of ingest keys", body = Vec<KeyInfo>),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("admin_key" = [])),
    tag = "Keys"
)]
async fn list_keys() {}

#[utoipa::path(
    delete,
    path = "/api/keys/{key_id}",
    params(
        ("key_id" = String, Path, description = "Key ID to revoke")
    ),
    responses(
        (status = 204, description = "Key revoked successfully"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Key not found", body = ErrorResponse)
    ),
    security(("admin_key" = [])),
    tag = "Keys"
)]
async fn revoke_key() {}

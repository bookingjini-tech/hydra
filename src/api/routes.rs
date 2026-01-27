//! API route definitions

use crate::api::handlers;
use crate::api::keys;
use crate::api::openapi::ApiDoc;
use crate::storage::Store;
use axum::{
    routing::{get, post, delete},
    Router,
};
use tower_http::cors::{Any, CorsLayer};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

pub fn create_router(store: Store) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        // OpenAPI spec and Swagger UI
        .merge(SwaggerUi::new("/swagger-ui").url("/api/openapi.json", ApiDoc::openapi()))
        // Key management (admin only)
        .route("/api/keys", post(keys::create_key))
        .route("/api/keys", get(keys::list_keys))
        .route("/api/keys/:key_id", delete(keys::revoke_key))
        // Query API
        .route("/api/traces", get(handlers::list_spans))
        .route("/api/traces/:trace_id", get(handlers::get_trace))
        .route("/api/logs", get(handlers::list_logs))
        .route("/api/services", get(handlers::list_services))
        // Legacy routes (for backward compatibility)
        .route("/api/spans", get(handlers::list_spans))
        // Health check
        .route("/health", get(handlers::health))
        .route("/api/health", get(handlers::health))
        // UI (serve index.html for all other routes)
        .fallback(handlers::serve_ui)
        .layer(cors)
        .with_state(store)
}

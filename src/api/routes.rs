//! API route definitions

use crate::api::handlers;
use crate::storage::Store;
use axum::{
    routing::get,
    Router,
};
use tower_http::cors::{Any, CorsLayer};

pub fn create_router(store: Store) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        // API routes
        .route("/api/services", get(handlers::list_services))
        .route("/api/spans", get(handlers::list_spans))
        .route("/api/logs", get(handlers::list_logs))
        .route("/api/traces/:trace_id", get(handlers::get_trace))
        // Health check
        .route("/health", get(handlers::health))
        // UI (serve index.html for all other routes)
        .fallback(handlers::serve_ui)
        .layer(cors)
        .with_state(store)
}

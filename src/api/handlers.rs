//! HTTP request handlers

use crate::model::{LogRecord, Service, Span};
use crate::storage::Store;
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode, Uri},
    response::{Html, IntoResponse, Response},
    Json,
};
use rust_embed::Embed;
use serde::{Deserialize, Serialize};

#[derive(Embed)]
#[folder = "ui/dist"]
struct UiAssets;

#[derive(Debug, Deserialize)]
pub struct ListParams {
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    100
}

pub async fn health() -> &'static str {
    "ok"
}

pub async fn list_services(State(store): State<Store>) -> Json<Vec<Service>> {
    Json(store.get_services())
}

pub async fn list_spans(
    State(store): State<Store>,
    Query(params): Query<ListParams>,
) -> Json<Vec<Span>> {
    Json(store.get_recent_spans(params.limit))
}

pub async fn list_logs(
    State(store): State<Store>,
    Query(params): Query<ListParams>,
) -> Json<Vec<LogRecord>> {
    Json(store.get_recent_logs(params.limit))
}

#[derive(Serialize)]
pub struct TraceResponse {
    pub trace_id: String,
    pub spans: Vec<Span>,
    pub logs: Vec<LogRecord>,
}

pub async fn get_trace(
    State(store): State<Store>,
    Path(trace_id): Path<String>,
) -> Result<Json<TraceResponse>, StatusCode> {
    let spans = store.get_trace(&trace_id).unwrap_or_default();
    let logs = store.get_logs_for_trace(&trace_id);

    // Return 404 only if we have neither spans nor logs
    if spans.is_empty() && logs.is_empty() {
        return Err(StatusCode::NOT_FOUND);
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

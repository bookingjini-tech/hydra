#![allow(dead_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;

/// Internal span representation
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Span {
    /// Unique trace identifier
    pub trace_id: String,
    /// Unique span identifier
    pub span_id: String,
    /// Parent span ID (None for root spans)
    pub parent_span_id: Option<String>,
    /// Operation name
    pub name: String,
    /// Service that generated this span
    pub service_name: String,
    /// Span kind
    pub kind: SpanKind,
    /// Start timestamp
    pub start_time: DateTime<Utc>,
    /// End timestamp
    pub end_time: DateTime<Utc>,
    /// Duration in milliseconds
    pub duration_ms: f64,
    /// Span status
    pub status: SpanStatus,
    /// Additional attributes
    pub attributes: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SpanKind {
    Internal,
    Server,
    Client,
    Producer,
    Consumer,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
pub struct SpanStatus {
    /// Status code
    pub code: StatusCode,
    /// Optional status message
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum StatusCode {
    Unset,
    Ok,
    Error,
}

impl Default for SpanStatus {
    fn default() -> Self {
        Self {
            code: StatusCode::Unset,
            message: None,
        }
    }
}

impl Span {
    /// Check if this span is a root span (no parent)
    pub fn is_root(&self) -> bool {
        self.parent_span_id.is_none()
    }

    /// Check if this span has an error status
    pub fn is_error(&self) -> bool {
        self.status.code == StatusCode::Error
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn make_test_span() -> Span {
        Span {
            trace_id: "abc123".to_string(),
            span_id: "span1".to_string(),
            parent_span_id: None,
            name: "GET /api/users".to_string(),
            service_name: "api-gateway".to_string(),
            kind: SpanKind::Server,
            start_time: Utc::now(),
            end_time: Utc::now(),
            duration_ms: 42.5,
            status: SpanStatus::default(),
            attributes: HashMap::new(),
        }
    }

    #[test]
    fn test_is_root_span() {
        let span = make_test_span();
        assert!(span.is_root());

        let child_span = Span {
            parent_span_id: Some("parent123".to_string()),
            ..make_test_span()
        };
        assert!(!child_span.is_root());
    }

    #[test]
    fn test_is_error() {
        let ok_span = Span {
            status: SpanStatus {
                code: StatusCode::Ok,
                message: None,
            },
            ..make_test_span()
        };
        assert!(!ok_span.is_error());

        let error_span = Span {
            status: SpanStatus {
                code: StatusCode::Error,
                message: Some("connection refused".to_string()),
            },
            ..make_test_span()
        };
        assert!(error_span.is_error());
    }

    #[test]
    fn test_default_status() {
        let status = SpanStatus::default();
        assert_eq!(status.code, StatusCode::Unset);
        assert!(status.message.is_none());
    }

    #[test]
    fn test_span_serialization() {
        let span = make_test_span();
        let json = serde_json::to_string(&span).unwrap();

        assert!(json.contains("\"trace_id\":\"abc123\""));
        assert!(json.contains("\"kind\":\"server\""));
    }
}

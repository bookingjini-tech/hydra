use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Auto-discovered service info
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Service {
    /// Service name
    pub name: String,
    /// First time this service was seen
    pub first_seen: DateTime<Utc>,
    /// Last time this service was seen
    pub last_seen: DateTime<Utc>,
    /// Total number of spans received
    pub span_count: u64,
    /// Total number of logs received
    pub log_count: u64,
    /// Total number of errors
    pub error_count: u64,
}

impl Service {
    pub fn new(name: String) -> Self {
        let now = Utc::now();
        Self {
            name,
            first_seen: now,
            last_seen: now,
            span_count: 0,
            log_count: 0,
            error_count: 0,
        }
    }
}

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Auto-discovered service info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Service {
    pub name: String,
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub span_count: u64,
    pub log_count: u64,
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

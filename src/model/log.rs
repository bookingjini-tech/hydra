use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;

/// Internal log record representation
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LogRecord {
    /// Log timestamp
    pub timestamp: DateTime<Utc>,
    /// Service that generated this log
    pub service_name: String,
    /// Log severity level
    pub severity: Severity,
    /// Log message body
    pub body: String,
    /// Associated trace ID (if any)
    pub trace_id: Option<String>,
    /// Associated span ID (if any)
    pub span_id: Option<String>,
    /// Additional attributes
    pub attributes: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

impl Severity {
    pub fn from_number(n: i32) -> Self {
        match n {
            1..=4 => Severity::Trace,
            5..=8 => Severity::Debug,
            9..=12 => Severity::Info,
            13..=16 => Severity::Warn,
            17..=20 => Severity::Error,
            21..=24 => Severity::Fatal,
            _ => Severity::Info,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_severity_from_number() {
        assert_eq!(Severity::from_number(1), Severity::Trace);
        assert_eq!(Severity::from_number(4), Severity::Trace);
        assert_eq!(Severity::from_number(5), Severity::Debug);
        assert_eq!(Severity::from_number(9), Severity::Info);
        assert_eq!(Severity::from_number(13), Severity::Warn);
        assert_eq!(Severity::from_number(17), Severity::Error);
        assert_eq!(Severity::from_number(21), Severity::Fatal);
    }

    #[test]
    fn test_severity_default_for_unknown() {
        assert_eq!(Severity::from_number(0), Severity::Info);
        assert_eq!(Severity::from_number(100), Severity::Info);
        assert_eq!(Severity::from_number(-1), Severity::Info);
    }

    #[test]
    fn test_severity_ordering() {
        assert!(Severity::Trace < Severity::Debug);
        assert!(Severity::Debug < Severity::Info);
        assert!(Severity::Info < Severity::Warn);
        assert!(Severity::Warn < Severity::Error);
        assert!(Severity::Error < Severity::Fatal);
    }

    #[test]
    fn test_severity_error_threshold() {
        assert!(Severity::Error >= Severity::Error);
        assert!(Severity::Fatal >= Severity::Error);
        assert!(!(Severity::Warn >= Severity::Error));
    }
}

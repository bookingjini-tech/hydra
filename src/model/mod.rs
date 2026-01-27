//! Internal data models - simplified from OTLP

mod span;
mod log;
mod service;

pub use span::{Span, SpanKind, SpanStatus, StatusCode};
pub use log::{LogRecord, Severity};
pub use service::Service;

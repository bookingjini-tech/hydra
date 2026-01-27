//! Convert OTLP proto types to internal model

use crate::model::{LogRecord, Severity, Span, SpanKind, SpanStatus, StatusCode};
use crate::proto::{
    AnyValue, KeyValue, ProtoLogRecord, ProtoSpan, ProtoSpanKind, ProtoStatus,
    ProtoStatusCode, Resource, Value,
};
use chrono::{DateTime, Utc};
use std::collections::HashMap;

pub fn convert_span(proto: &ProtoSpan, resource: Option<&Resource>) -> Span {
    let service_name = resource
        .and_then(|r| extract_service_name(&r.attributes))
        .unwrap_or_else(|| "unknown".to_string());

    let start_time = nanos_to_datetime(proto.start_time_unix_nano);
    let end_time = nanos_to_datetime(proto.end_time_unix_nano);
    let duration_ms =
        (proto.end_time_unix_nano - proto.start_time_unix_nano) as f64 / 1_000_000.0;

    Span {
        trace_id: hex::encode(&proto.trace_id),
        span_id: hex::encode(&proto.span_id),
        parent_span_id: if proto.parent_span_id.is_empty() {
            None
        } else {
            Some(hex::encode(&proto.parent_span_id))
        },
        name: proto.name.clone(),
        service_name,
        kind: convert_span_kind(proto.kind()),
        start_time,
        end_time,
        duration_ms,
        status: proto
            .status
            .as_ref()
            .map(convert_status)
            .unwrap_or_default(),
        attributes: convert_attributes(&proto.attributes),
    }
}

pub fn convert_log(proto: &ProtoLogRecord, resource: Option<&Resource>) -> LogRecord {
    let service_name = resource
        .and_then(|r| extract_service_name(&r.attributes))
        .unwrap_or_else(|| "unknown".to_string());

    let timestamp = if proto.time_unix_nano > 0 {
        nanos_to_datetime(proto.time_unix_nano)
    } else {
        nanos_to_datetime(proto.observed_time_unix_nano)
    };

    LogRecord {
        timestamp,
        service_name,
        severity: Severity::from_number(proto.severity_number),
        body: extract_body(&proto.body),
        trace_id: if proto.trace_id.is_empty() {
            None
        } else {
            Some(hex::encode(&proto.trace_id))
        },
        span_id: if proto.span_id.is_empty() {
            None
        } else {
            Some(hex::encode(&proto.span_id))
        },
        attributes: convert_attributes(&proto.attributes),
    }
}

fn convert_span_kind(kind: ProtoSpanKind) -> SpanKind {
    match kind {
        ProtoSpanKind::Server => SpanKind::Server,
        ProtoSpanKind::Client => SpanKind::Client,
        ProtoSpanKind::Producer => SpanKind::Producer,
        ProtoSpanKind::Consumer => SpanKind::Consumer,
        _ => SpanKind::Internal,
    }
}

fn convert_status(status: &ProtoStatus) -> SpanStatus {
    SpanStatus {
        code: match status.code() {
            ProtoStatusCode::Ok => StatusCode::Ok,
            ProtoStatusCode::Error => StatusCode::Error,
            _ => StatusCode::Unset,
        },
        message: if status.message.is_empty() {
            None
        } else {
            Some(status.message.clone())
        },
    }
}

fn convert_attributes(attrs: &[KeyValue]) -> HashMap<String, String> {
    attrs
        .iter()
        .filter_map(|kv| {
            kv.value
                .as_ref()
                .and_then(|v| extract_string_value(v))
                .map(|val| (kv.key.clone(), val))
        })
        .collect()
}

fn extract_service_name(attrs: &[KeyValue]) -> Option<String> {
    attrs
        .iter()
        .find(|kv| kv.key == "service.name")
        .and_then(|kv| kv.value.as_ref())
        .and_then(extract_string_value)
}

fn extract_string_value(value: &AnyValue) -> Option<String> {
    match &value.value {
        Some(Value::StringValue(s)) => Some(s.clone()),
        Some(Value::IntValue(i)) => Some(i.to_string()),
        Some(Value::DoubleValue(d)) => Some(d.to_string()),
        Some(Value::BoolValue(b)) => Some(b.to_string()),
        _ => None,
    }
}

fn extract_body(body: &Option<AnyValue>) -> String {
    body.as_ref()
        .and_then(extract_string_value)
        .unwrap_or_default()
}

fn nanos_to_datetime(nanos: u64) -> DateTime<Utc> {
    DateTime::from_timestamp_nanos(nanos as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nanos_to_datetime() {
        let nanos: u64 = 1704067200_000_000_000; // 2024-01-01 00:00:00 UTC
        let dt = nanos_to_datetime(nanos);
        assert_eq!(dt.format("%Y-%m-%d").to_string(), "2024-01-01");
    }

    #[test]
    fn test_convert_attributes() {
        let attrs = vec![
            KeyValue {
                key: "http.method".to_string(),
                value: Some(AnyValue {
                    value: Some(Value::StringValue("GET".to_string())),
                }),
            },
            KeyValue {
                key: "http.status_code".to_string(),
                value: Some(AnyValue {
                    value: Some(Value::IntValue(200)),
                }),
            },
        ];

        let result = convert_attributes(&attrs);
        assert_eq!(result.get("http.method"), Some(&"GET".to_string()));
        assert_eq!(result.get("http.status_code"), Some(&"200".to_string()));
    }

    #[test]
    fn test_extract_service_name() {
        let attrs = vec![KeyValue {
            key: "service.name".to_string(),
            value: Some(AnyValue {
                value: Some(Value::StringValue("api-gateway".to_string())),
            }),
        }];

        assert_eq!(
            extract_service_name(&attrs),
            Some("api-gateway".to_string())
        );
    }

    #[test]
    fn test_extract_service_name_missing() {
        let attrs = vec![KeyValue {
            key: "other.attr".to_string(),
            value: Some(AnyValue {
                value: Some(Value::StringValue("value".to_string())),
            }),
        }];

        assert_eq!(extract_service_name(&attrs), None);
    }

    #[test]
    fn test_convert_span_kind() {
        assert_eq!(convert_span_kind(ProtoSpanKind::Server), SpanKind::Server);
        assert_eq!(convert_span_kind(ProtoSpanKind::Client), SpanKind::Client);
        assert_eq!(
            convert_span_kind(ProtoSpanKind::Unspecified),
            SpanKind::Internal
        );
    }

    #[test]
    fn test_severity_from_number() {
        assert_eq!(Severity::from_number(9), Severity::Info);
        assert_eq!(Severity::from_number(17), Severity::Error);
    }
}

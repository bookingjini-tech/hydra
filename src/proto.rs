//! Re-export OpenTelemetry proto types

pub use opentelemetry_proto::tonic::collector::{
    logs::v1::{
        logs_service_server::{LogsService, LogsServiceServer},
        ExportLogsServiceRequest, ExportLogsServiceResponse,
    },
    trace::v1::{
        trace_service_server::{TraceService, TraceServiceServer},
        ExportTraceServiceRequest, ExportTraceServiceResponse,
    },
};

pub use opentelemetry_proto::tonic::{
    common::v1::{any_value::Value, AnyValue, KeyValue},
    logs::v1::LogRecord as ProtoLogRecord,
    resource::v1::Resource,
    trace::v1::{span::SpanKind as ProtoSpanKind, Span as ProtoSpan, Status as ProtoStatus, status::StatusCode as ProtoStatusCode},
};

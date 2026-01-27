//! OTLP gRPC server implementation

use crate::api::{is_auth_enabled, validate_ingest_key};
use crate::ingest::convert::{convert_log, convert_span};
use crate::proto::{
    ExportLogsServiceRequest, ExportLogsServiceResponse, ExportTraceServiceRequest,
    ExportTraceServiceResponse, LogsService, LogsServiceServer, TraceService,
    TraceServiceServer,
};
use crate::storage::Store;
use std::net::SocketAddr;
use tonic::{transport::Server, Request, Response, Status};
use tracing::debug;

pub async fn serve(addr: SocketAddr, store: Store) -> Result<(), tonic::transport::Error> {
    let trace_service = TraceServiceImpl {
        store: store.clone(),
    };
    let logs_service = LogsServiceImpl { store };

    Server::builder()
        .add_service(TraceServiceServer::new(trace_service))
        .add_service(LogsServiceServer::new(logs_service))
        .serve(addr)
        .await
}

/// Extract and validate ingest key from gRPC metadata
fn validate_request_key<T>(request: &Request<T>) -> Result<(), Status> {
    // Skip validation if auth is not enabled
    if !is_auth_enabled() {
        return Ok(());
    }

    let metadata = request.metadata();
    
    // Try "authorization" header first (standard)
    let auth_value = metadata
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .or_else(|| {
            // Also try "x-api-key" as fallback
            metadata.get("x-api-key").and_then(|v| v.to_str().ok())
        });

    let key = match auth_value {
        Some(v) if v.starts_with("Bearer ") => &v[7..],
        Some(v) => v,
        None => {
            return Err(Status::unauthenticated(
                "Missing authorization. Use 'authorization: Bearer <key>' or 'x-api-key: <key>'",
            ));
        }
    };

    match validate_ingest_key(key) {
        Some(_key_id) => Ok(()),
        None => Err(Status::unauthenticated("Invalid or revoked ingest key")),
    }
}

struct TraceServiceImpl {
    store: Store,
}

#[tonic::async_trait]
impl TraceService for TraceServiceImpl {
    async fn export(
        &self,
        request: Request<ExportTraceServiceRequest>,
    ) -> Result<Response<ExportTraceServiceResponse>, Status> {
        // Validate ingest key
        validate_request_key(&request)?;
        
        let req = request.into_inner();

        for resource_spans in &req.resource_spans {
            let resource = resource_spans.resource.as_ref();

            for scope_spans in &resource_spans.scope_spans {
                for span in &scope_spans.spans {
                    let converted = convert_span(span, resource);
                    debug!(
                        trace_id = %converted.trace_id,
                        name = %converted.name,
                        "Received span"
                    );
                    self.store.insert_span(converted);
                }
            }
        }

        Ok(Response::new(ExportTraceServiceResponse {
            partial_success: None,
        }))
    }
}

struct LogsServiceImpl {
    store: Store,
}

#[tonic::async_trait]
impl LogsService for LogsServiceImpl {
    async fn export(
        &self,
        request: Request<ExportLogsServiceRequest>,
    ) -> Result<Response<ExportLogsServiceResponse>, Status> {
        // Validate ingest key
        validate_request_key(&request)?;
        
        let req = request.into_inner();

        for resource_logs in &req.resource_logs {
            let resource = resource_logs.resource.as_ref();

            for scope_logs in &resource_logs.scope_logs {
                for log in &scope_logs.log_records {
                    let converted = convert_log(log, resource);
                    debug!(
                        service = %converted.service_name,
                        severity = ?converted.severity,
                        "Received log"
                    );
                    self.store.insert_log(converted);
                }
            }
        }

        Ok(Response::new(ExportLogsServiceResponse {
            partial_success: None,
        }))
    }
}

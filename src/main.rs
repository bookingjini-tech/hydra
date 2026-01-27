mod ingest;
mod storage;
mod api;
mod model;
mod proto;

use std::net::SocketAddr;
use tokio::signal;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize logging
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    info!("Starting Hydra - Local Dev Observability");

    // Initialize shared storage
    let store = storage::Store::new();

    // Start OTLP gRPC server
    let grpc_addr: SocketAddr = "0.0.0.0:4317".parse()?;
    let grpc_handle = tokio::spawn(ingest::grpc::serve(grpc_addr, store.clone()));
    info!("OTLP gRPC listening on {}", grpc_addr);

    // Start HTTP API + UI server
    let http_addr: SocketAddr = "0.0.0.0:8080".parse()?;
    let http_handle = tokio::spawn(api::serve(http_addr, store.clone()));
    info!("Web UI available at http://{}", http_addr);

    // Wait for shutdown signal
    signal::ctrl_c().await?;
    info!("Shutting down...");

    grpc_handle.abort();
    http_handle.abort();

    Ok(())
}

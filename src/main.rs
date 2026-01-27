mod ingest;
mod storage;
mod api;
mod model;
mod proto;
mod config;
mod retention;

use std::net::SocketAddr;
use std::sync::Arc;
use tokio::signal;
use tracing::{info, warn, Level};
use tracing_subscriber::FmtSubscriber;
use console::style;

use storage::{Store, S3Backend};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Check for --setup flag
    let args: Vec<String> = std::env::args().collect();
    let force_setup = args.contains(&"--setup".to_string());
    
    // Try to load config
    let hydra_config = if force_setup {
        // Force setup wizard
        Some(config::run_setup_wizard().await?)
    } else if let Some(env_config) = config::load_from_env() {
        // Config from environment variables (Docker/CI)
        println!("{}", style("Loading config from environment variables...").dim());
        Some(env_config)
    } else if let Some(file_config) = config::load_config()? {
        // Config from file
        println!("{}", style(format!("Loading config from {:?}...", config::config_path()?)).dim());
        println!("  → Storage: {}", file_config.storage.display_name());
        println!("  → Retention: {} days", file_config.retention_days);
        println!();
        Some(file_config)
    } else {
        // No config found, run setup wizard
        Some(config::run_setup_wizard().await?)
    };

    // Initialize logging
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    info!("Starting Hydra - Local Dev Observability");

    // Initialize store with appropriate backend based on config
    let store = if let Some(ref cfg) = hydra_config {
        if cfg.storage.is_memory() {
            Store::new() // Uses MemoryBackend by default
        } else {
            match S3Backend::new(&cfg.storage).await {
                Ok(s3) => Store::with_backend(Arc::new(s3)),
                Err(e) => {
                    warn!("Failed to initialize S3 backend: {}. Falling back to memory.", e);
                    Store::new()
                }
            }
        }
    } else {
        Store::new()
    };

    // Start OTLP gRPC server
    let grpc_addr: SocketAddr = "0.0.0.0:4317".parse()?;
    let grpc_handle = tokio::spawn(ingest::grpc::serve(grpc_addr, store.clone()));
    
    // Start OTLP HTTP server
    let otlp_http_addr: SocketAddr = "0.0.0.0:4318".parse()?;
    let otlp_http_handle = tokio::spawn(ingest::http::serve(otlp_http_addr, store.clone()));
    
    println!("Starting Hydra...");
    println!("  → OTLP gRPC: {}", style(format!("0.0.0.0:4317")).cyan());
    println!("  → OTLP HTTP: {}", style(format!("0.0.0.0:4318")).cyan());
    println!("  → Web UI: {}", style(format!("http://localhost:8080")).cyan());
    
    if let Some(ref cfg) = hydra_config {
        println!("  → Storage: {}", style(cfg.storage.display_name()).cyan());
    }
    println!();
    println!("{}", style("Ready to receive telemetry!").green().bold());
    println!("  → Swagger UI: {}", style("http://localhost:8080/swagger-ui").dim());
    println!();

    // Start HTTP API + UI server
    let http_addr: SocketAddr = "0.0.0.0:8080".parse()?;
    let http_handle = tokio::spawn(api::serve(http_addr, store.clone()));
    
    // Start retention scheduler (if S3 storage)
    let _retention_scheduler = if let Some(ref cfg) = hydra_config {
        if !cfg.storage.is_memory() {
            match retention::start_retention_scheduler().await {
                Ok(scheduler) => Some(scheduler),
                Err(e) => {
                    warn!("Failed to start retention scheduler: {}", e);
                    None
                }
            }
        } else {
            None
        }
    } else {
        None
    };

    // Wait for shutdown signal
    signal::ctrl_c().await?;
    info!("Shutting down...");

    // Abort servers first
    grpc_handle.abort();
    otlp_http_handle.abort();
    http_handle.abort();

    // Flush pending data with timeout (don't block shutdown)
    let flush_result = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        store.flush()
    ).await;
    
    match flush_result {
        Ok(Ok(())) => info!("Data flushed successfully"),
        Ok(Err(e)) => warn!("Failed to flush data: {}", e),
        Err(_) => warn!("Flush timed out after 5 seconds"),
    }

    Ok(())
}

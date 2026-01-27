//! HTTP API and Web UI

mod handlers;
mod routes;

use crate::storage::Store;
use std::net::SocketAddr;

pub async fn serve(addr: SocketAddr, store: Store) -> Result<(), std::io::Error> {
    let app = routes::create_router(store);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await
}

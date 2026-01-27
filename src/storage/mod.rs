//! Storage backends for Hydra
//! 
//! Supports:
//! - Memory: In-memory ring buffers (ephemeral, for development)
//! - S3: S3 + Parquet + DuckDB (persistent, for production)

#![allow(unused_imports)]

mod backend;
mod memory;
mod ring_buffer;
mod s3;
mod store;

pub use backend::{StorageBackend, TraceQuery, LogQuery};
pub use memory::MemoryBackend;
pub use ring_buffer::RingBuffer;
pub use s3::S3Backend;
pub use store::Store;

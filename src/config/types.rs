//! Configuration types

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Main Hydra configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HydraConfig {
    pub storage: StorageConfig,
    pub retention_days: u32,
    pub admin_key_hash: String,
    pub ingest_keys: Vec<IngestKey>,
    pub created_at: DateTime<Utc>,
}

/// Storage backend configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum StorageConfig {
    /// In-memory storage (ephemeral, for development)
    Memory,
    
    /// S3-compatible storage (persistent, for production)
    S3 {
        bucket: String,
        region: String,
        access_key_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        secret_access_key: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        endpoint: Option<String>,
    },
}

impl StorageConfig {
    pub fn is_memory(&self) -> bool {
        matches!(self, StorageConfig::Memory)
    }
    
    #[allow(dead_code)]
    pub fn is_s3(&self) -> bool {
        matches!(self, StorageConfig::S3 { .. })
    }
    
    pub fn display_name(&self) -> String {
        match self {
            StorageConfig::Memory => "Memory (ephemeral)".to_string(),
            StorageConfig::S3 { bucket, .. } => format!("S3 ({})", bucket),
        }
    }
}

/// Ingest key for OTLP authentication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestKey {
    pub id: String,
    pub name: String,
    pub key_hash: String,
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked: bool,
}

impl IngestKey {
    pub fn new(id: String, name: String, key_hash: String) -> Self {
        Self {
            id,
            name,
            key_hash,
            created_at: Utc::now(),
            last_used_at: None,
            revoked: false,
        }
    }
}

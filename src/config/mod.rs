//! Configuration management and setup wizard

mod setup;
mod types;
mod keys;

pub use setup::run_setup_wizard;
pub use types::{HydraConfig, StorageConfig, IngestKey};
pub use keys::{generate_key, hash_key, verify_key, KeyType};

use anyhow::{Context, Result};
use directories::ProjectDirs;
use std::path::PathBuf;
use std::fs;

/// Get the config directory path (~/.hydra/)
pub fn config_dir() -> Result<PathBuf> {
    if let Some(proj_dirs) = ProjectDirs::from("com", "hydra", "hydra") {
        Ok(proj_dirs.config_dir().to_path_buf())
    } else {
        // Fallback to home directory
        let home = dirs_home().context("Could not determine home directory")?;
        Ok(home.join(".hydra"))
    }
}

fn dirs_home() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

/// Get the config file path (~/.hydra/config.json)
pub fn config_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.json"))
}

/// Load config from file
pub fn load_config() -> Result<Option<HydraConfig>> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(None);
    }
    
    let content = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read config from {:?}", path))?;
    
    let config: HydraConfig = serde_json::from_str(&content)
        .with_context(|| "Failed to parse config file")?;
    
    Ok(Some(config))
}

/// Save config to file
pub fn save_config(config: &HydraConfig) -> Result<()> {
    let dir = config_dir()?;
    fs::create_dir_all(&dir)
        .with_context(|| format!("Failed to create config directory {:?}", dir))?;
    
    let path = config_path()?;
    let content = serde_json::to_string_pretty(config)?;
    
    fs::write(&path, content)
        .with_context(|| format!("Failed to write config to {:?}", path))?;
    
    Ok(())
}

/// Check if config exists
#[allow(dead_code)]
pub fn config_exists() -> bool {
    config_path().map(|p| p.exists()).unwrap_or(false)
}

/// Load config from environment variables (for Docker/CI)
pub fn load_from_env() -> Option<HydraConfig> {
    let storage_type = std::env::var("HYDRA_STORAGE").ok()?;
    
    let storage = match storage_type.to_lowercase().as_str() {
        "memory" => StorageConfig::Memory,
        "s3" => {
            let bucket = std::env::var("HYDRA_S3_BUCKET").ok()?;
            let region = std::env::var("HYDRA_S3_REGION").unwrap_or_else(|_| "us-east-1".to_string());
            let access_key_id = std::env::var("HYDRA_S3_ACCESS_KEY_ID").ok()?;
            let secret_access_key = std::env::var("HYDRA_S3_SECRET_ACCESS_KEY").ok()?;
            let endpoint = std::env::var("HYDRA_S3_ENDPOINT").ok();
            
            StorageConfig::S3 {
                bucket,
                region,
                access_key_id,
                secret_access_key: Some(secret_access_key),
                endpoint,
            }
        }
        _ => return None,
    };
    
    let retention_days = std::env::var("HYDRA_RETENTION_DAYS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(30);
    
    // Admin key from env or generate new one
    let admin_key = std::env::var("HYDRA_ADMIN_KEY").ok();
    let admin_key_hash = admin_key
        .map(|k| hash_key(&k))
        .unwrap_or_else(|| hash_key(&generate_key(KeyType::Admin)));
    
    Some(HydraConfig {
        storage,
        retention_days,
        admin_key_hash,
        ingest_keys: vec![],
        created_at: chrono::Utc::now(),
    })
}

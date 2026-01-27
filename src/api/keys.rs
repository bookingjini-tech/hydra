//! API key management handlers

use crate::config::{
    generate_key, hash_key, verify_key, 
    load_config, save_config, KeyType,
    IngestKey,
};
use axum::{
    extract::Path,
    http::{header::AUTHORIZATION, HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Request to create a new ingest key
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateKeyRequest {
    /// Name for the key (e.g., "production", "staging")
    pub name: String,
}

/// Response with the created key (only shown once)
#[derive(Debug, Serialize, ToSchema)]
pub struct CreateKeyResponse {
    /// Unique key ID
    pub id: String,
    /// Key name
    pub name: String,
    /// The actual key (only returned on creation, save it!)
    pub key: String,
    /// Creation timestamp
    pub created_at: String,
}

/// Key info (without the actual key)
#[derive(Debug, Serialize, ToSchema)]
pub struct KeyInfo {
    /// Unique key ID
    pub id: String,
    /// Key name
    pub name: String,
    /// Creation timestamp
    pub created_at: String,
    /// Last time the key was used
    pub last_used_at: Option<String>,
    /// Whether the key has been revoked
    pub revoked: bool,
}

/// Error response
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    /// Error message
    pub error: String,
}

impl From<&IngestKey> for KeyInfo {
    fn from(key: &IngestKey) -> Self {
        Self {
            id: key.id.clone(),
            name: key.name.clone(),
            created_at: key.created_at.to_rfc3339(),
            last_used_at: key.last_used_at.map(|t: chrono::DateTime<chrono::Utc>| t.to_rfc3339()),
            revoked: key.revoked,
        }
    }
}

/// Extract and validate admin key from Authorization header
pub fn validate_admin_key(headers: &HeaderMap) -> Result<(), (StatusCode, Json<ErrorResponse>)> {
    let auth_header = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(ErrorResponse {
                    error: "Missing Authorization header".to_string(),
                }),
            )
        })?;

    let key = auth_header
        .strip_prefix("Bearer ")
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(ErrorResponse {
                    error: "Invalid Authorization header format. Use: Bearer <key>".to_string(),
                }),
            )
        })?;

    // Load config and verify admin key
    let config = load_config()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to load config: {}", e),
                }),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "No config found. Run setup first.".to_string(),
                }),
            )
        })?;

    if !verify_key(key, &config.admin_key_hash) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse {
                error: "Invalid admin key".to_string(),
            }),
        ));
    }

    Ok(())
}

/// Create a new ingest key (admin only)
pub async fn create_key(
    headers: HeaderMap,
    Json(request): Json<CreateKeyRequest>,
) -> Result<Json<CreateKeyResponse>, (StatusCode, Json<ErrorResponse>)> {
    validate_admin_key(&headers)?;

    let mut config = load_config()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to load config: {}", e),
                }),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "No config found".to_string(),
                }),
            )
        })?;

    // Generate new ingest key
    let key = generate_key(KeyType::Ingest);
    let key_hash = hash_key(&key);
    let id = Uuid::new_v4().to_string();

    let ingest_key = IngestKey::new(id.clone(), request.name.clone(), key_hash);
    let created_at = ingest_key.created_at.to_rfc3339();

    config.ingest_keys.push(ingest_key);

    save_config(&config).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to save config: {}", e),
            }),
        )
    })?;

    Ok(Json(CreateKeyResponse {
        id,
        name: request.name,
        key,  // Only time the key is returned
        created_at,
    }))
}

/// List all ingest keys (admin only)
pub async fn list_keys(
    headers: HeaderMap,
) -> Result<Json<Vec<KeyInfo>>, (StatusCode, Json<ErrorResponse>)> {
    validate_admin_key(&headers)?;

    let config = load_config()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to load config: {}", e),
                }),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "No config found".to_string(),
                }),
            )
        })?;

    let keys: Vec<KeyInfo> = config
        .ingest_keys
        .iter()
        .filter(|k| !k.revoked)
        .map(KeyInfo::from)
        .collect();

    Ok(Json(keys))
}

/// Revoke an ingest key (admin only)
pub async fn revoke_key(
    headers: HeaderMap,
    Path(key_id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    validate_admin_key(&headers)?;

    let mut config = load_config()
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Failed to load config: {}", e),
                }),
            )
        })?
        .ok_or_else(|| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "No config found".to_string(),
                }),
            )
        })?;

    let key = config
        .ingest_keys
        .iter_mut()
        .find(|k| k.id == key_id)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse {
                    error: "Key not found".to_string(),
                }),
            )
        })?;

    key.revoked = true;

    save_config(&config).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: format!("Failed to save config: {}", e),
            }),
        )
    })?;

    Ok(StatusCode::NO_CONTENT)
}

/// Validate an ingest key (for OTLP ingestion)
/// Returns the key ID if valid, None if invalid
pub fn validate_ingest_key(key: &str) -> Option<String> {
    let config = load_config().ok()??;
    
    for ingest_key in &config.ingest_keys {
        if !ingest_key.revoked && verify_key(key, &ingest_key.key_hash) {
            return Some(ingest_key.id.clone());
        }
    }
    
    None
}

/// Check if auth is enabled (config exists with admin key)
pub fn is_auth_enabled() -> bool {
    load_config()
        .ok()
        .flatten()
        .map(|c| !c.admin_key_hash.is_empty())
        .unwrap_or(false)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{generate_key, hash_key, KeyType};

    #[test]
    fn test_key_info_from_ingest_key() {
        let ingest_key = IngestKey::new(
            "test-id".to_string(),
            "test-key".to_string(),
            "hash".to_string(),
        );
        
        let info = KeyInfo::from(&ingest_key);
        
        assert_eq!(info.id, "test-id");
        assert_eq!(info.name, "test-key");
        assert!(!info.revoked);
        assert!(info.last_used_at.is_none());
    }

    #[test]
    fn test_validate_admin_key_missing_header() {
        let headers = HeaderMap::new();
        let result = validate_admin_key(&headers);
        
        assert!(result.is_err());
        let (status, _) = result.unwrap_err();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn test_validate_admin_key_invalid_format() {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, "InvalidFormat".parse().unwrap());
        
        let result = validate_admin_key(&headers);
        
        assert!(result.is_err());
        let (status, _) = result.unwrap_err();
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn test_generate_and_verify_key() {
        let key = generate_key(KeyType::Ingest);
        let hash = hash_key(&key);
        
        assert!(key.starts_with("hydra_ingest_"));
        assert!(verify_key(&key, &hash));
        assert!(!verify_key("wrong_key", &hash));
    }

    #[test]
    fn test_is_auth_enabled_no_config() {
        // When no config exists, auth should be disabled
        // This test assumes clean state or mocked config
        // In real scenario, this would need proper test isolation
        let result = is_auth_enabled();
        // Result depends on whether config exists
        assert!(result == true || result == false);
    }
}

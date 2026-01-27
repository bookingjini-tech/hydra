//! Data retention and cleanup
//!
//! Handles automatic deletion of old data based on configured retention period.

use crate::config::{load_config, StorageConfig};
use anyhow::{Context, Result};
use aws_sdk_s3::Client as S3Client;
use chrono::{Duration, Utc};
use tokio_cron_scheduler::{Job, JobScheduler};
use tracing::{info, warn, error};

/// Start the retention cleanup scheduler
pub async fn start_retention_scheduler() -> Result<JobScheduler> {
    let scheduler = JobScheduler::new().await?;
    
    // Run cleanup daily at 2 AM
    let job = Job::new_async("0 0 2 * * *", |_uuid, _lock| {
        Box::pin(async move {
            info!("Starting scheduled retention cleanup");
            if let Err(e) = run_cleanup().await {
                error!("Retention cleanup failed: {}", e);
            }
        })
    })?;
    
    scheduler.add(job).await?;
    scheduler.start().await?;
    
    info!("Retention scheduler started (runs daily at 2 AM)");
    Ok(scheduler)
}

/// Run the retention cleanup manually
pub async fn run_cleanup() -> Result<CleanupStats> {
    let config = load_config()?
        .context("No config found")?;
    
    match &config.storage {
        StorageConfig::Memory => {
            info!("Memory storage - no cleanup needed (data is ephemeral)");
            Ok(CleanupStats::default())
        }
        StorageConfig::S3 { bucket, region, access_key_id, secret_access_key, endpoint } => {
            let retention_days = config.retention_days;
            info!("Running S3 cleanup for bucket {} (retention: {} days)", bucket, retention_days);
            
            cleanup_s3(
                bucket,
                region,
                access_key_id,
                secret_access_key.as_deref().unwrap_or(""),
                endpoint.as_deref(),
                retention_days,
            ).await
        }
    }
}

/// Cleanup statistics
#[derive(Debug, Default)]
pub struct CleanupStats {
    pub files_deleted: usize,
    pub bytes_freed: u64,
    pub errors: usize,
}

/// Cleanup old files from S3
async fn cleanup_s3(
    bucket: &str,
    region: &str,
    access_key_id: &str,
    secret_access_key: &str,
    endpoint: Option<&str>,
    retention_days: u32,
) -> Result<CleanupStats> {
    // Build S3 client
    let creds = aws_sdk_s3::config::Credentials::new(
        access_key_id,
        secret_access_key,
        None,
        None,
        "hydra-retention",
    );

    let mut s3_config = aws_sdk_s3::Config::builder()
        .behavior_version(aws_config::BehaviorVersion::latest())
        .region(aws_sdk_s3::config::Region::new(region.to_string()))
        .credentials_provider(creds);

    if let Some(ep) = endpoint {
        s3_config = s3_config.endpoint_url(ep).force_path_style(true);
    }

    let client = S3Client::from_conf(s3_config.build());
    
    let cutoff_date = Utc::now() - Duration::days(retention_days as i64);
    let mut stats = CleanupStats::default();
    
    // List and delete old files in traces/
    stats = cleanup_prefix(&client, bucket, "traces/", cutoff_date, stats).await?;
    
    // List and delete old files in logs/
    stats = cleanup_prefix(&client, bucket, "logs/", cutoff_date, stats).await?;
    
    info!(
        "Cleanup complete: {} files deleted, {} bytes freed, {} errors",
        stats.files_deleted, stats.bytes_freed, stats.errors
    );
    
    Ok(stats)
}

/// Cleanup files under a specific prefix
async fn cleanup_prefix(
    client: &S3Client,
    bucket: &str,
    prefix: &str,
    cutoff_date: chrono::DateTime<Utc>,
    mut stats: CleanupStats,
) -> Result<CleanupStats> {
    let mut continuation_token: Option<String> = None;
    
    loop {
        let mut request = client
            .list_objects_v2()
            .bucket(bucket)
            .prefix(prefix);
        
        if let Some(token) = continuation_token {
            request = request.continuation_token(token);
        }
        
        let response = request.send().await?;
        
        if let Some(contents) = response.contents {
            for object in contents {
                let key = object.key.as_deref().unwrap_or("");
                
                // Check if file is older than retention period
                // Parse date from key: traces/year=2026/month=01/day=15/...
                if let Some(file_date) = parse_date_from_key(key) {
                    if file_date < cutoff_date {
                        match client.delete_object().bucket(bucket).key(key).send().await {
                            Ok(_) => {
                                stats.files_deleted += 1;
                                stats.bytes_freed += object.size.unwrap_or(0) as u64;
                                info!("Deleted expired file: {}", key);
                            }
                            Err(e) => {
                                warn!("Failed to delete {}: {}", key, e);
                                stats.errors += 1;
                            }
                        }
                    }
                }
            }
        }
        
        // Check if there are more results
        if response.is_truncated.unwrap_or(false) {
            continuation_token = response.next_continuation_token;
        } else {
            break;
        }
    }
    
    Ok(stats)
}

/// Parse date from S3 key path
/// Expected format: traces/year=2026/month=01/day=15/...
fn parse_date_from_key(key: &str) -> Option<chrono::DateTime<Utc>> {
    let parts: Vec<&str> = key.split('/').collect();
    
    let mut year: Option<i32> = None;
    let mut month: Option<u32> = None;
    let mut day: Option<u32> = None;
    
    for part in parts {
        if let Some(y) = part.strip_prefix("year=") {
            year = y.parse().ok();
        } else if let Some(m) = part.strip_prefix("month=") {
            month = m.parse().ok();
        } else if let Some(d) = part.strip_prefix("day=") {
            day = d.parse().ok();
        }
    }
    
    match (year, month, day) {
        (Some(y), Some(m), Some(d)) => {
            chrono::NaiveDate::from_ymd_opt(y, m, d)
                .map(|date| date.and_hms_opt(0, 0, 0))
                .flatten()
                .map(|dt| dt.and_utc())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_date_from_key_valid() {
        let key = "traces/year=2026/month=01/day=15/api-gateway-uuid.parquet";
        let date = parse_date_from_key(key);
        assert!(date.is_some());
        let date = date.unwrap();
        assert_eq!(date.format("%Y-%m-%d").to_string(), "2026-01-15");
    }

    #[test]
    fn test_parse_date_from_key_logs() {
        let key = "logs/year=2025/month=12/day=31/service-uuid.parquet";
        let date = parse_date_from_key(key);
        assert!(date.is_some());
        let date = date.unwrap();
        assert_eq!(date.format("%Y-%m-%d").to_string(), "2025-12-31");
    }

    #[test]
    fn test_parse_date_from_key_invalid() {
        let key = "some/random/path/file.parquet";
        let date = parse_date_from_key(key);
        assert!(date.is_none());
    }

    #[test]
    fn test_parse_date_from_key_partial() {
        let key = "traces/year=2026/month=01/file.parquet";
        let date = parse_date_from_key(key);
        assert!(date.is_none()); // Missing day
    }

    #[test]
    fn test_cleanup_stats_default() {
        let stats = CleanupStats::default();
        assert_eq!(stats.files_deleted, 0);
        assert_eq!(stats.bytes_freed, 0);
        assert_eq!(stats.errors, 0);
    }
}

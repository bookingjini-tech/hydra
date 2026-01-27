//! Interactive setup wizard

use crate::config::{
    types::{HydraConfig, StorageConfig},
    keys::{generate_key, hash_key, KeyType},
    save_config, config_path,
};
use anyhow::{Context, Result};
use console::{style, Term};
use dialoguer::{Input, Password, Select};

/// Run the interactive setup wizard
pub async fn run_setup_wizard() -> Result<HydraConfig> {
    let term = Term::stdout();
    term.clear_screen()?;
    
    print_header();
    
    // Step 1: Storage Type
    let storage = select_storage_type().await?;
    
    // Step 2: Retention Period
    let retention_days = select_retention()?;
    
    // Generate admin key
    let admin_key = generate_key(KeyType::Admin);
    let admin_key_hash = hash_key(&admin_key);
    
    let config = HydraConfig {
        storage,
        retention_days,
        admin_key_hash,
        ingest_keys: vec![],
        created_at: chrono::Utc::now(),
    };
    
    // Save config
    save_config(&config)?;
    
    // Display summary
    print_summary(&config, &admin_key)?;
    
    Ok(config)
}

fn print_header() {
    println!();
    println!("{}", style("╔═══════════════════════════════════════════════════════════════╗").cyan());
    println!("{}", style("║                     HYDRA SETUP WIZARD                        ║").cyan());
    println!("{}", style("╚═══════════════════════════════════════════════════════════════╝").cyan());
    println!();
    println!("Welcome to Hydra! Let's configure your observability platform.");
    println!();
}

async fn select_storage_type() -> Result<StorageConfig> {
    println!("{}", style("STEP 1: Storage Type").bold().underlined());
    println!();
    println!("Where should Hydra store your traces and logs?");
    println!();
    
    let options = vec![
        "Memory (ephemeral, for local development)",
        "S3 (persistent, for production)",
    ];
    
    let selection = Select::new()
        .items(&options)
        .default(0)
        .interact()?;
    
    match selection {
        0 => {
            println!();
            println!("{} Selected in-memory storage", style("✓").green());
            println!();
            Ok(StorageConfig::Memory)
        }
        1 => {
            println!();
            configure_s3().await
        }
        _ => unreachable!(),
    }
}

async fn configure_s3() -> Result<StorageConfig> {
    println!("{}", style("STEP 2: AWS S3 Configuration").bold().underlined());
    println!();
    
    let access_key_id: String = Input::new()
        .with_prompt("AWS Access Key ID")
        .interact_text()?;
    
    let secret_access_key: String = Password::new()
        .with_prompt("AWS Secret Access Key")
        .interact()?;
    
    let bucket: String = Input::new()
        .with_prompt("S3 Bucket Name")
        .interact_text()?;
    
    let region: String = Input::new()
        .with_prompt("AWS Region")
        .default("us-east-1".to_string())
        .interact_text()?;
    
    let use_custom_endpoint = Select::new()
        .with_prompt("Use custom S3 endpoint? (for MinIO, Wasabi, etc.)")
        .items(&["No (use AWS S3)", "Yes (custom endpoint)"])
        .default(0)
        .interact()?;
    
    let endpoint = if use_custom_endpoint == 1 {
        let ep: String = Input::new()
            .with_prompt("S3 Endpoint URL")
            .interact_text()?;
        Some(ep)
    } else {
        None
    };
    
    // Test connection
    println!();
    print!("Testing S3 connection... ");
    
    match test_s3_connection(&access_key_id, &secret_access_key, &bucket, &region, endpoint.as_deref()).await {
        Ok(_) => {
            println!("{}", style("✓ Connected").green());
        }
        Err(e) => {
            println!("{}", style("✗ Failed").red());
            println!();
            println!("{}: {}", style("Error").red().bold(), e);
            println!();
            
            let retry = Select::new()
                .with_prompt("What would you like to do?")
                .items(&["Retry with different credentials", "Continue anyway", "Exit"])
                .default(0)
                .interact()?;
            
            match retry {
                0 => return Box::pin(configure_s3()).await,
                1 => println!("{}", style("⚠ Continuing without verified S3 connection").yellow()),
                _ => std::process::exit(1),
            }
        }
    }
    
    println!();
    
    Ok(StorageConfig::S3 {
        bucket,
        region,
        access_key_id,
        secret_access_key: Some(secret_access_key),
        endpoint,
    })
}

async fn test_s3_connection(
    access_key_id: &str,
    secret_access_key: &str,
    bucket: &str,
    region: &str,
    endpoint: Option<&str>,
) -> Result<()> {
    use aws_config::BehaviorVersion;
    use aws_sdk_s3::config::{Credentials, Region};
    
    let creds = Credentials::new(
        access_key_id,
        secret_access_key,
        None,
        None,
        "hydra-setup",
    );
    
    let mut config_builder = aws_sdk_s3::Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new(region.to_string()))
        .credentials_provider(creds);
    
    if let Some(ep) = endpoint {
        config_builder = config_builder
            .endpoint_url(ep)
            .force_path_style(true);
    }
    
    let client = aws_sdk_s3::Client::from_conf(config_builder.build());
    
    // Try to head the bucket to verify access
    client
        .head_bucket()
        .bucket(bucket)
        .send()
        .await
        .context("Failed to access S3 bucket")?;
    
    Ok(())
}

fn select_retention() -> Result<u32> {
    println!("{}", style("STEP 3: Data Retention").bold().underlined());
    println!();
    println!("How long should Hydra keep your data?");
    println!();
    
    let options = vec![
        "7 days",
        "30 days",
        "90 days",
        "365 days",
        "Custom",
    ];
    
    let selection = Select::new()
        .items(&options)
        .default(1) // 30 days default
        .interact()?;
    
    let days = match selection {
        0 => 7,
        1 => 30,
        2 => 90,
        3 => 365,
        4 => {
            let custom: u32 = Input::new()
                .with_prompt("Enter retention in days")
                .validate_with(|input: &u32| {
                    if *input > 0 && *input <= 3650 {
                        Ok(())
                    } else {
                        Err("Please enter a value between 1 and 3650")
                    }
                })
                .interact_text()?;
            custom
        }
        _ => 30,
    };
    
    println!();
    println!("{} Retention set to {} days", style("✓").green(), days);
    println!();
    
    Ok(days)
}

fn print_summary(config: &HydraConfig, admin_key: &str) -> Result<()> {
    let config_file = config_path()?;
    
    println!("{}", style("═".repeat(65)).cyan());
    println!("{}", style("SETUP COMPLETE").bold().green());
    println!("{}", style("═".repeat(65)).cyan());
    println!();
    println!("  {} Storage: {}", style("✓").green(), config.storage.display_name());
    println!("  {} Retention: {} days", style("✓").green(), config.retention_days);
    println!();
    println!("{}", style("═".repeat(65)).yellow());
    println!("{}", style("  ADMIN KEY").bold().yellow());
    println!();
    println!("  {}", style(admin_key).bold().white());
    println!();
    println!("{}", style("═".repeat(65)).yellow());
    println!();
    println!("  {} {}", style("⚠").yellow().bold(), style("SAVE THIS KEY! It will not be shown again.").yellow());
    println!();
    println!("  Configuration saved to: {}", style(config_file.display()).dim());
    println!();
    
    Ok(())
}

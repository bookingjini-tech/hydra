# Hydra Production Plan

## Overview

Transform Hydra from a local dev tool into a production-ready observability platform with a **simple, decoupled architecture**.

**Key Insight from Discussion:** Keep Hydra standalone and simple. Dashboard is a separate, optional client that uses Hydra's API.

---

## Architecture Decision: Standalone Hydra

### What We Decided

```
┌─────────────────────────────────────────────────────────────────────┐
│                          HYDRA (Rust)                                │
│                                                                      │
│  Standalone observability backend                                    │
│  - OTLP ingestion (port 4317)                                       │
│  - Query API (port 8080)                                            │
│  - S3 + Parquet storage                                             │
│  - DuckDB for queries                                               │
│  - Simple key-based auth (admin key + ingest keys)                  │
│                                                                      │
│  NO users, NO teams, NO RBAC - just keys                            │
└─────────────────────────────────────────────────────────────────────┘
                                │
                                │ Hydra API
                                ▼
┌─────────────────────────────────────────────────────────────────────┐
│                    DASHBOARD (Node.js) - OPTIONAL                    │
│                                                                      │
│  Independent client application                                      │
│  - Better Auth (users, OAuth, sessions)                             │
│  - Teams, RBAC, saved dashboards                                    │
│  - Uses Hydra admin key to query/manage                             │
│  - PostgreSQL for its own data                                      │
│                                                                      │
│  Anyone can build their own dashboard on Hydra's API                │
└─────────────────────────────────────────────────────────────────────┘
```

### Why This Is Better

| Concern | Old Approach | New Approach |
|---------|--------------|--------------|
| Auth complexity | Hydra validates JWTs, syncs with Better-Auth | Hydra has simple keys, Dashboard handles users |
| Coupling | Hydra depends on Dashboard/Better-Auth | Hydra is 100% standalone |
| Flexibility | Only works with our Dashboard | Anyone can build on Hydra API |
| Simplicity | Token sync, JWT validation, RBAC in Rust | Two key types, that's it |

---

## Hydra Key Management

### On First Run

```bash
$ hydra --storage s3 --s3-bucket my-traces
Hydra starting...
============================================
ADMIN KEY: hydra_admin_8f3k2j4h5g6h7j8k9l0m
Save this! It won't be shown again.
============================================
Listening on :8080 (API) and :4317 (OTLP)
```

### Two Key Types

| Key Type | Purpose | Can Do |
|----------|---------|--------|
| Admin Key | Full access | Create/delete ingest keys, query data, manage settings |
| Ingest Key | Send telemetry | Send traces/logs via OTLP only |

### API Endpoints

```bash
# Create ingest key (admin only)
POST /api/keys
Authorization: Bearer hydra_admin_xxx
{"name": "production-services"}
→ {"key": "hydra_ingest_a1b2c3d4", "name": "production-services"}

# List keys (admin only)
GET /api/keys
Authorization: Bearer hydra_admin_xxx
→ [{"id": "...", "name": "production-services", "created_at": "..."}]

# Revoke key (admin only)
DELETE /api/keys/:id
Authorization: Bearer hydra_admin_xxx

# Query traces (admin only)
GET /api/traces?service=api-gateway&from=2026-01-20
Authorization: Bearer hydra_admin_xxx

# OTLP Ingestion (ingest key)
gRPC :4317 with metadata authorization: Bearer hydra_ingest_xxx
```

### Key Storage

For S3 mode, keys stored in S3:
```
s3://my-bucket/
├── _hydra/
│   ├── config.json          # Admin key hash, settings
│   └── ingest_keys.json     # [{id, name, key_hash, created_at}]
├── traces/
│   └── year=2026/month=01/day=27/*.parquet
└── logs/
    └── year=2026/month=01/day=27/*.parquet
```

For local/dev mode: `~/.hydra/keys.json`

---

## Storage Architecture

### Why S3 + Parquet + DuckDB

| Component | Purpose |
|-----------|---------|
| S3 | Cheap, unlimited, durable storage |
| Parquet | Columnar format, compressed, fast analytical reads |
| DuckDB | Query Parquet directly on S3, no data download needed |

### Data Flow

```
Services (OTLP)
    │
    ▼
┌─────────────────────────────────────────┐
│  Hydra                                  │
│                                         │
│  1. Validate ingest key                 │
│  2. Buffer in memory (ring buffer)      │
│  3. Write to WAL (crash safety)         │
│  4. Flush to Parquet every 5 min        │
│  5. Upload to S3                        │
└─────────────────────────────────────────┘
    │
    ▼
┌─────────────────────────────────────────┐
│  S3 Bucket                              │
│                                         │
│  traces/year=2026/month=01/day=27/      │
│    └── api-gateway-14h30m-uuid.parquet  │
│                                         │
│  logs/year=2026/month=01/day=27/        │
│    └── api-gateway-14h30m-uuid.parquet  │
└─────────────────────────────────────────┘
```

### Query Flow

```
User/Dashboard
    │
    │ GET /api/traces?from=2026-01-01&to=2026-01-27
    ▼
┌─────────────────────────────────────────┐
│  Hydra                                  │
│                                         │
│  1. Validate admin key                  │
│  2. Check hot cache (last 1hr)          │
│  3. If older → DuckDB query             │
│     SELECT * FROM read_parquet(         │
│       's3://bucket/traces/2026/01/**'   │
│     ) WHERE ...                         │
│  4. Return results                      │
└─────────────────────────────────────────┘
```

---

## Implementation Phases

### Phase 1: Storage Backend (Day 1)

**Goal:** Replace in-memory storage with S3 + Parquet

```rust
// New storage trait
pub trait StorageBackend: Send + Sync {
    async fn write_traces(&self, traces: Vec<Span>) -> Result<()>;
    async fn write_logs(&self, logs: Vec<LogRecord>) -> Result<()>;
    async fn query_traces(&self, query: TraceQuery) -> Result<Vec<Span>>;
    async fn query_logs(&self, query: LogQuery) -> Result<Vec<LogRecord>>;
}

// Implementations
pub struct MemoryBackend { ... }      // Current behavior
pub struct S3ParquetBackend { ... }   // New
```

**Tasks:**
- [ ] Create `StorageBackend` trait
- [ ] Refactor current in-memory store to implement trait
- [ ] Add S3 client (aws-sdk-s3)
- [ ] Add Parquet writer (parquet crate)
- [ ] Implement S3ParquetBackend
- [ ] Add DuckDB for queries (duckdb crate)
- [ ] Background flusher (memory → Parquet → S3)
- [ ] WAL for crash safety

**Config:**
```bash
HYDRA_STORAGE=s3              # or "memory"
HYDRA_S3_BUCKET=my-traces
HYDRA_S3_REGION=us-east-1
HYDRA_S3_ACCESS_KEY=xxx
HYDRA_S3_SECRET_KEY=xxx
HYDRA_FLUSH_INTERVAL=300      # seconds
HYDRA_RETENTION_DAYS=30
```

### Phase 2: Key Management (Day 1-2)

**Goal:** Admin key + ingest keys

**Tasks:**
- [ ] Generate admin key on first run
- [ ] Store admin key hash in S3/_hydra/config.json
- [ ] API: POST /api/keys (create ingest key)
- [ ] API: GET /api/keys (list keys)
- [ ] API: DELETE /api/keys/:id (revoke)
- [ ] Validate ingest key on OTLP ingestion
- [ ] Validate admin key on query/management APIs

**Data Model:**
```rust
struct HydraConfig {
    admin_key_hash: String,
    created_at: DateTime<Utc>,
}

struct IngestKey {
    id: Uuid,
    name: String,
    key_hash: String,
    created_at: DateTime<Utc>,
    last_used_at: Option<DateTime<Utc>>,
    revoked: bool,
}
```

### Phase 3: Query API (Day 2)

**Goal:** REST API for querying traces/logs

**Endpoints:**
```
GET /api/traces
  ?service=api-gateway
  &from=2026-01-20T00:00:00Z
  &to=2026-01-27T23:59:59Z
  &min_duration_ms=1000
  &status=error
  &limit=100

GET /api/traces/:trace_id
  → Full trace with all spans

GET /api/logs
  ?service=api-gateway
  &from=2026-01-20T00:00:00Z
  &to=2026-01-27T23:59:59Z
  &severity=ERROR
  &search=connection%20refused
  &limit=100

GET /api/services
  → List of discovered services

GET /api/health
  → {"status": "healthy", "s3": "connected", "storage": "s3"}
```

### Phase 4: Retention & Cleanup (Day 2)

**Goal:** Auto-delete old data

**Tasks:**
- [ ] Background job runs daily
- [ ] List S3 objects older than retention period
- [ ] Delete expired objects
- [ ] Optional: S3 lifecycle policy for Glacier transition

### Phase 5: Dashboard Service (Day 3+)

**Goal:** Separate Node.js service for multi-user access

**This is a separate project that uses Hydra's API.**

```
dashboard/
├── src/
│   ├── auth/           # Better Auth setup
│   ├── db/             # PostgreSQL (users, teams, dashboards)
│   ├── routes/
│   │   ├── auth.ts     # Login, OAuth
│   │   ├── teams.ts    # Team management
│   │   ├── keys.ts     # Proxy to Hydra key management
│   │   └── query.ts    # Proxy to Hydra query API
│   └── index.ts
├── package.json
└── .env
    HYDRA_URL=http://hydra:8080
    HYDRA_ADMIN_KEY=hydra_admin_xxx
    DATABASE_URL=postgres://...
```

**Dashboard responsibilities:**
- User authentication (Better Auth)
- Team/org management
- Map users to Hydra ingest keys
- Saved queries, dashboards
- Alerts (calls Hydra API to check conditions)

---

## Interactive Setup Wizard

### First Run Experience

```bash
$ hydra

╔═══════════════════════════════════════════════════════════════╗
║                     HYDRA SETUP WIZARD                        ║
╚═══════════════════════════════════════════════════════════════╝

Welcome to Hydra! Let's configure your observability platform.

┌─────────────────────────────────────────────────────────────────┐
│ STEP 1: Storage Type                                            │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   Where should Hydra store your traces and logs?                │
│                                                                 │
│   [1] Memory (ephemeral, for local development)                 │
│   [2] S3 (persistent, for production)                           │
│                                                                 │
│   Select [1/2]: 2                                               │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────┐
│ STEP 2: AWS S3 Configuration                                    │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   AWS Access Key ID: AKIAIOSFODNN7EXAMPLE                       │
│   AWS Secret Access Key: ********************************       │
│   S3 Bucket Name: my-company-traces                             │
│   AWS Region: us-east-1                                         │
│                                                                 │
│   Testing S3 connection... ✓ Connected                          │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────┐
│ STEP 3: Data Retention                                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   How long should Hydra keep your data?                         │
│                                                                 │
│   [1] 7 days                                                    │
│   [2] 30 days                                                   │
│   [3] 90 days                                                   │
│   [4] 365 days                                                  │
│   [5] Custom                                                    │
│                                                                 │
│   Select [1-5]: 2                                               │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────┐
│ SETUP COMPLETE                                                  │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│   ✓ Storage: S3 (my-company-traces)                             │
│   ✓ Region: us-east-1                                           │
│   ✓ Retention: 30 days                                          │
│                                                                 │
│   ════════════════════════════════════════════════════════════  │
│   ADMIN KEY: hydra_admin_8f3k2j4h5g6h7j8k9l0m                   │
│   ════════════════════════════════════════════════════════════  │
│                                                                 │
│   ⚠️  SAVE THIS KEY! It will not be shown again.                │
│                                                                 │
│   Configuration saved to: ~/.hydra/config.json                  │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘

Starting Hydra...
  → OTLP gRPC: 0.0.0.0:4317
  → OTLP HTTP: 0.0.0.0:4318
  → Web UI: http://localhost:8080
  → Storage: S3 (my-company-traces)

Ready to receive telemetry!
```

### Setup Flow Logic

```rust
pub async fn run_setup_wizard() -> Result<HydraConfig> {
    println!("Welcome to Hydra! Let's configure your observability platform.\n");
    
    // Step 1: Storage Type
    let storage_type = prompt_select(
        "Where should Hydra store your traces and logs?",
        &["Memory (ephemeral, for local development)", 
          "S3 (persistent, for production)"]
    )?;
    
    let config = match storage_type {
        0 => {
            // Memory mode - no further config needed
            HydraConfig {
                storage: StorageConfig::Memory,
                retention_days: 1, // 1 day for memory mode
                admin_key: generate_admin_key(),
            }
        }
        1 => {
            // S3 mode - ask for credentials
            let access_key = prompt_input("AWS Access Key ID")?;
            let secret_key = prompt_password("AWS Secret Access Key")?;
            let bucket = prompt_input("S3 Bucket Name")?;
            let region = prompt_input_with_default("AWS Region", "us-east-1")?;
            
            // Test connection
            print!("Testing S3 connection... ");
            test_s3_connection(&access_key, &secret_key, &bucket, &region).await?;
            println!("✓ Connected");
            
            // Step 3: Retention
            let retention_days = prompt_select(
                "How long should Hydra keep your data?",
                &["7 days", "30 days", "90 days", "365 days", "Custom"]
            )?;
            
            let retention = match retention_days {
                0 => 7,
                1 => 30,
                2 => 90,
                3 => 365,
                4 => prompt_number("Enter retention in days")?,
                _ => 30,
            };
            
            HydraConfig {
                storage: StorageConfig::S3 {
                    access_key_id: access_key,
                    secret_access_key: secret_key,
                    bucket,
                    region,
                },
                retention_days: retention,
                admin_key: generate_admin_key(),
            }
        }
        _ => unreachable!(),
    };
    
    // Save config
    save_config(&config)?;
    
    // Display admin key
    display_admin_key(&config.admin_key);
    
    Ok(config)
}
```

### Config File Structure

After setup, config saved to `~/.hydra/config.json`:

```json
{
  "storage": {
    "type": "s3",
    "bucket": "my-company-traces",
    "region": "us-east-1",
    "access_key_id": "AKIAIOSFODNN7EXAMPLE",
    "secret_access_key_encrypted": "encrypted:v1:..."
  },
  "retention_days": 30,
  "admin_key_hash": "argon2:...",
  "created_at": "2026-01-27T10:00:00Z",
  "ingest_keys": []
}
```

### Subsequent Runs

```bash
$ hydra

Loading config from ~/.hydra/config.json...
  → Storage: S3 (my-company-traces)
  → Retention: 30 days

Starting Hydra...
  → OTLP gRPC: 0.0.0.0:4317
  → OTLP HTTP: 0.0.0.0:4318
  → Web UI: http://localhost:8080

Ready to receive telemetry!
```

### Skip Wizard (CI/Docker)

For automated deployments, use environment variables to skip wizard:

```bash
# All required vars present = skip wizard
HYDRA_STORAGE=s3
HYDRA_S3_ACCESS_KEY_ID=xxx
HYDRA_S3_SECRET_ACCESS_KEY=xxx
HYDRA_S3_BUCKET=my-traces
HYDRA_S3_REGION=us-east-1
HYDRA_RETENTION_DAYS=30
HYDRA_ADMIN_KEY=hydra_admin_xxx  # Optional: provide your own

$ hydra
# Starts immediately, no wizard
```

### Re-run Setup

```bash
$ hydra --setup

# Forces setup wizard even if config exists
# Warning: This will generate a new admin key!
```

---

## Configuration Modes

### Mode 1: Interactive Setup (Recommended for first time)

```bash
hydra
# Runs setup wizard on first launch
```

### Mode 2: Environment Variables (Docker/K8s)

```yaml
# docker-compose.yml
services:
  hydra:
    image: hydra
    environment:
      HYDRA_STORAGE: s3
      HYDRA_S3_ACCESS_KEY_ID: ${AWS_ACCESS_KEY_ID}
      HYDRA_S3_SECRET_ACCESS_KEY: ${AWS_SECRET_ACCESS_KEY}
      HYDRA_S3_BUCKET: prod-traces
      HYDRA_S3_REGION: us-east-1
      HYDRA_RETENTION_DAYS: 30
    ports:
      - "8080:8080"
      - "4317:4317"
```

### Mode 3: Config File

```bash
hydra --config /path/to/config.json
```

### Priority Order

```
Environment Variables > CLI flags > Config file > Interactive wizard
```

---

## Rust Crates Needed

```toml
# Cargo.toml additions

# S3
aws-sdk-s3 = "1.0"
aws-config = "1.0"

# Parquet
parquet = "53.0"
arrow = "53.0"

# DuckDB
duckdb = "1.0"

# Hashing for keys
argon2 = "0.5"
rand = "0.8"

# Background tasks
tokio-cron-scheduler = "0.10"

# Interactive CLI prompts
dialoguer = "0.11"       # For interactive prompts
console = "0.15"         # For colored output, spinners
indicatif = "0.17"       # For progress bars
```

---

## API Summary

### OTLP Ingestion (Ingest Key)

| Endpoint | Protocol | Auth | Description |
|----------|----------|------|-------------|
| :4317 | gRPC | Ingest Key | OTLP gRPC (traces, logs, metrics) |
| :4318/v1/traces | HTTP POST | Ingest Key | OTLP HTTP traces (protobuf/json) |
| :4318/v1/logs | HTTP POST | Ingest Key | OTLP HTTP logs (protobuf/json) |
| :4318/v1/metrics | HTTP POST | Ingest Key | OTLP HTTP metrics (protobuf/json) |

**OTLP HTTP Details:**

```bash
# Send traces via HTTP (JSON)
curl -X POST http://localhost:4318/v1/traces \
  -H "Authorization: Bearer hydra_ingest_xxx" \
  -H "Content-Type: application/json" \
  -d '{"resourceSpans": [...]}'

# Send traces via HTTP (Protobuf)
curl -X POST http://localhost:4318/v1/traces \
  -H "Authorization: Bearer hydra_ingest_xxx" \
  -H "Content-Type: application/x-protobuf" \
  --data-binary @traces.pb

# Send logs via HTTP
curl -X POST http://localhost:4318/v1/logs \
  -H "Authorization: Bearer hydra_ingest_xxx" \
  -H "Content-Type: application/json" \
  -d '{"resourceLogs": [...]}'
```

**SDK Configuration:**

```bash
# gRPC (default)
OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317
OTEL_EXPORTER_OTLP_PROTOCOL=grpc

# HTTP/protobuf
OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318
OTEL_EXPORTER_OTLP_PROTOCOL=http/protobuf

# HTTP/json
OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318
OTEL_EXPORTER_OTLP_PROTOCOL=http/json

# Auth header for both
OTEL_EXPORTER_OTLP_HEADERS=Authorization=Bearer hydra_ingest_xxx
```

### Admin API (Admin Key)

| Endpoint | Method | Auth | Description |
|----------|--------|------|-------------|
| /api/keys | POST | Admin | Create ingest key |
| /api/keys | GET | Admin | List ingest keys |
| /api/keys/:id | DELETE | Admin | Revoke ingest key |
| /api/traces | GET | Admin | Query traces |
| /api/traces/:id | GET | Admin | Get single trace |
| /api/logs | GET | Admin | Query logs |
| /api/services | GET | Admin | List services |
| /api/health | GET | None | Health check |

---

## Success Criteria

### Phase 1 Complete When:
- [ ] Traces persist to S3 as Parquet
- [ ] Can query 30-day-old traces via DuckDB
- [ ] Admin key generated on first run
- [ ] Ingest keys can be created/revoked
- [ ] OTLP ingestion validates ingest key

### Production Ready When:
- [ ] Handles 10k spans/sec ingestion
- [ ] Query latency <2s for 30-day range
- [ ] Zero data loss (WAL working)
- [ ] Retention cleanup working
- [ ] Health checks passing

---

## What's NOT in Hydra

These belong in Dashboard (separate service):
- User accounts
- Teams/organizations  
- OAuth/SSO
- RBAC (role-based access)
- Saved dashboards
- Alert notifications
- Email/Slack integrations

Hydra stays simple: **ingest, store, query, keys**.

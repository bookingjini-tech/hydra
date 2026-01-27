# Node.js Express Example

An Express app instrumented with OpenTelemetry, sending traces and logs to Hydra.

Auto-generates traffic on startup so you can see data immediately.

## Setup

```bash
# Install dependencies
npm install
# or
bun install

# Start Hydra (from project root)
cargo run --release

# Create an ingestion key (use your admin key from ~/.hydra/config.json)
curl -X POST http://localhost:8080/api/keys \
  -H "Authorization: Bearer YOUR_ADMIN_KEY" \
  -H "Content-Type: application/json" \
  -d '{"name": "node-example"}'

# Set the ingestion key (or edit tracing.js directly)
export HYDRA_INGEST_KEY=hydra_ingest_xxx

# Run the example app (auto-generates traffic)
npm start
# or
bun run start
```

## What Happens

On startup, the app:
1. Starts an Express server on port 3000
2. Automatically calls random endpoints every 3 seconds
3. Sends traces and logs to Hydra at localhost:4317 with auth

Open http://localhost:8080 to see the data flowing in.

## Manual Testing

```bash
curl http://localhost:3000/
curl http://localhost:3000/users/123
curl http://localhost:3000/slow
curl http://localhost:3000/error
curl http://localhost:3000/chain
curl http://localhost:3000/users/0  # 404
```

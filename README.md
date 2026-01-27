```
    ██╗  ██╗██╗   ██╗██████╗ ██████╗  █████╗ 
    ██║  ██║╚██╗ ██╔╝██╔══██╗██╔══██╗██╔══██╗
    ███████║ ╚████╔╝ ██║  ██║██████╔╝███████║
    ██╔══██║  ╚██╔╝  ██║  ██║██╔══██╗██╔══██║
    ██║  ██║   ██║   ██████╔╝██║  ██║██║  ██║
    ╚═╝  ╚═╝   ╚═╝   ╚═════╝ ╚═╝  ╚═╝╚═╝  ╚═╝
                                              
    Local-first dev observability.
    Zero config. Just works.
```

---

## What is this?

You're running microservices locally. Something's slow. Something's broken. You add `console.log`. You restart. You squint at terminal output. You cry.

**Hydra fixes this.**

One command. Full observability. Traces, logs, the works.

```bash
# No Rust? No problem.
npx @hotelkite/hydra

# Or install globally
npm install -g @hotelkite/hydra
hydra

# Or with Docker
docker run -p 8080:8080 -p 4317:4317 ghcr.io/user/hydra

# Or build from source
cargo run --release
```

Open http://localhost:8080. Done.

---

## Quick Start

**1. Point your app at it**
```bash
export OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317
```

**2. See everything**

Open http://localhost:8080

```
┌─────────────────────────────────────────────────────────────┐
│  HYDRA                              12 traces · 47 logs     │
├─────────────────────────────────────────────────────────────┤
│  [Traces]  [Logs]  [Services]              [All Services ▼] │
├─────────────────────────────────────────────────────────────┤
│  14:32:01  api-gateway   POST /checkout         142ms       │
│  14:32:00  payment-svc   ProcessPayment          89ms       │
│  14:31:58  api-gateway   GET /users/123          12ms       │
│  14:31:55  inventory     CheckStock               8ms       │
└─────────────────────────────────────────────────────────────┘
```

Click any trace → see the full waterfall with correlated logs.

---

## Features

- **Zero config** — just run it
- **Single binary** — no Kafka, no Kubernetes, no YAML files
- **Auto-correlation** — logs linked to traces automatically
- **Ephemeral** — data lives in memory, restart clears it (feature, not bug)
- **Fast** — sub-second startup, minimal resource usage

---

## Endpoints

| Port | Protocol | Purpose |
|------|----------|---------|
| `8080` | HTTP | Web UI + REST API |
| `4317` | gRPC | OTLP receiver |

---

## API

```bash
GET /api/traces/:id   # Get trace with spans + logs
GET /api/spans        # Recent spans
GET /api/logs         # Recent logs  
GET /api/services     # Discovered services
GET /health           # Health check
```

---

## Examples

```bash
# Python FastAPI
cd examples/python-fastapi
pip install -r requirements.txt
python app.py

# Node.js Express (auto-generates traffic)
cd examples/node-express
npm install && npm start
```

---

## Philosophy

```
Production has Datadog.
Local dev has println.

This is the missing middle.
```

Hydra is **not** for production. It's for your laptop. It's for `docker-compose up`. It's for "why is this endpoint slow?" without deploying to staging.

---

## Tech

- Rust + Tokio
- OTLP over gRPC
- In-memory ring buffers
- Embedded web UI

---

## License

MIT

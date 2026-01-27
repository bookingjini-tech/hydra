# Python FastAPI Example

A simple FastAPI app instrumented with OpenTelemetry, sending traces and logs to Hydra.

## Setup

```bash
# Install dependencies
pip install -r requirements.txt

# Start Hydra (from project root)
cargo run --release

# Run the example app
python app.py
```

## Test Endpoints

```bash
# Basic request
curl http://localhost:8000/

# Get user (generates DB span)
curl http://localhost:8000/users/123

# Slow endpoint
curl http://localhost:8000/slow

# Error endpoint
curl http://localhost:8000/error

# Chain of operations
curl http://localhost:8000/chain

# 404 error
curl http://localhost:8000/users/0
```

## View in Hydra

Open http://localhost:8080 to see traces and logs.

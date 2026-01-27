# @hotelkite/hydra

Local-first dev observability. Zero config. Just works.

## Install

```bash
npm install -g @hotelkite/hydra
```

## Usage

```bash
# Start Hydra
hydra

# Or use npx (no install needed)
npx @hotelkite/hydra
```

Then open http://localhost:8080

## What it does

- Receives OpenTelemetry traces and logs on port 4317
- Shows them in a web UI on port 8080
- Auto-correlates logs with traces
- Zero configuration required

## Point your app at it

```bash
export OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317
```

That's it. Your traces and logs will appear in the UI.

## More info

https://github.com/user/hydra

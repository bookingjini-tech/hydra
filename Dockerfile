FROM rust:1.83-slim as builder

WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/hydra /usr/local/bin/hydra
EXPOSE 8080 4317
CMD ["hydra"]

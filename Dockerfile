# ── Build stage ────────────────────────────────────────────────────────────
FROM rust:1.88-slim-bookworm AS builder

WORKDIR /app

RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Download dependencies (cached as long as Cargo.toml / Cargo.lock don't change)
COPY Cargo.toml Cargo.lock* ./
RUN cargo fetch

# Full build
COPY . .
RUN cargo build --release

# ── Runtime stage ───────────────────────────────────────────────────────────
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/indexer .
COPY --from=builder /app/migrations ./migrations

EXPOSE 3000

CMD ["./indexer"]

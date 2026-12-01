# ==========================================
# Stage 1: Compile the Rust matching engine
# ==========================================
FROM rust:1-slim-bookworm AS builder

WORKDIR /app

# 1. Install native build dependencies required by OpenSSL / Solana crates
RUN apt-get update && \
  apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates && \
  rm -rf /var/lib/apt/lists/*

# 2. Copy dependency manifests first to cache crate compilation
COPY Cargo.toml Cargo.lock ./

# 3. Build a dummy binary so Docker caches all third-party dependencies
RUN mkdir src && \
  echo "fn main() {}" > src/main.rs && \
  cargo build --release && \
  rm -rf src

# 4. Copy real source code and refresh timestamp so Cargo recompiles src/
COPY src ./src
RUN touch src/main.rs && cargo build --release

# ==========================================
# Stage 2: Minimal Debian runtime image
# ==========================================
FROM debian:bookworm-slim

WORKDIR /app

# 5. Install runtime TLS certificates (required for HTTPS calls to Helius RPC)
RUN apt-get update && \
  apt-get install -y --no-install-recommends ca-certificates libssl3 && \
  rm -rf /var/lib/apt/lists/*

# 6. Copy only the compiled release binary from Stage 1
COPY --from=builder /app/target/release/orderbook-engine /usr/local/bin/orderbook-engine

# 7. Document the Axum HTTP/WebSocket port
EXPOSE 8080

# 8. Start the matching engine in the foreground
CMD ["orderbook-engine"]

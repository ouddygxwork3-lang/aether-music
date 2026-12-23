# ==============================================================================
# Aether Music Player — Multi-Stage Production Container
# Stage 1: Rust + wasm-pack (builds aether-wasm & aether-server)
# Stage 2: Node 22 (builds React + TypeScript + Tailwind + WebGL2 SPA)
# Stage 3: Minimal Debian Bookworm Slim runtime on 0.0.0.0:8765
# ==============================================================================

# --- Stage 1: Rust Backend + WASM DSP Builder ---------------------------------
FROM rust:1.86-bookworm AS rust-builder

WORKDIR /src

RUN apt-get update && apt-get install -y --no-install-recommends \
        pkg-config build-essential curl ca-certificates binaryen \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add wasm32-unknown-unknown \
    && cargo install wasm-pack --locked

COPY Cargo.toml Cargo.lock* ./
COPY crates ./crates

# Build Rust -> WebAssembly DSP & OKLCH palette package
RUN mkdir -p web/src/wasm \
    && wasm-pack build crates/aether-wasm --target web --release --out-dir ../../web/src/wasm \
    && rm -f web/src/wasm/.gitignore

# Build native Linux release server binary (rustls + bundled SQLite, zero OpenSSL)
RUN cargo build --release -p aether-server

# --- Stage 2: Web UI Builder --------------------------------------------------
FROM node:22-bookworm-slim AS web-builder

WORKDIR /src/web

COPY web/package.json web/package-lock.json* ./
RUN npm ci

COPY web ./
# vite.config.ts reads the app version from ../Cargo.toml
COPY Cargo.toml /src/Cargo.toml
COPY --from=rust-builder /src/web/src/wasm ./src/wasm

RUN npm run build

# --- Stage 3: Minimal Runtime Image -------------------------------------------
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home aether \
    && mkdir -p /app /data /app/dist/apk \
    && chown -R aether:aether /app /data

WORKDIR /app

COPY --from=rust-builder /src/target/release/aether-server /app/aether-server
COPY --from=web-builder /src/web/dist /app/web/dist

RUN chown -R aether:aether /app

ENV AETHER_HOST=0.0.0.0 \
    AETHER_PORT=8765 \
    AETHER_DATA_DIR=/data \
    AETHER_WEB_DIR=/app/web/dist \
    AETHER_APK_DIR=/app/dist/apk \
    RUST_LOG=aether_server=info,aether_core=info

VOLUME ["/data"]
EXPOSE 8765

USER aether

ENTRYPOINT ["/app/aether-server"]

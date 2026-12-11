# syntax=docker/dockerfile:1

ARG RUST_VERSION=1.99
ARG NODE_VERSION=24

FROM node:${NODE_VERSION}-bookworm-slim AS frontend-builder
WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

COPY tsconfig.json vite.config.ts ./
COPY public ./public
COPY resources ./resources
RUN npm run build

FROM rust:${RUST_VERSION}-bookworm AS rust-builder
WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock build.rs ./
COPY .cargo ./.cargo
COPY database ./database
COPY src ./src

RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime
WORKDIR /app

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 1000 arthasarva \
    && useradd --system --uid 1000 --gid arthasarva --home /app --shell /usr/sbin/nologin arthasarva

COPY --from=rust-builder /app/target/release/arthasarva /app/arthasarva
COPY --from=frontend-builder /app/public /app/public
COPY resources/views /app/resources/views

RUN mkdir -p /app/storage/logs /app/storage/app/private /app/storage/app/public /app/storage/app/uploads /data/uploads \
    && chown -R arthasarva:arthasarva /app /data/uploads

USER arthasarva

ENV APP_ENV=production \
    APP_DEBUG=false \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000 \
    UPLOAD_STORAGE_PATH=/data/uploads

EXPOSE 8000

HEALTHCHECK --interval=15s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8000/up || exit 1

CMD ["./arthasarva"]

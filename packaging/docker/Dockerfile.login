# syntax=docker/dockerfile:1
# Multi-stage Dockerfile for rAthena Login Server
# Stage 1: Build
# Stage 2: Runtime

# ============================================================================
# Stage 1: Build
# ============================================================================
FROM rust:1.75-bookworm AS builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Copy workspace files for dependency caching
COPY Cargo.toml Cargo.lock ./
COPY crates/rathena-common/Cargo.toml crates/rathena-common/Cargo.toml
COPY crates/rathena-protocol/Cargo.toml crates/rathena-protocol/Cargo.toml
COPY crates/rathena-db/Cargo.toml crates/rathena-db/Cargo.toml
COPY crates/rathena-script/Cargo.toml crates/rathena-script/Cargo.toml
COPY crates/rathena-login/Cargo.toml crates/rathena-login/Cargo.toml
COPY crates/rathena-char/Cargo.toml crates/rathena-char/Cargo.toml
COPY crates/rathena-map/Cargo.toml crates/rathena-map/Cargo.toml
COPY crates/rathena-web/Cargo.toml crates/rathena-web/Cargo.toml
COPY crates/rathena-tools/Cargo.toml crates/rathena-tools/Cargo.toml
COPY crates/rathena-tests/Cargo.toml crates/rathena-tests/Cargo.toml

# Create dummy source files to cache dependencies
RUN mkdir -p crates/rathena-common/src crates/rathena-protocol/src crates/rathena-db/src \
    crates/rathena-script/src crates/rathena-login/src crates/rathena-char/src \
    crates/rathena-map/src crates/rathena-web/src crates/rathena-tools/src crates/rathena-tests/src

# Build dependencies only (faster subsequent builds)
RUN cargo build --release --bin login-server 2>/dev/null || true

# Copy actual source code
COPY crates/rathena-common/src crates/rathena-common/src
COPY crates/rathena-protocol/src crates/rathena-protocol/src
COPY crates/rathena-db/src crates/rathena-db/src
COPY crates/rathena-script/src crates/rathena-script/src
COPY crates/rathena-login/src crates/rathena-login/src

# Build the login server binary
RUN cargo build --release --bin login-server

# ============================================================================
# Stage 2: Runtime
# ============================================================================
FROM debian:bookworm-slim AS runtime

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN groupadd -g 1000 rathena && \
    useradd -u 1000 -g rathena -m -s /bin/bash rathena

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/login-server /app/login-server

# Copy configuration files
COPY packaging/docker/config/login_athena.conf /app/config/login_athena.conf.example

# Create data directory
RUN mkdir -p /app/data /app/logs && \
    chown -R rathena:rathena /app

# Switch to non-root user
USER rathena

# Expose ports
EXPOSE 6900/tcp

# Health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=10s --retries=3 \
    CMD test -f /app/login-server || exit 1

# Entry point
ENTRYPOINT ["/app/login-server"]
CMD ["--config", "/app/config/login_athena.conf"]

# Labels
LABEL org.opencontainers.image.title="rAthena Login Server"
LABEL org.opencontainers.image.description="rAthena login server for Yggdrasil project"
LABEL org.opencontainers.image.vendor="Yggdrasil Project"
LABEL org.opencontainers.image.version="0.1.0"

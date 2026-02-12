# KungFu Runtime Dockerfile
# Multi-stage build for minimal production image
#
# Build: docker build -t kungfu-runtime .
# Run:   docker run -p 8400:8400 -v ./skills:/skills kungfu-runtime

# ============================================================================
# Stage 1: Build the Rust binary
# ============================================================================
FROM rust:1.82-bookworm AS builder

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build

# Copy Cargo files first for dependency caching
COPY Cargo.toml Cargo.lock ./

# Create a dummy main.rs to build dependencies
RUN mkdir -p src && \
    echo 'fn main() { println!("dummy"); }' > src/main.rs && \
    cargo build --release && \
    rm -rf src

# Copy source code
COPY src ./src
COPY tests ./tests

# Build the actual binary (touch main.rs to force rebuild)
RUN touch src/main.rs && \
    cargo build --release --bin kungfu

# Strip the binary for smaller size
RUN strip /build/target/release/kungfu

# ============================================================================
# Stage 2: Create minimal runtime image
# ============================================================================
FROM debian:bookworm-slim AS runtime

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    python3 \
    python3-pip \
    bash \
    curl \
    && rm -rf /var/lib/apt/lists/* \
    && ln -sf /usr/bin/python3 /usr/bin/python

# Create non-root user for security
RUN useradd -m -u 1000 -s /bin/bash kungfu

# Copy the binary from builder
COPY --from=builder /build/target/release/kungfu /usr/local/bin/kungfu

# Create directories
RUN mkdir -p /skills /data /config && \
    chown -R kungfu:kungfu /skills /data /config

# Switch to non-root user
USER kungfu

# Set working directory
WORKDIR /app

# Default environment variables
ENV KUNGFU_HOST=0.0.0.0
ENV KUNGFU_PORT=8400
ENV KUNGFU_SKILLS_DIR=/skills
ENV KUNGFU_DATA_DIR=/data

# Expose port
EXPOSE 8400

# Health check
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8400/health || exit 1

# Default command
ENTRYPOINT ["kungfu"]
CMD ["serve", "--host", "0.0.0.0", "--port", "8400", "--skills-dir", "/skills"]

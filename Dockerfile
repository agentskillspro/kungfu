# kungfu — self-hosted Agent Skills server
#
#   docker build -t kungfu .
#   docker run -p 8400:8400 -e KUNGFU_API_KEY=change-me kungfu
#   open http://localhost:8400/ui
#
# Everything is configured with KUNGFU_* environment variables (see README).
# The container listens on 0.0.0.0, so it refuses to start without
# KUNGFU_API_KEY unless you set KUNGFU_INSECURE_NO_AUTH=1 (only do that if
# something in front of it authenticates requests).

# ---------------------------------------------------------------- web UI
FROM node:22-bookworm-slim AS ui
WORKDIR /web-ui
COPY web-ui/package.json web-ui/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web-ui/ ./
RUN npm run build

# ---------------------------------------------------------------- binary
FROM rust:1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY starter ./starter
COPY --from=ui /web-ui/dist ./web-ui/dist
RUN cargo build --release --locked --bin kungfu

# ---------------------------------------------------------------- runtime
FROM debian:bookworm-slim

# python3 and bash run script skills; ca-certificates for registries over TLS
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates python3 bash \
    && rm -rf /var/lib/apt/lists/*

# Numeric UID so Kubernetes runAsNonRoot can verify it
ARG UID=10001
RUN useradd --uid ${UID} --user-group --home-dir /data --no-create-home --shell /usr/sbin/nologin kungfu \
    && mkdir -p /skills /data \
    && chown kungfu:kungfu /skills /data

COPY --from=builder /build/target/release/kungfu /usr/local/bin/kungfu
# Example skills, so a fresh container has something to run. Mount your own
# directory over /skills to replace them.
COPY --chown=kungfu:kungfu starter/ /skills/

USER ${UID}
WORKDIR /data

ENV KUNGFU_HOST=0.0.0.0 \
    KUNGFU_PORT=8400 \
    KUNGFU_SKILLS_DIR=/skills \
    KUNGFU_DATA_DIR=/data \
    KUNGFU_LOG_FORMAT=json

VOLUME ["/data"]
EXPOSE 8400

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD python3 -c "import urllib.request,sys; sys.exit(0 if urllib.request.urlopen('http://127.0.0.1:8400/health', timeout=4).status == 200 else 1)"

ENTRYPOINT ["kungfu"]
CMD ["serve"]

# syntax=docker/dockerfile:1

# -----------------------------------------------------------------------------
# EpycSolutions Group - EUTERPE backend image.
#
# Multi-stage build of the `euterpe-server` binary only. The desktop
# application (`application/`) and the other workspace packages are parsed by
# Cargo but never built, so the Tauri system dependencies are not required here.
#
# `EUTERPE_BACKEND_URL` (the compile-time backend URL) is read only by the
# desktop core (`euterpe-core`) and is not part of the server build, so it is
# intentionally not set in this image.
# -----------------------------------------------------------------------------

FROM rust:1.96-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p euterpe-server

FROM debian:bookworm-slim AS runtime
# `ca-certificates` is required for outbound TLS (payment provider); `curl` only
# serves the container health check.
RUN set -eux; \
    apt-get update; \
    apt-get install -y --no-install-recommends ca-certificates curl; \
    rm -rf /var/lib/apt/lists/*; \
    useradd --system --uid 10001 --create-home --home-dir /home/euterpe euterpe; \
    mkdir -p /data; \
    chown -R euterpe:euterpe /data
COPY --from=build /src/.build/target/release/euterpe-server /usr/local/bin/euterpe-server
USER euterpe
WORKDIR /home/euterpe
# Container-correct defaults: bind on all interfaces and keep the SQLite database
# on the mounted volume. Override at runtime as needed.
ENV EUTERPE_BIND=0.0.0.0:8787 \
    EUTERPE_DB=/data/euterpe-server.sqlite \
    RUST_LOG=info
EXPOSE 8787
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8787/health || exit 1
ENTRYPOINT ["/usr/local/bin/euterpe-server"]

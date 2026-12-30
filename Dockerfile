# syntax=docker/dockerfile:1
# One image, two entrypoints: static-web-server (the site) and apex-ssh.

# ---------- dynamic, browser frontend: wasm32 + Trunk ----------
FROM --platform=$BUILDPLATFORM rust:1-bookworm AS dynamic

# A bump also needs the two TRUNK_SHA256 values below.
# renovate: datasource=github-releases depName=trunk-rs/trunk extractVersion=^v(?<version>.*)$
ARG TRUNK_VERSION=0.22.3
ARG BUILDARCH
RUN set -eu \
 && case "${BUILDARCH}" in \
      amd64) TRUNK_ARCH=x86_64 TRUNK_SHA256=26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f ;; \
      arm64) TRUNK_ARCH=aarch64 TRUNK_SHA256=be7b50f2d24e9cfbaea5551be2abf3fbabac10412113213a8efe94448e514414 ;; \
      *) echo "no trunk for ${BUILDARCH}" >&2; exit 1 ;; \
    esac \
 && curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-${TRUNK_ARCH}-unknown-linux-gnu.tar.gz" -o /tmp/trunk.tar.gz \
 && echo "${TRUNK_SHA256}  /tmp/trunk.tar.gz" | sha256sum -c - \
 && tar -xzf /tmp/trunk.tar.gz -C /usr/local/bin trunk \
 && rm /tmp/trunk.tar.gz \
 && rustup target add wasm32-unknown-unknown

WORKDIR /work
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY content ./content
COPY assets ./assets
COPY browser ./browser
COPY Trunk.toml ./
RUN trunk build --release --dist /dist --public-url /

# ---------- static: Typst (bundle export, no package) ----------
FROM --platform=$BUILDPLATFORM ghcr.io/typst/typst:0.15.1 AS static

WORKDIR /work
COPY content ./content
COPY static ./static
COPY browser/boot.js ./browser/boot.js

RUN typst compile --features html,bundle --format bundle --root . static/site.typ /public

# ---------- the SSH frontend: static musl binary ----------
# Cross-compile: an emulated build is more than ten times slower.
FROM --platform=$BUILDPLATFORM rust:1-bookworm AS ssh

# clang compiles the C code of `ring` for every target.
RUN apt-get update && apt-get install -y --no-install-recommends clang && rm -rf /var/lib/apt/lists/*

ARG TARGETARCH
ENV TARGET_CC=clang \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld

WORKDIR /work
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY content ./content
RUN set -eu \
 && case "${TARGETARCH}" in \
      amd64) target=x86_64-unknown-linux-musl ;; \
      arm64) target=aarch64-unknown-linux-musl ;; \
      *) echo "no target for ${TARGETARCH}" >&2; exit 1 ;; \
    esac \
 && rustup target add "$target" \
 && cargo build --locked --release --features ssh --bin ssh --target "$target" \
 && cp "target/$target/release/ssh" /apex-ssh

# ---------- runtime ----------
FROM joseluisq/static-web-server:2.44.4-alpine AS runtime

COPY --from=ssh /apex-ssh /usr/local/bin/apex-ssh
# In this order: the static index.html replaces the one from Trunk.
COPY --from=dynamic /dist /public
COPY --from=static /public /public
COPY sws.toml /sws.toml

ENV SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8080 \
    SERVER_ROOT=/public \
    SERVER_ERROR_PAGE_404=./404.html \
    SERVER_CACHE_CONTROL_HEADERS=false \
    SERVER_CONFIG_FILE=/sws.toml \
    SERVER_LOG_LEVEL=info

USER 1000:1000
EXPOSE 8080 2222
ENTRYPOINT ["/usr/local/bin/static-web-server"]

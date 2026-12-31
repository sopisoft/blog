FROM node:24-bookworm-slim AS site-build
WORKDIR /app
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY crates/blog/package.json crates/blog/
RUN --mount=type=cache,id=pnpm-store,target=/root/.local/share/pnpm/store \
    pnpm --filter @blog/site install --frozen-lockfile
COPY crates/blog/package.json crates/blog/vite.config.ts crates/blog/
COPY crates/blog/src/web/ crates/blog/src/web/
RUN pnpm --filter @blog/site build

FROM rust:trixie AS build
ARG TARGETARCH
ARG TINYMIST_VERSION=0.15.14
ARG CARGO_JOBS=2
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates cmake curl \
    && rm -rf /var/lib/apt/lists/*
RUN case "$TARGETARCH" in \
      amd64) tm_arch=x86_64-unknown-linux-gnu ;; \
      arm64) tm_arch=aarch64-unknown-linux-gnu ;; \
      *) exit 1 ;; \
    esac \
    && curl -fsSL "https://github.com/Myriad-Dreamin/tinymist/releases/download/v${TINYMIST_VERSION}/tinymist-${tm_arch}.tar.gz" \
       | tar -xz -C /tmp \
    && cp "/tmp/tinymist-${tm_arch}/tinymist" /tinymist \
    && chmod +x /tinymist
COPY Cargo.toml Cargo.lock ./
COPY crates/blog/ crates/blog/
COPY crates/blog-search/ crates/blog-search/
COPY crates/youtube-oembed/ crates/youtube-oembed/
COPY crates/cms/ crates/cms/
COPY --from=site-build /app/crates/blog/dist ./crates/blog/dist
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=cms-target,target=/app/target,sharing=locked \
    cargo build --locked --profile cms-release -p cms -j "$CARGO_JOBS" \
    && cp target/cms-release/cms /cms
RUN mkdir /content /data /auth && touch /content/.keep /data/.keep /auth/.keep

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates fonts-noto-cjk \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /cms /usr/local/bin/cms
COPY --from=build /tinymist /usr/local/bin/tinymist
COPY --from=build --chown=65532:65532 /content /content
COPY --from=build --chown=65532:65532 /data /data
COPY --from=build --chown=65532:65532 /auth /auth
ENV CMS_AUTH_PATH=/auth/auth.json HOME=/content CMS_IP=0.0.0.0 CMS_BACKEND_PORT=3002 CMS_DATA_DIR=/content DATABASE_PATH=/data/blog.sqlite3
USER 65532:65532
EXPOSE 3002
ENTRYPOINT ["/usr/local/bin/cms"]

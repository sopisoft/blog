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
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates cmake musl-tools \
    && rm -rf /var/lib/apt/lists/*
RUN case "$TARGETARCH" in \
      amd64) rust_target=x86_64-unknown-linux-musl ;; \
      arm64) rust_target=aarch64-unknown-linux-musl ;; \
      *) exit 1 ;; \
    esac \
    && rustup target add "$rust_target" \
    && echo "$rust_target" > /tmp/rust-target
COPY Cargo.toml Cargo.lock ./
COPY crates/blog/ crates/blog/
COPY crates/blog-search/ crates/blog-search/
COPY crates/youtube-oembed/ crates/youtube-oembed/
COPY crates/cms/Cargo.toml crates/cms/Cargo.toml
RUN mkdir -p crates/cms/src && printf 'fn main() {}\n' > crates/cms/src/main.rs
COPY --from=site-build /app/crates/blog/dist ./crates/blog/dist
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=blog-target,target=/app/target,sharing=locked \
    rust_target="$(cat /tmp/rust-target)" \
    && CC=musl-gcc cargo build --release --locked -p blog --target "$rust_target" \
    && cp "target/$rust_target/release/blog" /blog
RUN mkdir /data /content && touch /data/.keep /content/.keep

FROM scratch
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /blog /blog
COPY --from=build --chown=65532:65532 /data /data
COPY --from=build --chown=65532:65532 /content /content
ENV PORT=3000 IP=0.0.0.0 DATABASE_PATH=/data/blog.sqlite3 SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt
USER 65532:65532
EXPOSE 3000
ENTRYPOINT ["/blog"]

# syntax=docker/dockerfile:1
# Builds the web (WebAssembly) version of Key Tester and serves it with nginx.

FROM rust:1.97-slim-bookworm AS build
# Must match the wasm-bindgen version in Cargo.lock.
ARG WASM_BINDGEN_VERSION=0.2.130
RUN rustup target add wasm32-unknown-unknown \
 && cargo install wasm-bindgen-cli --version "${WASM_BINDGEN_VERSION}" --locked
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY scripts ./scripts
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    NO_WASM_OPT=1 scripts/build-web.sh /out \
 && gzip -9 --keep /out/*.wasm /out/*.js /out/*.css /out/*.svg /out/*.html

FROM nginx:1.29-alpine AS serve
COPY packaging/web/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /out /usr/share/nginx/html
EXPOSE 80

FROM node:24-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

FROM rust:1-slim-bookworm AS server
WORKDIR /app
COPY api/Cargo.toml api/Cargo.lock ./
COPY api/src ./src
# Binary statis (musl): tidak butuh glibc, jadi runtime cukup distroless/static.
RUN rustup target add "$(uname -m)-unknown-linux-musl" \
 && cargo build --release --target "$(uname -m)-unknown-linux-musl" \
 && cp "target/$(uname -m)-unknown-linux-musl/release/seashift" /app/seashift

FROM gcr.io/distroless/static-debian12:nonroot
WORKDIR /app
COPY --from=server /app/seashift /usr/local/bin/seashift
COPY --from=web /web/dist ./web/dist
ENV STATIC_DIR=/app/web/dist
EXPOSE 8080
CMD ["/usr/local/bin/seashift"]

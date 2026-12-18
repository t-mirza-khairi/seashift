FROM node:24-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

FROM rust:1-slim-bookworm AS server
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=server /app/target/release/seashift /usr/local/bin/seashift
COPY --from=web /web/dist ./web/dist
ENV STATIC_DIR=/app/web/dist
EXPOSE 8080
CMD ["seashift"]

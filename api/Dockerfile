FROM rust:1-slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
# Binary statis (musl): tidak butuh glibc, jadi runtime cukup distroless/static.
RUN rustup target add "$(uname -m)-unknown-linux-musl" \
 && cargo build --release --target "$(uname -m)-unknown-linux-musl" \
 && cp "target/$(uname -m)-unknown-linux-musl/release/seashift" /app/seashift

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /app/seashift /usr/local/bin/seashift
EXPOSE 8080
CMD ["/usr/local/bin/seashift"]

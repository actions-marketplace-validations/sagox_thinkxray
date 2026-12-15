FROM rust:1-slim AS builder
WORKDIR /src
COPY Cargo.toml ./
COPY crates ./crates
RUN cargo build --release --bin thinkxray

FROM debian:bookworm-slim
COPY --from=builder /src/target/release/thinkxray /usr/local/bin/thinkxray
USER nobody
ENTRYPOINT ["thinkxray", "mcp"]

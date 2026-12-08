FROM rust:1-bookworm

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY core ./core

RUN cargo test --workspace --locked

CMD ["cargo", "test", "--workspace", "--locked"]

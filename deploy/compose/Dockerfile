FROM rust:1.100.1-slim-bookworm@sha256:e7e97f5b70b6b2ddad4aa07a235d2cf56863618ea254483aebf9e93fbac6f3bc AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY apps/server/ apps/server/
COPY crates/identity/ crates/identity/
COPY crates/policy/ crates/policy/
COPY crates/protocol/ crates/protocol/
COPY crates/storage/ crates/storage/
COPY migrations/ migrations/
RUN cargo build --release --locked -p filesync-server

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
COPY --from=build /src/target/release/filesync-server /usr/local/bin/filesync-server
COPY deploy/compose/healthcheck.sh /usr/local/bin/filesync-healthcheck
RUN chmod 0555 /usr/local/bin/filesync-server /usr/local/bin/filesync-healthcheck
USER 10001:10001
EXPOSE 8080
STOPSIGNAL SIGINT
ENTRYPOINT ["/bin/sh", "-ec", "filesync-server migrate; exec filesync-server serve"]

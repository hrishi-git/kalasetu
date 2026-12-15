FROM rust:1-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN mkdir /data && chown 10001:10001 /data
COPY --from=build /build/target/release/kalasetu-studio /usr/local/bin/kalasetu-studio
USER 10001:10001
ENV STUDIO_DB=/data/studio.sqlite STUDIO_BIND=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/kalasetu-studio"]

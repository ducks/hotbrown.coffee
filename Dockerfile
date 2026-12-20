FROM rust:1.94-bookworm AS build
WORKDIR /src
COPY vendor vendor
RUN cd vendor && sha256sum -c SHA256SUMS && tar xzf roest-rs-20261217.0.0.crate
COPY Cargo.* ./
COPY migrations migrations
COPY static static
COPY src src
RUN cargo build --locked --release
FROM debian:bookworm-slim
RUN mkdir /data && chown 10001:10001 /data
COPY --from=build /src/target/release/hotbrown /usr/local/bin/
USER 10001:10001
ENV DB_PATH=/data/hotbrown.sqlite LAB_ADDR=0.0.0.0:8787 PUBLIC_ONLY=1
VOLUME /data
EXPOSE 8787
ENTRYPOINT ["hotbrown"]

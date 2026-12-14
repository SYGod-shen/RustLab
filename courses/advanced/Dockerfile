FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --bin taskflow-12-10

FROM debian:bookworm-slim
RUN mkdir /data && chown 10001:10001 /data
COPY --from=build /src/target/release/taskflow-12-10 /usr/local/bin/taskflow
USER 10001:10001
ENV TASKFLOW_ADDR=0.0.0.0:3030 TASKFLOW_DATA_DIR=/data
EXPOSE 3030
ENTRYPOINT ["/usr/local/bin/taskflow", "--serve"]

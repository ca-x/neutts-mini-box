FROM ubuntu:24.04
LABEL org.opencontainers.image.source="https://github.com/ca-x/neutts-mini-box"
RUN apt-get update && apt-get install -y --no-install-recommends libstdc++6 ca-certificates && rm -rf /var/lib/apt/lists/* && install -d -o 10001 -g 10001 /data
COPY --chmod=755 engine/target/release/neutts-server /usr/local/bin/neutts-server
ENV NEUTTS_BIND=0.0.0.0:8787 NEUTTS_DATA=/data
VOLUME ["/data"]
USER 10001:10001
EXPOSE 8787
ENTRYPOINT ["/usr/local/bin/neutts-server"]

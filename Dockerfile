# Neurogram team server: shared knowledge for several people, reachable over the network.
# Build and start:  docker compose up -d      First access token:  docker compose logs neurogram

FROM rust:1-trixie AS bau
WORKDIR /quelle
COPY . .
# No DirectML here: the server computes on the processor.
RUN cargo build --release --locked -p neurogram-kern --no-default-features --features rechnen

FROM debian:trixie-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates libstdc++6 \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home-dir /daten neurogram \
 && mkdir /daten && chown neurogram /daten
COPY --from=bau /quelle/target/release/ngr /usr/local/bin/ngr
USER neurogram
# Everything the server keeps lives here: knowledge file, access list, search model, log.
ENV NEUROGRAM_DATEN=/daten \
    NEUROGRAM_PORT=47800 \
    NEUROGRAM_NAME=Team
VOLUME /daten
EXPOSE 47800
HEALTHCHECK --interval=30s --timeout=5s --start-period=10m CMD ["ngr", "gesund"]
CMD ["ngr", "server"]

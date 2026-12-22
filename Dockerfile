# One Dockerfile for both binaries:  docker build --build-arg BIN=apimon-api .
FROM rust:1.89-bookworm AS build
WORKDIR /app
COPY . .
ARG BIN
RUN cargo build --release --locked -p ${BIN}

FROM debian:bookworm-slim
ARG BIN
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --no-create-home app
COPY --from=build /app/target/release/${BIN} /usr/local/bin/app
USER app
CMD ["app"]

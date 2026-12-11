# Image Agni (P2) : agnic + llc + gcc + stdlib.
#   docker build -t agni .
#   docker run --rm -v "$PWD:/work" -w /work agni agnic run prog.ag
FROM rust:1-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY runtime ./runtime
COPY std ./std
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc libc6-dev llvm \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/agnic /opt/agni/bin/agnic
COPY std /opt/agni/std
ENV AGNI_STD_DIR=/opt/agni/std
ENV PATH="/opt/agni/bin:${PATH}"
WORKDIR /work
ENTRYPOINT ["agnic"]
CMD ["--help"]

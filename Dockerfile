# Image Agni (P2) : agnic + llc + gcc + stdlib.
#   docker build -t agni .
#   docker run --rm -v "$PWD:/work" -w /work agni run prog.ag
#
# L'étape de build ne reçoit que les sources Rust + runtime (pas std/ :
# le binaire ne l'incorpore pas, seul le runtime final la copie). Le
# conteneur tourne en utilisateur non privilégié `agni` (uid 1000) ;
# /work doit appartenir à cet uid ou être monté en écriture pour lui.
# Images de base épinglées par digest d'index OCI multi-arch (mises à jour
# proposées par Dependabot, écosystème `docker`).
FROM rust:1-slim-bookworm@sha256:e7e97f5b70b6b2ddad4aa07a235d2cf56863618ea254483aebf9e93fbac6f3bc AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY runtime ./runtime
RUN cargo build --release --locked

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc libc6-dev llvm \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 1000 --create-home agni \
 && mkdir -p /work \
 && chown agni:agni /work
COPY --from=build /src/target/release/agnic /opt/agni/bin/agnic
COPY std /opt/agni/std
ENV AGNI_STD_DIR=/opt/agni/std
ENV PATH="/opt/agni/bin:${PATH}"
ENV HOME=/home/agni
WORKDIR /work
USER agni
ENTRYPOINT ["agnic"]
CMD ["--help"]

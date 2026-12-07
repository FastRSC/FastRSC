# Plutonium's container image: the headless bot, playing through a FastRSC launcher (the launcher's image, beside it in
# tools/launcher/docker/compose/compose.yaml), for linux/amd64 and linux/arm64 (docs/launcher.md §6.7). The build context is
# `:clients:plutonium:image`'s build/image: the release's own linux-x64 build of Plutonium (the bytes of
# plutonium-linux-x64.zip's), a linux-arm64 build of the same sources, its files with the launcher's login key as
# data/RSA.json, and the entry point (tools/launcher/docker/plutonium/entrypoint).
#
#   docker build --build-arg VERSION=<v> -f tools/launcher/docker/plutonium/Dockerfile clients/go/plutonium/build/image
#
# Plutonium is installed in /opt/plutonium, and runs in /plutonium, the volume: its account files, the user's own
# scripts and settings.toml, and the logs. The user's uid is the launcher image's, 10001, so Plutonium reads the machine
# token the launcher keeps, owner-only, in its volume (FASTRSC_TOKEN_FILE), as its accounts' password. Started as root
# (the sample compose file, /plutonium a folder of the user's), the entry point runs Plutonium as the folder's owner.

FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
ARG TARGETARCH
ARG VERSION
ARG REVISION=
ARG SOURCE=https://github.com/FastRSC/FastRSC
LABEL org.opencontainers.image.title="FastRSC Plutonium" \
      org.opencontainers.image.description="Plutonium, a headless bot, playing through a FastRSC launcher" \
      org.opencontainers.image.source="$SOURCE" \
      org.opencontainers.image.version="$VERSION" \
      org.opencontainers.image.revision="$REVISION" \
      org.opencontainers.image.licenses="MIT AND AGPL-3.0-only"
RUN useradd --uid 10001 --user-group --home-dir /plutonium --no-create-home --shell /usr/sbin/nologin plutonium \
    && install -d -o plutonium -g plutonium -m 700 /plutonium
COPY plutonium/ /opt/plutonium/
COPY --chmod=755 linux-${TARGETARCH}/plutonium /opt/plutonium/plutonium
COPY --chmod=755 entrypoint /usr/local/bin/plutonium-entrypoint
ENV HOME=/plutonium FASTRSC_HOST=launcher FASTRSC_REALM=radium FASTRSC_TOKEN_FILE=/data/FastRSC/.token
USER plutonium
WORKDIR /plutonium
VOLUME /plutonium
ENTRYPOINT ["plutonium-entrypoint"]

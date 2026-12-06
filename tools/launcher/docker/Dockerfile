# The launcher's container image: fastrsc-cli with no window, for linux/amd64 and linux/arm64 (docs/launcher.md §6.7).
# The build context holds the release's fastrsc-launcher.jar alone; the runtime is jlinked here from the JDK the
# launcher's packages link from (Temurin 27.0.1.1+4, tools/launcher/package), with the packages' modules.
#
#   docker build --build-arg VERSION=<v> --build-arg "MODULES=<tools/launcher/package's MODULES>" \
#       -f tools/launcher/docker/Dockerfile <folder with fastrsc-launcher.jar>
#
# Everything the launcher keeps is under /data, the user's home: ~/.config/fastrsc (the sign-in, the settings),
# ~/.local/share/fastrsc (the release and the logs) and ~/FastRSC (the machine token, the characters' files). The ports
# listen on every interface of the container (FASTRSC_BIND), and the launcher never updates itself in it
# (FASTRSC_NO_UPDATE): a newer launcher is a newer image.

FROM eclipse-temurin:27.0.1.1_4-jdk@sha256:efb718e704212897cae823d91ac5cc9ce4597419c39449299faee2eadbc8294a AS runtime
ARG MODULES
RUN test -n "$MODULES" && jlink --add-modules "$MODULES" --strip-java-debug-attributes --no-header-files \
    --no-man-pages --compress=zip-6 --output /runtime

FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
ARG VERSION
ARG REVISION=
ARG SOURCE=https://github.com/FastRSC/FastRSC
LABEL org.opencontainers.image.title="FastRSC launcher" \
      org.opencontainers.image.description="The FastRSC launcher without a window: fastrsc-cli tunnel" \
      org.opencontainers.image.source="$SOURCE" \
      org.opencontainers.image.version="$VERSION" \
      org.opencontainers.image.revision="$REVISION" \
      org.opencontainers.image.licenses="AGPL-3.0-only"
RUN useradd --uid 10001 --user-group --home-dir /data --no-create-home --shell /usr/sbin/nologin fastrsc \
    && install -d -o fastrsc -g fastrsc -m 700 /data
COPY --from=runtime /runtime /opt/fastrsc-launcher/runtime
COPY --chmod=644 fastrsc-launcher.jar /opt/fastrsc-launcher/fastrsc-launcher.jar
COPY --chmod=755 <<'EOF' /usr/local/bin/fastrsc-cli
#!/bin/sh
exec /opt/fastrsc-launcher/runtime/bin/java -Duser.home="${HOME:-/data}" --enable-native-access=ALL-UNNAMED \
    -jar /opt/fastrsc-launcher/fastrsc-launcher.jar "$@"
EOF
ENV HOME=/data FASTRSC_BIND=0.0.0.0 FASTRSC_NO_UPDATE=1
USER fastrsc
WORKDIR /data
VOLUME /data
EXPOSE 43594 43595
ENTRYPOINT ["fastrsc-cli"]
CMD ["tunnel"]

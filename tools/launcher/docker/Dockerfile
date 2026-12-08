# The launcher's container image: fastrsc-cli with no window, the native build, for linux/amd64 and linux/arm64
# (docs/launcher.md §6.7). The build context holds the release's static Linux builds of fastrsc-cli, their bytes:
# linux-amd64/fastrsc-cli (the program of the asset fastrsc-cli-linux-x64.tar.gz) and linux-arm64/fastrsc-cli
# (fastrsc-cli-linux-arm64.tar.gz's).
#
#   docker build --build-arg VERSION=<v> -f tools/launcher/docker/Dockerfile <folder with linux-<arch>/fastrsc-cli>
#
# Everything the launcher keeps is under /data, the user's home: ~/.config/fastrsc (the sign-in, the settings),
# ~/.local/share/fastrsc (the release) and ~/FastRSC (the machine token, the characters' files). The ports listen on
# every interface of the container (FASTRSC_BIND), and the launcher never updates itself in it (FASTRSC_NO_UPDATE): a
# newer launcher is a newer image. The user is fastrsc, uid 10001, whose owner-only token Plutonium's image reads.

# The user's entries and its home, made on the builder's own platform: the base image has no shell.
FROM --platform=$BUILDPLATFORM busybox:1.37.0-musl@sha256:f6a95d611e0a8780fabdb2aec43e31275b2720dfefa3e41b16835bfc42454478 AS user
RUN mkdir -p /out/etc /out/data \
    && printf '%s\n' 'root:x:0:0:root:/root:/sbin/nologin' 'nobody:x:65534:65534:nobody:/nonexistent:/sbin/nologin' \
        'fastrsc:x:10001:10001::/data:/sbin/nologin' > /out/etc/passwd \
    && printf '%s\n' 'root:x:0:' 'nobody:x:65534:' 'fastrsc:x:10001:' > /out/etc/group

FROM gcr.io/distroless/static-debian13@sha256:4c2cd1dee442c9a99924a378c7c126fac8fef14771579ef567c3f2bdd7a5122a
ARG TARGETARCH
ARG VERSION
ARG REVISION=
ARG SOURCE=https://github.com/FastRSC/FastRSC
LABEL org.opencontainers.image.title="FastRSC launcher" \
      org.opencontainers.image.description="The FastRSC launcher without a window: fastrsc-cli tunnel" \
      org.opencontainers.image.source="$SOURCE" \
      org.opencontainers.image.version="$VERSION" \
      org.opencontainers.image.revision="$REVISION" \
      org.opencontainers.image.licenses="AGPL-3.0-only"
COPY --from=user --chmod=644 /out/etc/passwd /out/etc/group /etc/
COPY --from=user --chown=10001:10001 --chmod=700 /out/data /data
COPY --chmod=755 linux-${TARGETARCH}/fastrsc-cli /usr/local/bin/fastrsc-cli
ENV HOME=/data FASTRSC_BIND=0.0.0.0 FASTRSC_NO_UPDATE=1
USER fastrsc
WORKDIR /data
VOLUME /data
EXPOSE 43594 43595
ENTRYPOINT ["fastrsc-cli"]
CMD ["tunnel"]

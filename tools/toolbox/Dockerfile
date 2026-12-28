# syntax=docker/dockerfile:1@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183
# The toolbox: the toolchains the GitHub Actions jobs use, each a layer of its own under /opt/toolbox/<name>, which a job
# fetches by the layer's digest alone (tools/toolbox/toolbox, tools/toolbox/toolbox.lock). Built, pushed and attested by
# .github/workflows/toolbox.yml (tools/toolbox/build.sh), which passes every version, address and checksum as a build
# argument. The build context is empty: nothing of the repository goes in, only what is downloaded here and checked
# against its checksum (rustup checks its own components against the channel's manifest; cargo checks the crates
# against the index).
#
# Each component's stage writes /out/<name>/: opt/toolbox/<dir>/ and the marker opt/toolbox/.layer-<name>, which tells
# build.sh which layer holds it. The final image copies each /out/<name>/ in one COPY, one layer each.
ARG UBUNTU=ubuntu:24.04

FROM ${UBUNTU} AS fetch
RUN apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends \
      ca-certificates curl unzip xz-utils gcc libc6-dev > /dev/null && rm -rf /var/lib/apt/lists/*
WORKDIR /dl
SHELL ["/bin/bash", "-euo", "pipefail", "-c"]
# get <file> <url> <sha256>
RUN printf '%s\n' '#!/bin/bash' 'set -euo pipefail' \
      'curl -fsSL --retry 5 -o "$1" "$2"' 'echo "$3  $1" | sha256sum -c --quiet' > /usr/local/bin/get && \
    chmod +x /usr/local/bin/get
# mark <name>: the layer's marker.
RUN printf '%s\n' '#!/bin/bash' 'mkdir -p "/out/$1/opt/toolbox"' ': > "/out/$1/opt/toolbox/.layer-$1"' \
      > /usr/local/bin/mark && chmod +x /usr/local/bin/mark

FROM fetch AS age
ARG AGE_URL AGE_SHA256
RUN get age.tgz "$AGE_URL" "$AGE_SHA256" && mark age && mkdir -p /out/age/opt/toolbox/age && \
    tar -xzf age.tgz --strip-components=1 -C /out/age/opt/toolbox/age age/age age/age-keygen

FROM fetch AS jdk
ARG JDK_URL JDK_SHA256
RUN get jdk.tgz "$JDK_URL" "$JDK_SHA256" && mark jdk && mkdir -p /out/jdk/opt/toolbox/jdk && \
    tar -xzf jdk.tgz --strip-components=1 -C /out/jdk/opt/toolbox/jdk

FROM fetch AS jdk21
ARG JDK21_URL JDK21_SHA256
RUN get jdk.tgz "$JDK21_URL" "$JDK21_SHA256" && mark jdk21 && mkdir -p /out/jdk21/opt/toolbox/jdk21 && \
    tar -xzf jdk.tgz --strip-components=1 -C /out/jdk21/opt/toolbox/jdk21

FROM fetch AS jacoco
ARG JACOCO_URL JACOCO_SHA256
RUN mark jacoco && mkdir -p /out/jacoco/opt/toolbox/jacoco && \
    get /out/jacoco/opt/toolbox/jacoco/jacocoagent.jar "$JACOCO_URL" "$JACOCO_SHA256"

# Gradle's wrapper finds a distribution at dists/<zip's name>/<its URL's hash>/<its root>, beside <zip>.ok.
FROM fetch AS gradle
ARG GRADLE_URL GRADLE_SHA256 GRADLE_DIST_HASH
RUN get gradle.zip "$GRADLE_URL" "$GRADLE_SHA256" && mark gradle && \
    name=$(basename "$GRADLE_URL" .zip) && dir=/out/gradle/opt/toolbox/gradle/$name/$GRADLE_DIST_HASH && \
    mkdir -p "$dir" && unzip -q gradle.zip -d "$dir" && : > "$dir/$name.zip.ok"

FROM fetch AS chrome
ARG CHROME_URL CHROME_SHA256
RUN get chrome.zip "$CHROME_URL" "$CHROME_SHA256" && mark chrome && unzip -q chrome.zip && \
    mkdir -p /out/chrome/opt/toolbox && mv chrome-linux64 /out/chrome/opt/toolbox/chrome

FROM fetch AS go
ARG GO_URL GO_SHA256
RUN get go.tgz "$GO_URL" "$GO_SHA256" && mark go && mkdir -p /out/go/opt/toolbox/go && \
    tar -xzf go.tgz --strip-components=1 -C /out/go/opt/toolbox/go

FROM fetch AS cargofuzz
ARG CARGO_FUZZ_URL CARGO_FUZZ_SHA256
RUN get cargo-fuzz.tgz "$CARGO_FUZZ_URL" "$CARGO_FUZZ_SHA256" && mark cargo-fuzz && \
    mkdir -p /out/cargo-fuzz/opt/toolbox/cargo-fuzz && tar -xzf cargo-fuzz.tgz -C /out/cargo-fuzz/opt/toolbox/cargo-fuzz cargo-fuzz

FROM fetch AS rustup
ARG RUSTUP_URL RUSTUP_SHA256
ENV RUSTUP_HOME=/rustup CARGO_HOME=/cargo PATH=/cargo/bin:$PATH
RUN get rustup-init "$RUSTUP_URL" "$RUSTUP_SHA256" && chmod +x rustup-init && \
    ./rustup-init -y -q --no-modify-path --profile minimal --default-toolchain none && rm rustup-init

# The Rust of rust-toolchain.toml (its minimal profile) with the WebAssembly target, as the checks' shards had it; then
# the launcher's static Linux targets, a layer of their own that holds only what they add to the same toolchain.
# rustup installs components concurrently and lists them in lib/rustlib/components in the order they finished: sorted,
# so the same toolchain makes the same layer.
FROM rustup AS rust
ARG RUST
RUN rustup -q toolchain install "$RUST" --profile minimal --target wasm32-unknown-unknown --no-self-update && \
    tc=/rustup/toolchains/$RUST-x86_64-unknown-linux-gnu && sort -o "$tc/lib/rustlib/components" "$tc/lib/rustlib/components" && \
    mark rust && cp -a "$tc" /out/rust/opt/toolbox/rust && \
    rustup -q target add --toolchain "$RUST" x86_64-unknown-linux-musl aarch64-unknown-linux-musl && \
    sort -o "$tc/lib/rustlib/components" "$tc/lib/rustlib/components" && \
    mark rust-musl && mkdir -p /out/rust-musl/opt/toolbox/rust && \
    (cd /out/rust/opt/toolbox/rust && find . -type f | while read -r f; do [ -e "$tc/$f" ] || { echo "gone: $f" >&2; exit 1; }; done) && \
    cd "$tc" && find . -type f -o -type l | while read -r f; do \
      cmp -s "$f" "/out/rust/opt/toolbox/rust/$f" || cp -a --parents "$f" /out/rust-musl/opt/toolbox/rust/; \
    done

FROM rustup AS nightly
ARG NIGHTLY
RUN rustup -q toolchain install "$NIGHTLY" --profile minimal --no-self-update && mark nightly && \
    tc=/rustup/toolchains/$NIGHTLY-x86_64-unknown-linux-gnu && sort -o "$tc/lib/rustlib/components" "$tc/lib/rustlib/components" && \
    cp -a "$tc" /out/nightly/opt/toolbox/nightly

# tools/launcher/cli-build's zig and cargo-zigbuild, at the paths it looks for them under its cache.
FROM rust AS zig
ARG RUST ZIG_URL ZIG_SHA256 ZIGBUILD_VERSION
RUN get zig.txz "$ZIG_URL" "$ZIG_SHA256" && mark zig && mkdir -p /out/zig/opt/toolbox/zig && \
    tar -xJf zig.txz -C /out/zig/opt/toolbox/zig && \
    cargo "+$RUST" install -q --locked --root /out/zig/opt/toolbox/zig/zigbuild cargo-zigbuild --version "$ZIGBUILD_VERSION" && \
    rm -rf /cargo/registry

FROM ${UBUNTU}
COPY --from=age /out/age/ /
COPY --from=jdk /out/jdk/ /
COPY --from=jacoco /out/jacoco/ /
COPY --from=gradle /out/gradle/ /
COPY --from=rust /out/rust/ /
COPY --from=rust /out/rust-musl/ /
COPY --from=nightly /out/nightly/ /
COPY --from=cargofuzz /out/cargo-fuzz/ /
COPY --from=zig /out/zig/ /
COPY --from=go /out/go/ /
COPY --from=chrome /out/chrome/ /
COPY --from=jdk21 /out/jdk21/ /
ENV JAVA_HOME=/opt/toolbox/jdk PATH=/opt/toolbox/jdk/bin:/opt/toolbox/age:/opt/toolbox/go/bin:$PATH
LABEL org.opencontainers.image.source=https://github.com/FastRSC/FastRSC \
      org.opencontainers.image.description="FastRSC's build toolchains for GitHub Actions"

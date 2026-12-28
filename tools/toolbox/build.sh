#!/bin/bash
# build.sh: builds the toolbox image (tools/toolbox/Dockerfile) from the tree's versions and scans it (scan.py). GitHub's
# workflow (.github/workflows/toolbox.yml) then pushes it to ghcr.io/fastrsc/toolbox, attests it and hands back the
# lock, tools/toolbox/toolbox.lock, which the jobs fetch its layers by.
#
#   tools/toolbox/build.sh --local   build and scan here (no push, no lock): a change tried before it lands
#   tools/toolbox/build.sh --tag     print the tag the tree's versions make
#   tools/toolbox/build.sh --ci      the workflow's: build, scan, push <tag> (and latest, unless TOOLBOX_LATEST=0),
#                                    then write the lock and the image's digest into the work directory
#
# The versions, all from the tree: the JDK .tool-versions names (Temurin's, its tarball and checksum as Adoptium's API
# publishes them, the checksum checked against the release's own .sha256.txt); the Rust of rust-toolchain.toml;
# fuzz.yml's nightly; Gradle's wrapper's distribution and checksum; cli-build's zig and cargo-zigbuild; the rest from
# tools/toolbox/pins (Chrome for Testing, BuildKit, Ubuntu, rustup, age, Go, JaCoCo, cargo-fuzz, Temurin 21). The tag is the first
# 12 digits of the SHA-256 of the Dockerfile, those build arguments and BuildKit's image.
#
# The scan's regular expression of the maintainers' names and paths: TOOLBOX_SCAN_NAMES, else the checkout's
# ops/toolbox/scan-names. The work directory (the OCI layout, the unpacked file system the scan reads, the lock):
# TOOLBOX_WORK, else RUNNER_TEMP/toolbox in a workflow, else $FASTRSC_DATA/scratch/toolbox.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)
IMAGE=ghcr.io/fastrsc/toolbox

say() { printf 'toolbox: %s\n' "$*" >&2; }
die() { say "$*"; exit 1; }

mode=${1:-}
case $mode in
  --local | --tag) ;;
  --ci) [ "${GITHUB_ACTIONS:-}" = true ] || die "--ci is the workflow's (.github/workflows/toolbox.yml): --local here" ;;
  *) echo "toolbox: build.sh --local | --tag | --ci" >&2; exit 2 ;;
esac

# shellcheck source=pins
. "$here/pins"

# The JDK: .tool-versions' Temurin, by the semantic version Adoptium's API gives each release.
java=$(awk '$1 == "java" { print $2 }' "$root/.tool-versions")
[[ $java =~ ^temurin-([0-9]+)[0-9.]*\+[0-9]+$ ]] || die ".tool-versions: java is not temurin-<version>: $java"
jdk_major=${BASH_REMATCH[1]}
read -r JDK_URL JDK_SHA256 < <(curl -fsSL --retry 5 --retry-all-errors \
  "https://api.adoptium.net/v3/assets/feature_releases/$jdk_major/ga?architecture=x64&os=linux&image_type=jdk&jvm_impl=hotspot&vendor=eclipse&page_size=50" |
  python3 -I -c '
import json, sys
hits = [r["binaries"][0]["package"] for r in json.load(sys.stdin) if r["version_data"]["semver"] == sys.argv[1]]
if len(hits) == 1:
    print(hits[0]["link"], hits[0]["checksum"])' "${java#temurin-}") || die "Adoptium's API has no $java"
[[ $JDK_URL == https://github.com/adoptium/temurin$jdk_major-binaries/releases/download/* ]] ||
  die "$java: not on Adoptium's GitHub releases: $JDK_URL"
[[ $JDK_SHA256 =~ ^[0-9a-f]{64}$ ]] || die "$java: no checksum"
[ "$(curl -fsSL --retry 5 --retry-all-errors "$JDK_URL.sha256.txt" | awk '{ print $1 }')" = "$JDK_SHA256" ] ||
  die "$java: the API's checksum is not the release's .sha256.txt"

# Temurin 21 (IdleRSC's build): pins' release and checksum, the checksum checked against the release's own .sha256.txt.
JDK21_URL=https://github.com/adoptium/temurin21-binaries/releases/download/jdk-${JDK21_VERSION/+/%2B}/OpenJDK21U-jdk_x64_linux_hotspot_${JDK21_VERSION/+/_}.tar.gz
[ "$(curl -fsSL --retry 5 --retry-all-errors "$JDK21_URL.sha256.txt" | awk '{ print $1 }')" = "$JDK21_SHA256" ] ||
  die "Temurin $JDK21_VERSION: pins' checksum is not the release's .sha256.txt"

rust=$(sed -n 's/^ *channel *= *"\([^"]*\)".*/\1/p' "$root/rust-toolchain.toml")
[[ $rust =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "rust-toolchain.toml: channel $rust is not a version"
nightly=$(sed -n 's/^ *NIGHTLY: *\(nightly-[0-9-]*\) *$/\1/p' "$root/.github/workflows/fuzz.yml")
[ -n "$nightly" ] || die "fuzz.yml names no NIGHTLY"

props=$root/gradle/wrapper/gradle-wrapper.properties
GRADLE_URL=$(sed -n 's/^distributionUrl=//p' "$props" | sed 's/\\:/:/g')
GRADLE_SHA256=$(sed -n 's/^distributionSha256Sum=//p' "$props")
gradle=$(basename "$GRADLE_URL" | sed -n 's/^gradle-\(.*\)-bin\.zip$/\1/p')
[ -n "$gradle" ] && [ -n "$GRADLE_SHA256" ] || die "$props: no -bin distribution with its checksum"
GRADLE_DIST_HASH=$(python3 -I -c '
import hashlib, sys
n = int.from_bytes(hashlib.md5(sys.argv[1].encode()).digest(), "big")
s = ""
while n:
    n, r = divmod(n, 36)
    s = "0123456789abcdefghijklmnopqrstuvwxyz"[r] + s
print(s)' "$GRADLE_URL")

cli=$root/tools/launcher/cli-build
zig=$(sed -n 's/^ZIG_VERSION=//p' "$cli")
ZIG_SHA256=$(sed -n 's/^ZIG_SHA256_X64=//p' "$cli")
ZIGBUILD_VERSION=$(sed -n 's/^ZIGBUILD_VERSION=//p' "$cli")
[ -n "$zig" ] && [ -n "$ZIG_SHA256" ] && [ -n "$ZIGBUILD_VERSION" ] || die "cli-build: no zig pins"

args=(
  "UBUNTU=$UBUNTU"
  "AGE_URL=https://github.com/FiloSottile/age/releases/download/v$AGE_VERSION/age-v$AGE_VERSION-linux-amd64.tar.gz"
  "AGE_SHA256=$AGE_SHA256"
  "JDK_URL=$JDK_URL"
  "JDK_SHA256=$JDK_SHA256"
  "JDK21_URL=$JDK21_URL"
  "JDK21_SHA256=$JDK21_SHA256"
  "JACOCO_URL=https://repo1.maven.org/maven2/org/jacoco/org.jacoco.agent/$JACOCO_VERSION/org.jacoco.agent-$JACOCO_VERSION-runtime.jar"
  "JACOCO_SHA256=$JACOCO_SHA256"
  "GRADLE_URL=$GRADLE_URL"
  "GRADLE_SHA256=$GRADLE_SHA256"
  "GRADLE_DIST_HASH=$GRADLE_DIST_HASH"
  "CHROME_URL=https://storage.googleapis.com/chrome-for-testing-public/$CHROME_VERSION/linux64/chrome-linux64.zip"
  "CHROME_SHA256=$CHROME_SHA256"
  "GO_URL=https://go.dev/dl/go$GO_VERSION.linux-amd64.tar.gz"
  "GO_SHA256=$GO_SHA256"
  "CARGO_FUZZ_URL=https://github.com/rust-fuzz/cargo-fuzz/releases/download/$CARGO_FUZZ_VERSION/cargo-fuzz-$CARGO_FUZZ_VERSION-x86_64-unknown-linux-musl.tar.gz"
  "CARGO_FUZZ_SHA256=$CARGO_FUZZ_SHA256"
  "RUSTUP_URL=https://static.rust-lang.org/rustup/archive/$RUSTUP_VERSION/x86_64-unknown-linux-gnu/rustup-init"
  "RUSTUP_SHA256=$RUSTUP_SHA256"
  "RUST=$rust"
  "NIGHTLY=$nightly"
  "ZIG_URL=https://ziglang.org/download/$zig/zig-x86_64-linux-$zig.tar.xz"
  "ZIG_SHA256=$ZIG_SHA256"
  "ZIGBUILD_VERSION=$ZIGBUILD_VERSION"
)
# Each component's version, as the lock gives it and tools/toolbox/toolbox check compares it with the tree's pins.
declare -A version=(
  [age]=$AGE_VERSION [jdk]=$java [jdk21]=$JDK21_VERSION [jacoco]=$JACOCO_VERSION [gradle]=$gradle [chrome]=$CHROME_VERSION [go]=$GO_VERSION
  [cargo-fuzz]=$CARGO_FUZZ_VERSION [rust]=$rust [rust-musl]=$rust [nightly]=$nightly [zig]=$zig/$ZIGBUILD_VERSION
)

tag=$( { cat "$here/Dockerfile"; printf '%s\n' "${args[@]}" "BUILDKIT=$BUILDKIT"; } | sha256sum | cut -c1-12)
if [ "$mode" = --tag ]; then echo "$tag"; exit 0; fi
say "tag $tag"

if [ -n "${TOOLBOX_WORK:-}" ]; then
  work=$TOOLBOX_WORK
elif [ -n "${RUNNER_TEMP:-}" ]; then
  work=$RUNNER_TEMP/toolbox
else
  # shellcheck source=../lab-env.sh
  . "$root/tools/lab-env.sh"
  need_var FASTRSC_DATA
  work=$FASTRSC_DATA/scratch/toolbox
fi
if [ -z "${TOOLBOX_SCAN_NAMES:-}" ]; then
  [ -f "$root/ops/toolbox/scan-names" ] || die "no TOOLBOX_SCAN_NAMES, nor ops/toolbox/scan-names, for the scan"
  TOOLBOX_SCAN_NAMES=$(cat "$root/ops/toolbox/scan-names")
fi
export TOOLBOX_SCAN_NAMES
if [ "$mode" = --ci ]; then
  : "${GH_TOKEN:?the token of the job, with packages: write}" "${GITHUB_ACTOR:?}"
fi
mkdir -p "$work"

# A builder of its own, on the pinned BuildKit.
builder=toolbox-$(printf '%s' "$BUILDKIT" | sha256sum | cut -c1-8)
docker buildx inspect "$builder" > /dev/null 2>&1 ||
  docker buildx create --name "$builder" --driver docker-container --driver-opt "image=$BUILDKIT" > /dev/null
context=$work/context
rm -rf "${context:?}" "${work:?}/layout"
mkdir -p "$context"
build_args=()
for a in "${args[@]}"; do build_args+=(--build-arg "$a"); done
# One time stamp for every file, so that the same downloads make the same layers.
SOURCE_DATE_EPOCH=0 docker buildx build --builder "$builder" --platform linux/amd64 --progress plain \
  --provenance=false --sbom=false "${build_args[@]}" --build-arg SOURCE_DATE_EPOCH=0 -f "$here/Dockerfile" \
  --output "type=oci,dest=$work/layout,tar=false,compression=zstd,compression-level=19,force-compression=true,rewrite-timestamp=true,name=$IMAGE:$tag" \
  "$context" > "$work/build.log" 2>&1 || { tail -40 "$work/build.log" >&2; die "the build failed ($work/build.log)"; }

# The manifest's layers, each named by the marker it holds; the file system they make, unpacked for the scan.
manifest=$(python3 -I -c '
import json, sys
index = json.load(open(sys.argv[1] + "/index.json"))
print(index["manifests"][0]["digest"])' "$work/layout")
blob() { echo "$work/layout/blobs/${1%%:*}/${1#*:}"; }
rootfs=$work/rootfs
rm -rf "${rootfs:?}"
mkdir -p "$rootfs"
: > "$work/layers.tsv"
python3 -I -c '
import json, sys
m = json.load(open(sys.argv[1]))
for l in m["layers"]:
    print(l["digest"], l["size"], l["mediaType"])' "$(blob "$manifest")" |
while read -r digest size media; do
  name=$(zstd -dc "$(blob "$digest")" 2>/dev/null | tar -t 2>/dev/null | sed -n 's,^opt/toolbox/\.layer-,,p' | head -1 || true)
  [[ $media == *zstd* ]] || [ -z "$name" ] || die "layer $name is $media, not zstd"
  case $media in
    *zstd*) zstd -dc "$(blob "$digest")" | tar -x -C "$rootfs" --exclude='.wh.*' ;;
    *gzip*) tar -xzf "$(blob "$digest")" -C "$rootfs" --exclude='.wh.*' ;;
    *) die "layer $digest: $media" ;;
  esac
  [ -n "$name" ] && printf '%s\t%s\t%s\n' "$name" "$digest" "$size" >> "$work/layers.tsv"
done
for c in "${!version[@]}"; do
  grep -q "^$c	" "$work/layers.tsv" || die "no layer holds $c"
done

# Toolchains only: no keys, tokens or credentials, nothing of the maintainers' (scan.py). Nothing is pushed on a finding.
python3 -I "$here/scan.py" "$rootfs" > "$work/scan.txt" || { cat "$work/scan.txt" >&2; die "the scan failed: nothing pushed"; }
tail -1 "$work/scan.txt" | sed 's/^/toolbox: /' >&2
du -sh "$rootfs/opt/toolbox" | sed 's/^/toolbox: unpacked /' >&2
[ "$mode" = --ci ] || { say "built and scanned: $work/layout (not pushed)"; exit 0; }

tags=("$tag")
[ "${TOOLBOX_LATEST:-1}" = 0 ] || tags+=(latest)
for t in "${tags[@]}"; do
  skopeo copy -q --preserve-digests --dest-creds "$GITHUB_ACTOR:$GH_TOKEN" --digestfile "$work/digest" \
    "oci:$work/layout:$tag" "docker://$IMAGE:$t"
done
digest=$(cat "$work/digest")
[ "$digest" = "$manifest" ] || die "pushed $digest, built $manifest"
{
  echo "# The toolbox image (tools/toolbox/build.sh, built, pushed and attested by .github/workflows/toolbox.yml): each"
  echo "# component's version and layer, which tools/toolbox/toolbox fetches by its digest. Written by the workflow and"
  echo "# brought back by gh-check toolbox: never by hand."
  printf 'image\t%s:%s\t%s\n' "$IMAGE" "$tag" "$digest"
  for c in age jdk jdk21 jacoco gradle rust rust-musl nightly cargo-fuzz zig go chrome; do
    awk -F'\t' -v c="$c" -v v="${version[$c]}" '$1 == c { printf "%s\t%s\t%s\t%s\n", c, v, $2, $3 }' "$work/layers.tsv"
  done
} > "$work/toolbox.lock"
say "pushed $IMAGE:$tag ($digest) as ${tags[*]}; wrote $work/toolbox.lock"

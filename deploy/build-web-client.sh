#!/usr/bin/env bash
# Builds the browser game client (clients/java/browser: OpenRSC's client compiled to JavaScript by TeaVM) from the
# checkout this script is in, baked from a given OpenRSC client cache, and copies what the website's Play page loads
# (teavm/classes.js and its source map, cache/, pack/) into <out-dir>, for the website's map.play_client (docs/deploy.md,
# Play now); its cache/ holds the client cache's whole video/ as well, for map.client_cache.
#
#   deploy/build-web-client.sh [--site <dir>] <cache-dir> <out-dir>
#
# The cache is the one the map bakes from. No source change is needed: the page sets window.OPENRSC itself.
# Gradle runs in the checkout (./gradlew, or $GRADLE), never with clean or --stop. With --site, nothing is built: <dir>
# is the checkout's :clients:browser:site built elsewhere (a check's runner's, docs/checks.md, fetched with
# `gh-check full --fetch clients/java/browser/build/site`), which bakes the client's own cache
# (clients/openrsc/Client_Base/Cache), so <cache-dir> must hold the same files.
# <out-dir>/BUILD records the checkout's commit, its clients/ tree (all the client is built from: the sources and their
# build) and the cache's manifest hash (sha256 of `sha256sum` over its files, sorted by path). A deployment that keys its
# builds on the clients/ tree (git rev-parse HEAD:clients) builds the client again only when it changes.
set -euo pipefail

site=
if [ "${1:-}" = --site ]; then
  [ $# -ge 2 ] || { echo "--site: a built site's directory" >&2; exit 2; }
  site=$(readlink -f "$2")
  shift 2
fi
[ $# -eq 2 ] || { echo "usage: $0 [--site <dir>] <cache-dir> <out-dir>" >&2; exit 2; }
cache=$(readlink -f "$1")
out=$(readlink -m "$2")
repo=$(cd "$(dirname "$0")/.." && pwd)

[ -f "$cache/video/models.orsc" ] || { echo "$cache is not an OpenRSC client cache (no video/models.orsc)" >&2; exit 1; }
[ -z "$(git -C "$repo" status --porcelain -- clients)" ] || { echo "$repo has local changes in clients/" >&2; exit 1; }
commit=$(git -C "$repo" rev-parse HEAD)
clients=$(git -C "$repo" rev-parse HEAD:clients)
manifest() { (cd "$1" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1); }
cache_hash=$(manifest "$cache")

if [ -n "$site" ]; then
  own=$repo/clients/openrsc/Client_Base/Cache
  [ "$(manifest "$own")" = "$cache_hash" ] ||
    { echo "$cache differs from the client's own cache ($own), which a site built elsewhere bakes" >&2; exit 1; }
  echo "staging the browser client built at $commit (clients $clients) with the client's own cache ($cache_hash)" >&2
else
  echo "building the browser client at $commit (clients $clients) with cache $cache ($cache_hash)" >&2
  # shellcheck disable=SC2086
  (cd "$repo" && ${GRADLE:-./gradlew} -q -Pfastrsc.clientCache="$cache" :clients:browser:site)
  site=$repo/clients/java/browser/build/site
fi
[ -f "$site/teavm/classes.js" ] && [ -d "$site/cache" ] && [ -d "$site/pack" ] || { echo "no built client in $site" >&2; exit 1; }

# Staged beside <out-dir> and swapped in, so a reader never sees a half-copied client.
mkdir -p "$(dirname "$out")"
stage=$(mktemp -d "$out.new.XXXXXX")
mkdir -p "$stage/teavm"
cp "$site/teavm/classes.js" "$stage/teavm/"
[ -f "$site/teavm/classes.js.map" ] && cp "$site/teavm/classes.js.map" "$stage/teavm/"
cp -r "$site/cache" "$site/pack" "$stage/"
# The cache's whole video/ beside the page's own files, so that <out-dir>/cache is a client cache the website's 3D cards
# draw with too (map.client_cache, docs/deploy.md).
mkdir -p "$stage/cache/video"
cp -rn "$cache/video/." "$stage/cache/video/"
printf 'client %s\nclients %s\ncache %s\n' "$commit" "$clients" "$cache_hash" > "$stage/BUILD"
chmod -R u=rwX,go=rX "$stage"
if [ -e "$out" ]; then
  old=$(mktemp -d "$out.old.XXXXXX")
  mv "$out" "$old/"
  mv "$stage" "$out"
  rm -rf "$old"
else
  mv "$stage" "$out"
fi
echo "$out: $(du -sh "$out" | cut -f1)" >&2

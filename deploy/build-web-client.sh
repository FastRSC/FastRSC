#!/usr/bin/env bash
# Builds the browser game client (clients/java/browser: OpenRSC's client compiled to JavaScript by TeaVM) from the
# checkout this script is in, baked from a given OpenRSC client cache, and copies what the website's Play page loads
# (teavm/classes.js and its source map, cache/, pack/) into <out-dir>, for the website's map.play_client (docs/deploy.md,
# Play now).
#
#   deploy/build-web-client.sh <cache-dir> <out-dir>
#
# The cache is the one the map bakes from. No source change is needed: the page sets window.OPENRSC itself.
# Env: POOL_GRADLE (default headless-bot-java's tools/pool-gradle). Gradle runs on this machine under the shared build
#      lock (the pool off: its build/ is what is shipped), never with clean or --stop.
# <out-dir>/BUILD records the checkout's commit, its clients/ tree (all the client is built from: the sources and their
# build) and the cache's manifest hash (sha256 of `sha256sum` over its files, sorted by path). A deployment that keys its
# builds on the clients/ tree (git rev-parse HEAD:clients) builds the client again only when it changes.
set -euo pipefail

[ $# -eq 2 ] || { echo "usage: $0 <cache-dir> <out-dir>" >&2; exit 2; }
cache=$(readlink -f "$1")
out=$(readlink -m "$2")
repo=$(cd "$(dirname "$0")/.." && pwd)
pool_gradle=${POOL_GRADLE:-$HOME/projects/openrsc/headless-bot-java/tools/pool-gradle}

[ -f "$cache/video/models.orsc" ] || { echo "$cache is not an OpenRSC client cache (no video/models.orsc)" >&2; exit 1; }
[ -z "$(git -C "$repo" status --porcelain -- clients)" ] || { echo "$repo has local changes in clients/" >&2; exit 1; }
commit=$(git -C "$repo" rev-parse HEAD)
clients=$(git -C "$repo" rev-parse HEAD:clients)
cache_hash=$(cd "$cache" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1)

echo "building the browser client at $commit (clients $clients) with cache $cache ($cache_hash)" >&2
(cd "$repo" && BUILD_POOL=off "$pool_gradle" -q -Pfastrsc.clientCache="$cache" :clients:browser:site)

site=$repo/clients/java/browser/build/site
[ -f "$site/teavm/classes.js" ] && [ -d "$site/cache" ] && [ -d "$site/pack" ] || { echo "the build left no client in $site" >&2; exit 1; }

# Staged beside <out-dir> and swapped in, so a reader never sees a half-copied client.
mkdir -p "$(dirname "$out")"
stage=$(mktemp -d "$out.new.XXXXXX")
mkdir -p "$stage/teavm"
cp "$site/teavm/classes.js" "$stage/teavm/"
[ -f "$site/teavm/classes.js.map" ] && cp "$site/teavm/classes.js.map" "$stage/teavm/"
cp -r "$site/cache" "$site/pack" "$stage/"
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

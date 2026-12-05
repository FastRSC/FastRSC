#!/usr/bin/env bash
# bake-realm.sh MAP_BAKE OUT: a realm's card bake (bake.mjs) for its map bake MAP_BAKE (map-bake's --out: bake.json and
# the files under its hash), made into OUT/<key> unless it is there already, and its key printed last. The key covers
# what the bake is made from: the map bake's hash, this bake's settings below and bake.mjs itself, so a deploy whose map
# data is unchanged makes nothing. A change to the viewer's drawing that the cards should show bumps FORMAT.
#
# Runs here, on a GPU (bake.mjs refuses another renderer): the viewer of this checkout (rsc-map-renderer/viewer, its
# packages installed when its lock file changed) serves the map bake to a headless Chromium (CHROMIUM, CHROMIUM_FLAGS as cdp.mjs takes
# them). Node.js is the checkout's (ASDF_NODEJS_VERSION, default 26.2.0).
set -euo pipefail
FORMAT=1
FLOORS=0,3
# Yaws a quarter turn and an eighth apart, so the three a crowd is shown from (RealmCard3d.ANGLES_PER_CROWD) differ by
# 135 degrees each; the pitches alternate between the map's own 45 and a steeper 55.
ANGLES=0/45,135/55,270/45,45/55,180/45,315/55,90/45,225/55
LEVELS=16,32
TILE=512
QUALITY=0.9
MARGIN=56

map=$1 out=$2
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
export ASDF_NODEJS_VERSION=${ASDF_NODEJS_VERSION:-26.2.0}
hash=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["hash"])' "$map/bake.json")
key=$( { echo "$FORMAT $hash $FLOORS $ANGLES $LEVELS $TILE $QUALITY $MARGIN"; cat "$here/bake.mjs"; } | sha256sum | cut -c1-16)
if [ -f "$out/$key/card3d.json" ]; then
  echo "$key"
  exit 0
fi
viewer=$root/rsc-map-renderer/viewer
lock=$(sha256sum "$viewer/package-lock.json" | cut -c1-16)
if [ "$(cat "$viewer/node_modules/.bake-realm-lock" 2>/dev/null)" != "$lock" ]; then
  (cd "$viewer" && npm ci --no-audit --no-fund >&2)
  echo "$lock" > "$viewer/node_modules/.bake-realm-lock"
fi
port=$(python3 -I -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
(cd "$viewer" && WORLD3D_SITE="$map/$hash" exec npx vite --port "$port" --strictPort --logLevel error) >&2 &
vite=$!
trap 'kill $vite 2>/dev/null || true' EXIT
for _ in $(seq 1 120); do
  curl -sf -o /dev/null "http://127.0.0.1:$port/api/world3d/manifest.json" && break
  sleep 1
done
rm -rf -- "${out:?}/$key.part"
node "$here/bake.mjs" --url "http://127.0.0.1:$port/" --out "$out/$key.part" --floors "$FLOORS" --angles "$ANGLES" \
  --levels "$LEVELS" --tile "$TILE" --quality "$QUALITY" --margin "$MARGIN" --map-hash "$hash" >&2
mv -- "$out/$key.part" "$out/$key"
echo "$key"

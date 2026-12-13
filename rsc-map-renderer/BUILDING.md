# Building

## Bake 2D world map

`map2d` bakes the world to per-floor raster layers — terrain in two treatments (full-saturation
`light` and the washed-out `dim` minimap shading), a walls overlay and an impassable-tile overlay —
plus a GeoJSON feature layer (doors + NPC spawns).

Prereqs: JDK 26 (the Gradle wrapper fetches Gradle itself), plus a checkout of [OpenRSC](https://gitlab.com/openrsc/openrsc) beside this repo (`../openrsc`).

```bash
scripts/render-map.sh map-out        # per-floor layers + previews/thumbnails into ./map-out
scripts/render-map.sh map-out 2      # …at 2× resolution
```

## Build the session proxy

Prereqs: JDK 26 and `zip`, plus a checkout of [OpenRSC](https://gitlab.com/openrsc/openrsc) beside this repo
(`../openrsc`), as for the maps. Clone this repo with `--recursive`, or run `git submodule update --init`, for the
browser game client.

```bash
scripts/release-session-proxy.sh target/session-proxy.zip   # the same zip as the release's
```

Or build the proxy and the client on their own, and run the proxy from this repo:

```bash
./gradlew :session-proxy-core:shadowJar
orsc-teavm-client/gradlew -p orsc-teavm-client assemble -Dopenrsc.cache.dir="$PWD/../openrsc/Client_Base/Cache"
java -jar session-proxy-core/target/session-proxy.jar --client orsc-teavm-client/target/client-base-teavm-1.0-SNAPSHOT
```

The proxy looks for the OpenRSC data in an `openrsc` folder in the folder it runs from, or in any folder above that:
run from this repo, it finds the checkout beside it. `-Dopenrsc.serverConfDir=<openrsc>/server/conf/server` names one.

## Bake a fastrsc realm's world map

```bash
./gradlew :map-bake:shadowJar
java -jar map-bake/target/map-bake.jar --out bake-authentic \
    --data-root <the realm's data root> --conf authentic.conf --client-cache ../openrsc/Client_Base/Cache
```

fastrsc's website serves each realm's world map from a bake made ahead of time by `map-bake` into the realm's bake
folder. A bake holds every file the map's pages read of the realm, both 2D audiences (the public's with the wilderness
blanked in) and the 3D world, in a folder named by their hash beside the `bake.json` naming it; served under that hash,
a new bake is a new URL. Run the bake again after a change to the realm's data, the client cache or this code: it does nothing
when the bake folder holds a bake of the same inputs, so a deploy can run it every time. A new bake is a new folder
beside the old one, which a service still running on it keeps serving until it restarts.

| Option | Default | |
|---|---|---|
| `--out <dir>` | required, or `--site` | the realm's bake folder |
| `--data-root <dir>` | the OpenRSC checkout's `server/` | the realm's data root, whose `conf/server` is read |
| `--conf <file>` | `-Dopenrsc.world`'s conf, else the authentic world | the realm's conf, absolute or relative to the data root |
| `--client-cache <dir>` | the checkout's `Client_Base/Cache` | the client's cache; `none` bakes the 2D map alone |
| `--key <key>` | the conf's name | the realm's name in the bake |
| `--force` | | bake even when the inputs are the same |
| `--site <dir>` | | a static site's `api/` tree instead (below) |

The bot's own live map (the runner and the session proxy) runs the same tool at its start, in a JVM of its own, into
`map-bake/` beside its data, and serves the bake the same way; a bake of the same inputs already there is used as it
is.

## Write a world's walker file

```bash
java -cp map-bake/target/map-bake.jar openrsc.mapbake.WalkFileMain --out radium.walk \
    --data-root <the realm's data root> --conf authentic.conf [--npc-spawns <file.json>]
```

The walker file (`nav`'s `WalkFile`) is what a walker outside the JVM plans over: the static map's legal steps, the
transports and their gates, the teleport regions and the banks. Only the tiles a character can be on keep their steps:
those the planner reaches from where a character starts or respawns, or from a tile a plugin puts one down on. It takes
the bake's world options above, less the client cache.

## Build the 3D viewer demo

Prereqs: JDK 26, Node, and a checkout of [OpenRSC](https://gitlab.com/openrsc/openrsc) beside this repo (`../openrsc`).

```bash
scripts/build-site.sh site      # server tree + client cache auto-resolve from the ../openrsc checkout
# serve it with anything:
(cd site && python3 -m http.server 8080)   # → http://localhost:8080
```

### Choosing the world

One OpenRSC checkout ships the data for several *worlds*, selected by the server's own `.conf`
files. `-Dopenrsc.world=<conf name>` (default: the authentic Uranium world) picks one, and it
carries everything that world changes — landscape, scenery/NPC placements, collision:

| | Uranium (`uranium.conf`) | Cabbage / Coleslaw (`rsccabbage.conf`) |
| --- | --- | --- |
| landscape | JAG `maps64` | `Custom_Landscape.orsc` |
| locs | base + Discontinued | + Runecraft, Harvesting, CustomQuest, Expansion, ModRoom, Auction, Ironman, … |

```bash
scripts/build-site.sh site                                      # Uranium
VITE_BASE=/cabbage/ scripts/build-site.sh site/cabbage rsccabbage   # Cabbage, served at /cabbage/
JAVA_OPTS=-Dopenrsc.world=rsccabbage scripts/render-map.sh map-out  # 2D layers only
```

`scripts/deploy.sh` bakes every published world and pushes them together — Uranium at the Pages
root, each extra world in its own subdirectory. Add one by appending to `EXTRA_WORLDS` there.

From Java the same thing is a `WorldProfile`, read from the server's file or built by hand:

```java
ServerConf conf = ServerConf.resolve();
WorldProfile cabbage = WorldProfile.fromConf(conf, "rsccabbage");
try (LandscapeSource landscape = cabbage.openLandscape(conf)) {
  ServerData data = ServerData.load(conf, cabbage, landscape);
}

WorldProfile mine = WorldProfile.builder("my-world")
    .locationData(2)
    .enable(Feature.CUSTOM_LANDSCAPE, Feature.RUNECRAFT)
    .build();
```

### Choosing the landscape directly

A world picks its own landscape, but `-Dopenrsc.landscape` overrides that — for baking an arbitrary
landscape file without a world behind it. The container is inferred from the path:

| Value | Landscape |
| --- | --- |
| *(unset)* | whatever the selected world uses |
| `/path/Custom_Landscape.orsc` | that `.orsc` ZIP |
| `/path/data/maps/maps63.jag` | JAG revision 63 (sibling `.mem` / `land63.*` picked up automatically) |
| `/path/data/maps` | JAG archives in that directory, revision 64 unless `-Dopenrsc.mapRev` says otherwise |

```bash
JAVA_OPTS=-Dopenrsc.landscape=/path/Custom_Landscape.orsc scripts/build-site.sh site
JAVA_OPTS=-Dopenrsc.landscape=/path/data/maps/maps63.jag  scripts/render-map.sh map-out
```

The `.orsc` repack is a genuinely different dataset from the JAG archives (it carries sectors
`maps64` does not, notably filled-in upper floors), so there is no fallback between the two: a
landscape that cannot be opened is a hard error rather than a silent switch to the other one.

## Dev

```bash
# viewer with hot reload, served against a baked asset dir:
cd viewer && WORLD3D_SITE=/path/to/site npm run dev

# 2D map renderer:
scripts/render-map.sh map-out
```

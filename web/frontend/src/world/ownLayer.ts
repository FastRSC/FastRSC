import type {
    LiveFeed,
    LiveFeedHandler,
    LiveTransport,
    MapEntity,
    PoolKey,
    WireBubble,
    WireChat,
    WireProjectile,
    WireTick,
    WorldPoolMaps,
    WorldPools,
} from "@livemap";

/**
 * The byte before each frame of a login's own layer (the service's `WorldHub.OWN`): what its characters' game clients
 * hold, sent over the public frames, which a page applies to pools of its own.
 */
export const OWN = 64;

/** The kind of a socket's hello (the renderer's `HELLO`), before each world's seed. */
const HELLO = 1;

const POOLS: readonly PoolKey[] = ["npcs", "players", "objects", "wallObjects", "groundItems"];

export const NO_LAYER: WorldPools = {npcs: [], players: [], objects: [], wallObjects: [], groundItems: []};

/** How a layer's frames read: the renderer's `emptyPoolMaps`, `inflateFrame` and `applyWorldFrame`. */
export interface LayerCodec {
    empty(): WorldPoolMaps;
    inflate(frame: Uint8Array): Promise<Uint8Array>;
    apply(maps: WorldPoolMaps, frame: Uint8Array): WireTick;
}

/** Where a login's own layer goes as its frames land. */
export interface OwnLayerSink {
    /** The layer's pools, after a frame changed them or the layer was cleared. */
    world(pools: WorldPools): void;
    chat(tick: number, lines: WireChat[]): void;
    bubbles(tick: number, bubbles: WireBubble[]): void;
    projectiles(tick: number, shots: WireProjectile[]): void;
}

/**
 * `inner`, its own layer's frames taken out of the binary frames it hands the map and applied to pools of the layer's,
 * which go to `sink()`: cleared as a feed opens or closes and at each hello, whose world's seed the layer's follows. A
 * frame that does not read restarts the feed, as the map does for its own.
 */
export function ownLayerTransport(inner: LiveTransport, codec: LayerCodec, sink: () => OwnLayerSink): LiveTransport {
    return (args, handler) => {
        let maps = codec.empty();
        let pools = NO_LAYER;
        let gen = 0;
        let frames: Promise<void> = Promise.resolve();
        let failed = false;
        let feed: LiveFeed | null = null;
        const clear = () => {
            gen++;
            maps = codec.empty();
            failed = false;
            frames = Promise.resolve();
            if (pools !== NO_LAYER) {
                pools = NO_LAYER;
                sink().world(pools);
            }
        };
        const own = (data: Uint8Array) => {
            if (failed) return;
            const of = gen;
            const into = maps;
            frames = frames
                .then(() => codec.inflate(data))
                .then((frame) => {
                    if (of !== gen || failed) return;
                    const t = codec.apply(into, frame);
                    if (t.changed.length > 0) {
                        const next: WorldPools = {...pools, tick: t.tick};
                        for (const k of t.changed) next[k] = [...into[k].entities.values()];
                        pools = next;
                        sink().world(pools);
                    }
                    if (t.chat.length > 0) sink().chat(t.tick, t.chat);
                    if (t.bubbles.length > 0) sink().bubbles(t.tick, t.bubbles);
                    if (t.projectiles.length > 0) sink().projectiles(t.tick, t.projectiles);
                })
                .catch(() => {
                    if (of !== gen || failed) return;
                    failed = true;
                    feed?.restart();
                });
        };
        const wrapped: LiveFeedHandler = {
            opened() {
                clear();
                handler.opened();
            },
            event(e, d, frame) {
                handler.event(e, d, frame);
            },
            binary(data) {
                const b = new Uint8Array(data);
                if (b[0] === OWN) {
                    own(b.subarray(1));
                    return;
                }
                if (b[0] === HELLO) clear();
                handler.binary(data);
            },
            closed(why) {
                clear();
                handler.closed(why);
            },
        };
        feed = inner(args, wrapped);
        return feed;
    };
}

/** `shown`'s rows with `own`'s over them by key, in `shown`'s order, those only `own` holds after. */
function overlaid(shown: MapEntity[], own: MapEntity[]): MapEntity[] {
    if (own.length === 0) return shown;
    const mine = new Map(own.map((e) => [e.serverIndex, e]));
    const out = shown.map((e) => mine.get(e.serverIndex) ?? e);
    const held = new Set(shown.map((e) => e.serverIndex));
    for (const e of own) if (!held.has(e.serverIndex)) out.push(e);
    return out;
}

/** The world a login's page shows: the public map's, its own layer's rows over it by key. */
export function withOwnLayer(world: WorldPools, own: WorldPools): WorldPools {
    if (POOLS.every((k) => own[k].length === 0)) return world;
    const out: WorldPools = {...world};
    for (const k of POOLS) out[k] = overlaid(world[k], own[k]);
    return out;
}

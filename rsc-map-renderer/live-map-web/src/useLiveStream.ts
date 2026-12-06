import {type SetStateAction, useCallback, useEffect, useLayoutEffect, useRef, useState} from "react";
import type {LiveFeed, LiveFeedHandler, LiveTransport} from "./liveTransport";
import {reloadForBuild} from "./pageReload";
import type {BotLive} from "./api";
import type {BotInterest} from "./botInterest";
import {setServerSkew} from "./clock";
import {entry} from "./lookup";
import {topics} from "./topics";
import {
    applyWorldDelta,
    EMPTY_WORLD,
    emptyPoolMaps,
    type PoolKey,
    type WorldDeltaWire,
    type WorldPools,
} from "./worldPools";
import {
    applyWorldFrame,
    UnknownFormat,
    type WireBubble,
    type WireProjectile,
    type WireChat,
    type WireMemory,
    type WireTickTime,
    WorldSocket,
} from "./worldWire";

/** `outdated`: the service sends frames of a format this page does not read; the page must be reloaded. */
export type Connection = "idle" | "connecting" | "live" | "error" | "outdated";

export type BotMap = Record<string, BotLive>;

export interface LiveStreamOptions {
    /** Every event the socket carries, before the stream applies the ones it knows. */
    onEvent?: (event: string, data: unknown) => void;
    /** The feed closed or was parked: whatever the page holds of the stream's moment is over. */
    onDisconnect?: () => void;
    /** A binary world frame's chat lines: world `world`'s, of tick `tick`. */
    onWorldChat?: (world: number, tick: number, lines: WireChat[]) => void;
    /** A binary world frame's teleport bubbles: world `world`'s, shown on tick `tick`, as the frame lands. */
    onWorldBubbles?: (world: number, tick: number, bubbles: WireBubble[]) => void;
    /** A binary world frame's projectiles: world `world`'s, fired on tick `tick`, as the frame lands. */
    onWorldProjectiles?: (world: number, tick: number, projectiles: WireProjectile[]) => void;
    /**
     * A binary world frame's live ticks timed and memory read, world `world`'s, whose tick the socket's hello named as
     * `tickMs` (null when it did not say); `full` for a seed or full snapshot, whose records are the world's recent
     * history and replace what the page held.
     */
    onWorldTimes?: (
        world: number,
        tickMs: number | null,
        full: boolean,
        ticks: WireTickTime[],
        memory: WireMemory[],
    ) => void;
    /**
     * A binary world frame that replaces the whole world landed: another world's seed, or a full snapshot of this one.
     * Called before the pools it fills are handed out, so nothing the page keeps of the world before carries over.
     * `world` is the world the socket's last hello named, null before one.
     */
    onFullWorld?: (world: number | null) => void;
    /** The args of each feed the stream opens, asked as it opens (the transport's `args`). */
    feedArgs?: () => Record<string, string>;
}

export interface LiveStream {
    bots: BotMap;
    /** Changes the bots as the stream's own frames do, for a page's own events that carry bots. */
    landBots: (update: SetStateAction<BotMap>) => void;
    connection: Connection;
    world: WorldPools;
    /** When the bots last changed, in this browser's epoch ms. */
    batchAtMs: number;
    /** How far the server's clock is ahead of this browser's, in ms. */
    clockSkewMs: number;
    /** Asks for `bot`'s and the watched bots' detail fields, and the listed bots' first line. */
    watch: (bot: string | null, interest: BotInterest) => void;
    /** Sends an op to the feed ({@link LiveFeed.send}). */
    send: (op: object) => void;
}

interface BotDeltaWire {
    f?: BotLive[];
    d?: (Partial<Record<keyof BotLive, unknown>> & {username: string})[];
}

const DETAIL_FIELDS = ["description", "dialog", "fatiguePercent", "windows"] as const;
const LISTED_FIELDS = ["doing"] as const;
const DETAIL_ENTRY: readonly string[] = [...DETAIL_FIELDS, "serverTick"];
const LISTED_ENTRY: readonly string[] = LISTED_FIELDS;

/** {@code b} as the shared stream sends it, keeping the detail fields only bx frames carry. */
function withDetailOf(b: BotLive, had: BotLive | undefined): BotLive {
    if (!had) return b;
    const out: Record<string, unknown> = {...b};
    for (const f of [...DETAIL_FIELDS, ...LISTED_FIELDS]) {
        if (had[f] != null) out[f] = had[f];
    }
    return out as unknown as BotLive;
}

function withoutFields(b: BotLive, fields: readonly (keyof BotLive)[]): BotLive {
    const out: Partial<BotLive> = {...b};
    for (const f of fields) Reflect.deleteProperty(out, f);
    return out as BotLive;
}

/**
 * The live map's feed, through `transport`: every bot the viewer may see, the world the bots see (JSON `world` deltas,
 * or binary world frames), and the topics the page subscribes to. The transport opens, reopens and parks the feed; the
 * stream subscribes again when `transport` or `reconnectKey` changes.
 */
export function useLiveStream(
    transport: LiveTransport,
    reconnectKey?: unknown,
    options: LiveStreamOptions = {},
): LiveStream {
    const [bots, setBots] = useState<BotMap>({});
    const poolMapsRef = useRef(emptyPoolMaps());
    const [world, setWorld] = useState<WorldPools>(EMPTY_WORLD);
    const [clockSkewMs, setClockSkewMs] = useState(0);
    const [connection, setConnection] = useState<Connection>("connecting");
    const [batchAtMs, setBatchAtMs] = useState(() => Date.now());
    const feedRef = useRef<LiveFeed | null>(null);
    const optionsRef = useRef(options);
    useLayoutEffect(() => {
        optionsRef.current = options;
    });

    const send = useCallback((op: object) => feedRef.current?.send(op), []);

    const landBots = useCallback((update: SetStateAction<BotMap>) => {
        setBots(update);
        setBatchAtMs(Date.now());
    }, []);

    const shownRef = useRef<{watched: Set<string>; listed: Set<string>}>({watched: new Set(), listed: new Set()});
    const watch = useCallback(
        (bot: string | null, interest: BotInterest) => {
            const watched = new Set(interest.watched);
            if (bot) watched.add(bot);
            const listed = new Set(interest.listed.filter((u) => !watched.has(u)));
            const was = shownRef.current;
            shownRef.current = {watched, listed};
            const unwatched = [...was.watched].filter((u) => !watched.has(u));
            const unlisted = [...was.listed].filter((u) => !listed.has(u));
            if (unwatched.length > 0 || unlisted.length > 0) {
                setBots((prev) => {
                    const next = {...prev};
                    for (const u of unwatched) {
                        const b = entry(next, u);
                        if (b) next[u] = withoutFields(b, DETAIL_FIELDS);
                    }
                    for (const u of unlisted) {
                        const b = entry(next, u);
                        if (b) next[u] = withoutFields(b, LISTED_FIELDS);
                    }
                    return next;
                });
            }
            send({op: "watch", bot, bots: [...watched], lines: [...listed]});
        },
        [send],
    );

    const [connectedFor, setConnectedFor] = useState<[LiveTransport, unknown]>([transport, reconnectKey]);
    if (connectedFor[0] !== transport || connectedFor[1] !== reconnectKey) {
        setConnectedFor([transport, reconnectKey]);
        setConnection("connecting");
    }

    useEffect(() => {
        let feed: LiveFeed | null = null;
        let mounted = true;
        // The feed's frames, from its latest opening on: a frame of an earlier one is dropped.
        let gen = 0;
        let wire = new WorldSocket();
        let frames: Promise<void> = Promise.resolve();
        // A frame that did not read leaves the pools wrong: the feed's later frames are dropped until it restarts.
        let failed = false;
        // Whether the feed opened before the transport handed its handle back.
        const early = {opened: false};

        const handle = (event: string, d: unknown) => {
            optionsRef.current.onEvent?.(event, d);
            switch (event) {
                case "snapshot": {
                    const list = d as BotLive[];
                    const next: BotMap = {};
                    for (const b of list) next[b.username] = b;
                    landBots(next);
                    setConnection("live");
                    break;
                }
                case "bd": {
                    const {f = [], d: parts = []} = d as BotDeltaWire;
                    if (f.length === 0 && parts.length === 0) return;
                    landBots((prev) => {
                        const next = {...prev};
                        for (const b of f) next[b.username] = withDetailOf(b, entry(prev, b.username));
                        for (const p of parts) {
                            const merged: Record<string, unknown> = {...entry(next, p.username)};
                            for (const [k, v] of Object.entries(p)) {
                                if (v === null) Reflect.deleteProperty(merged, k);
                                else merged[k] = v;
                            }
                            next[p.username] = merged as unknown as BotLive;
                        }
                        return next;
                    });
                    setConnection("live");
                    break;
                }
                case "bx": {
                    const entries = d as BotDeltaWire["d"];
                    if (!entries || entries.length === 0) return;
                    landBots((prev) => {
                        const next = {...prev};
                        const {watched, listed} = shownRef.current;
                        for (const p of entries) {
                            const b = entry(next, p.username);
                            if (!b) continue;
                            const merged: Record<string, unknown> = {...b};
                            const fields = watched.has(p.username)
                                ? DETAIL_ENTRY
                                : listed.has(p.username)
                                  ? LISTED_ENTRY
                                  : [];
                            for (const [k, v] of Object.entries(p)) {
                                if (!fields.includes(k)) continue;
                                if (v === null) Reflect.deleteProperty(merged, k);
                                else merged[k] = v;
                            }
                            next[p.username] = merged as unknown as BotLive;
                        }
                        return next;
                    });
                    break;
                }
                case "batch": {
                    const list = d as BotLive[];
                    if (list.length === 0) return;
                    landBots((prev) => {
                        const next = {...prev};
                        for (const b of list) {
                            const old = entry(next, b.username);
                            next[b.username] = {
                                ...b,
                                npcs: b.npcs ?? old?.npcs,
                                players: b.players ?? old?.players,
                                objects: b.objects ?? old?.objects,
                                wallObjects: b.wallObjects ?? old?.wallObjects,
                                groundItems: b.groundItems ?? old?.groundItems,
                            };
                        }
                        return next;
                    });
                    setConnection("live");
                    break;
                }
                case "bgone": {
                    const names = d as string[];
                    landBots((prev) => {
                        const gone = new Set(names);
                        return Object.fromEntries(Object.entries(prev).filter(([n]) => !gone.has(n)));
                    });
                    break;
                }
                case "build":
                    reloadForBuild(d as string);
                    break;
                case "serverTime":
                    setClockSkewMs((d as number) - Date.now());
                    setServerSkew((d as number) - Date.now());
                    break;
                case "t":
                    topics.frame(d as Parameters<typeof topics.frame>[0]);
                    break;
                case "world":
                    landWorld(applyWorldDelta(poolMapsRef.current, d as WorldDeltaWire), null);
                    break;
                default:
                    break;
            }
        };

        const landWorld = (changed: PoolKey[], tick: number | null) => {
            const maps = poolMapsRef.current;
            const touched = new Set(changed);
            if (touched.size === 0) return;
            setWorld((prev) => ({
                npcs: touched.has("npcs") ? [...maps.npcs.entities.values()] : prev.npcs,
                players: touched.has("players") ? [...maps.players.entities.values()] : prev.players,
                objects: touched.has("objects") ? [...maps.objects.entities.values()] : prev.objects,
                wallObjects: touched.has("wallObjects") ? [...maps.wallObjects.entities.values()] : prev.wallObjects,
                groundItems: touched.has("groundItems") ? [...maps.groundItems.entities.values()] : prev.groundItems,
                tick,
            }));
        };

        const frame = (data: ArrayBuffer) => {
            if (failed || !mounted) return;
            const of = gen;
            const own = wire;
            // Inflating is asynchronous: each frame waits for the one before it, so they land in order.
            frames = frames
                .then(() => own.frame(data))
                .then((frame) => {
                    if (frame === null || failed || of !== gen) return;
                    const t = applyWorldFrame(poolMapsRef.current, frame);
                    if (t.full) optionsRef.current.onFullWorld?.(own.world);
                    landWorld(t.changed, t.tick);
                    if (t.chat.length > 0 && own.world !== null) {
                        optionsRef.current.onWorldChat?.(own.world, t.tick, t.chat);
                    }
                    if (t.bubbles.length > 0 && own.world !== null) {
                        optionsRef.current.onWorldBubbles?.(own.world, t.tick, t.bubbles);
                    }
                    if (t.projectiles.length > 0 && own.world !== null) {
                        optionsRef.current.onWorldProjectiles?.(own.world, t.tick, t.projectiles);
                    }
                    if ((t.full || t.ticks.length > 0 || t.memory.length > 0) && own.world !== null) {
                        optionsRef.current.onWorldTimes?.(own.world, own.tickMs, t.full, t.ticks, t.memory);
                    }
                })
                .catch((e: unknown) => {
                    if (of !== gen || failed) return;
                    failed = true;
                    if (e instanceof UnknownFormat) {
                        console.error(`world map: ${e.message}; reload the page`);
                        setConnection("outdated");
                        disconnected();
                        feed?.close();
                        return;
                    }
                    // The pools may hold part of a frame that did not read: a new feed seeds them afresh.
                    feed?.restart();
                });
        };

        const disconnected = () => {
            gen++;
            early.opened = false;
            topics.detach();
            optionsRef.current.onDisconnect?.();
        };

        const handler: LiveFeedHandler = {
            opened() {
                gen++;
                wire = new WorldSocket();
                failed = false;
                setConnection((c) => (c === "idle" ? "connecting" : c));
                const f = feed;
                if (f) topics.attach((op) => f.send(op));
                else early.opened = true;
            },
            event(e, d) {
                if (failed) return;
                handle(e, d);
            },
            binary: frame,
            closed(why) {
                disconnected();
                setConnection((c) => (c === "outdated" ? c : why === "parked" ? "idle" : "error"));
            },
        };
        const opened = transport(() => optionsRef.current.feedArgs?.() ?? {}, handler);
        feed = opened;
        feedRef.current = opened;
        if (early.opened) topics.attach((op) => opened.send(op));

        return () => {
            mounted = false;
            feed = null;
            gen++;
            if (feedRef.current === opened) feedRef.current = null;
            topics.detach();
            opened.close();
        };
    }, [transport, reconnectKey, landBots]);

    return {bots, landBots, connection, world, batchAtMs, clockSkewMs, watch, send};
}

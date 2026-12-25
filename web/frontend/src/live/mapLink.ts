import type {LiveFeedHandler, LiveTransport} from "@rsc-map-renderer/livemap";
import {
    commandFrame,
    CONTROLLED,
    controlFrame,
    ERROR,
    FrameReader,
    hello,
    interest,
    MAP,
    type MapMessage,
    msg,
    OWN,
    PREAMBLE,
    ping,
    readControlled,
    readError,
    readMap,
    readWelcome,
    renew,
    SESSION_REJECTED,
    SUBPROTOCOL,
    watch,
    WELCOME,
    type Welcome,
} from "./mapWire.ts";
import {gameUrl, noteAnswer, refreshSession} from "../pageState.ts";
import {HEARTBEAT_MS, heartbeatPacket} from "../world/play/encode.ts";
import type {ControlState} from "../world/play/types.ts";

/** Where a world is shown from: its number, its JVM's link URL, and its realm's key, whose token the link takes. */
export interface MapRoute {
    world: number;
    link: string;
    realm: string;
}

/** A map token the website minted (`POST /api/map/token`), and when it lapses, epoch seconds. */
export interface MapToken {
    token: string;
    expires: number;
}

/** The website's refusal of a token: `403` the viewer may not follow the character, `404` the realm has none such. */
export class TokenRefused extends Error {
    readonly status: number;

    constructor(status: number) {
        super(`/api/map/token → ${status}`);
        this.status = status;
    }
}

/**
 * A token, asked of the website at each call; `fresh` has the website ask the logins first, as after a world ended the
 * link for its session's news (§7.2).
 */
export type TokenSource = (fresh?: boolean) => Promise<MapToken>;

/** The socket a link runs on: a browser's WebSocket, or a test's. */
export interface LinkSocket {
    binaryType: BinaryType;
    readonly readyState: number;
    onopen: ((ev: Event) => unknown) | null;
    onmessage: ((ev: MessageEvent) => unknown) | null;
    onclose: ((ev: CloseEvent) => unknown) | null;
    send(data: Uint8Array): void;
    close(): void;
}

export type OpenSocket = (url: string) => LinkSocket;

const browserSocket: OpenSocket = (url) => new WebSocket(url, SUBPROTOCOL) as unknown as LinkSocket;

const OPEN = 1;
const RETRY_MIN_MS = 1_000;
const RETRY_MAX_MS = 30_000;
// A link up this long counts as a good one: the next drop retries from the shortest wait again.
const STABLE_MS = 30_000;
const PARK_HIDDEN_MS = 60_000;
// A refused token is asked for again at once, unless the last refusal was this recent: then the link waits as a drop does.
const REFUSALS_APART_MS = 10_000;

/** What a {@link Link} tells its owner. */
interface LinkHandler {
    /** WELCOME came: the world to WATCH, `"none"` to watch none (a follow's), null for none to be had (the link is then lost). */
    welcome(w: Welcome): number | "none" | null;
    /** WELCOME came and the first WATCH, if any, went: the MSGs held follow it. */
    ready?(): void;
    map(m: MapMessage): void;
    /** An OWN frame's payload: a stream of one of the token's characters (§7.5). */
    own?(payload: Uint8Array): void;
    /** CONTROLLED (§7.8): the link's control `id` granted (0), refused (1) or ended (2), and its code. */
    controlled?(id: number, state: number, code: number): void;
    /** ERROR 11: the token was refused or lapsed. */
    rejected(): void;
    /** The link closed, failed or sent what does not read. */
    lost(): void;
    /** A renewal's token could not be had. */
    renewFailed?(e: unknown): void;
}

/**
 * One map link (docs/2026-11-24-world-map.md §7.1) to a JVM's endpoint: the preamble and HELLO as it opens, a WATCH as
 * WELCOME comes, a PING each heartbeat and a fresh TOKEN each renewal while it lasts. Not reopened: its owner opens
 * another.
 */
export class Link {
    private readonly ws: LinkSocket;
    private readonly handler: LinkHandler;
    private readonly fresh: TokenSource;
    private readonly reader = new FrameReader();
    private done = false;
    /** WELCOME came: the page's frames go at once from then. */
    private ready = false;
    private held: Uint8Array[] = [];
    /** The last INTEREST, sent as the link starts watching: the JVM keeps it across WATCHes. */
    private interestFrame: Uint8Array | null = null;
    private beat: ReturnType<typeof setInterval> | undefined;
    private renewal: ReturnType<typeof setInterval> | undefined;
    private pings = 0;
    /** When the socket opened, epoch ms; null before. */
    upAt: number | null = null;

    constructor(open: OpenSocket, url: string, token: string, fresh: TokenSource, handler: LinkHandler) {
        this.handler = handler;
        this.fresh = fresh;
        const ws = open(url);
        this.ws = ws;
        ws.binaryType = "arraybuffer";
        ws.onopen = () => {
            if (this.done) return;
            this.upAt = Date.now();
            ws.send(PREAMBLE.slice());
            ws.send(hello(token));
        };
        ws.onmessage = (ev: MessageEvent) => {
            if (this.done) return;
            const data: unknown = ev.data;
            if (!(data instanceof ArrayBuffer)) return;
            let frames;
            try {
                frames = this.reader.push(new Uint8Array(data));
            } catch {
                this.fail();
                return;
            }
            for (const f of frames) {
                if (this.isDone()) return;
                this.frame(f.type, f.payload);
            }
        };
        ws.onclose = () => this.fail();
    }

    /** Watches world `n` instead, seeded afresh; before WELCOME, the world WELCOME's handler names is watched. */
    watch(n: number): void {
        if (!this.done && this.ready && this.ws.readyState === OPEN) this.ws.send(watch(n));
    }

    /** A page's ask, sent once WELCOME came and the link's first WATCH, if any, went. */
    msg(m: object): void {
        if (this.done) return;
        const f = msg(m);
        if (this.ready && this.ws.readyState === OPEN) this.ws.send(f);
        else this.held.push(f);
    }

    /** INTEREST in `names`, by slot: sent once the link watches a world, the last one only. */
    interest(names: readonly string[]): void {
        if (this.done) return;
        this.interestFrame = interest(names);
        if (this.ready && this.ws.readyState === OPEN) this.ws.send(this.interestFrame);
    }

    /** CONTROL: control `name` on `world` as the link's control `id`; nothing before WELCOME. */
    control(id: number, world: number, name: string): boolean {
        if (this.done || !this.ready || this.ws.readyState !== OPEN) return false;
        this.ws.send(controlFrame(id, world, name));
        return true;
    }

    /** COMMAND: packets for the link's control `id`. */
    command(id: number, packets: Uint8Array): boolean {
        if (this.done || !this.ready || this.ws.readyState !== OPEN) return false;
        this.ws.send(commandFrame(id, packets));
        return true;
    }

    /** Closes the link, its owner told nothing. */
    close(): void {
        if (this.done) return;
        this.done = true;
        clearInterval(this.beat);
        clearInterval(this.renewal);
        this.held = [];
        this.ws.onopen = null;
        this.ws.onmessage = null;
        this.ws.onclose = null;
        this.ws.close();
    }

    private isDone(): boolean {
        return this.done;
    }

    private fail(): void {
        if (this.done) return;
        this.close();
        this.handler.lost();
    }

    private frame(type: number | null, payload: Uint8Array): void {
        switch (type) {
            case WELCOME: {
                let w: Welcome;
                try {
                    w = readWelcome(payload);
                } catch {
                    this.fail();
                    return;
                }
                const world = this.handler.welcome(w);
                if (world == null) {
                    this.fail();
                    return;
                }
                this.timers(w.heartbeatS, w.renewS);
                if (world !== "none") this.ws.send(watch(world));
                this.ready = true;
                this.handler.ready?.();
                for (const f of this.held) this.ws.send(f);
                this.held = [];
                if (this.interestFrame) this.ws.send(this.interestFrame);
                return;
            }
            case MAP: {
                let m: MapMessage | null;
                try {
                    m = readMap(payload);
                } catch {
                    // An event that does not read: the next brings a fresh one.
                    return;
                }
                if (m) this.handler.map(m);
                return;
            }
            case ERROR: {
                let code = -1;
                try {
                    code = readError(payload).code;
                } catch {
                    // an ERROR that does not read is lost as any other
                }
                this.close();
                if (code === SESSION_REJECTED) this.handler.rejected();
                else this.handler.lost();
                return;
            }
            case OWN:
                this.handler.own?.(payload);
                return;
            case CONTROLLED: {
                let c: ReturnType<typeof readControlled>;
                try {
                    c = readControlled(payload);
                } catch {
                    this.fail();
                    return;
                }
                this.handler.controlled?.(c.id, c.state, c.code);
                return;
            }
            default:
                // PONG.
                return;
        }
    }

    private timers(heartbeatS: number, renewS: number): void {
        clearInterval(this.beat);
        clearInterval(this.renewal);
        if (heartbeatS > 0) {
            this.beat = setInterval(() => {
                if (!this.done && this.ws.readyState === OPEN) this.ws.send(ping(++this.pings));
            }, heartbeatS * 1000);
        }
        if (renewS > 0) {
            this.renewal = setInterval(() => {
                this.fresh().then(
                    (t) => {
                        if (!this.done && this.ws.readyState === OPEN) this.ws.send(renew(t.token));
                    },
                    // Unrenewed, the token lapses and ERROR 11 brings another.
                    (e: unknown) => {
                        if (!this.done) this.handler.renewFailed?.(e);
                    },
                );
            }, renewS * 1000);
        }
    }
}

/**
 * What every owner of links does alike: it opens them again after a drop, waiting longer while they drop soon after
 * opening, parks them a minute after the page is hidden and at once when the page is frozen or put in the back-forward
 * cache, and opens them again when the page is seen.
 */
abstract class Reconnecting {
    protected disposed = false;
    private parked = false;
    private frozen = false;
    private retryMs = RETRY_MIN_MS;
    private retryTimer: ReturnType<typeof setTimeout> | undefined;
    private parkTimer: ReturnType<typeof setTimeout> | undefined;
    private refusedAt = -Infinity;
    /** A link's token was refused: the next open asks the website for a fresh one. */
    private freshNext = false;
    private unlisten: () => void = () => undefined;

    /** Opens its links, the first time and again. */
    protected abstract open(): void;
    /** Closes its links, telling nothing. */
    protected abstract shut(): void;
    /** Tells its user the links stopped. */
    protected abstract stopped(why: "dropped" | "parked"): void;

    /** Starts it: a subclass calls this once its fields are set. */
    protected begin(): void {
        this.unlisten = this.watchPage();
        this.open();
    }

    protected get active(): boolean {
        return !this.disposed && !this.parked;
    }

    /** A link of it dropped or failed, up since `upAt`: all close, and open again after the wait. */
    protected lost(upAt: number | null): void {
        if (!this.active) return;
        if (upAt != null && Date.now() - upAt >= STABLE_MS) this.retryMs = RETRY_MIN_MS;
        this.shut();
        if (this.hidden()) {
            this.parkNow();
            return;
        }
        this.stopped("dropped");
        this.retry();
    }

    /**
     * A link's token was refused: opened again at once with a fresh one, unless that keeps happening. The page asks who
     * it is, as a logout or a change of rights elsewhere ends its links.
     */
    protected rejected(upAt: number | null): void {
        if (!this.active) return;
        void refreshSession(true);
        this.freshNext = true;
        const now = Date.now();
        const soon = now - this.refusedAt < REFUSALS_APART_MS;
        this.refusedAt = now;
        if (soon) {
            this.lost(upAt);
            return;
        }
        this.shut();
        this.open();
    }

    /** Whether this open's token is to be asked of the website fresh; asked once an open. */
    protected fresh(): boolean {
        const f = this.freshNext;
        this.freshNext = false;
        return f;
    }

    /** Ends it for good. */
    protected dispose(): void {
        if (this.disposed) return;
        this.disposed = true;
        this.unlisten();
        clearTimeout(this.parkTimer);
        clearTimeout(this.retryTimer);
        this.shut();
    }

    /** Closes its links and opens them again after a drop's wait. */
    protected again(): void {
        if (!this.active) return;
        this.shut();
        this.stopped("dropped");
        this.retry();
    }

    private retry(): void {
        clearTimeout(this.retryTimer);
        // Spread, so the pages a restart dropped come back over a span rather than at one instant.
        this.retryTimer = setTimeout(
            () => {
                this.retryTimer = undefined;
                if (this.active) this.open();
            },
            this.retryMs * (0.75 + Math.random() * 0.5),
        );
        this.retryMs = Math.min(this.retryMs * 2, RETRY_MAX_MS);
    }

    private hidden(): boolean {
        return this.frozen || (typeof document !== "undefined" && document.hidden);
    }

    private parkNow(): void {
        clearTimeout(this.parkTimer);
        this.parkTimer = undefined;
        if (!this.active) return;
        this.parked = true;
        clearTimeout(this.retryTimer);
        this.retryTimer = undefined;
        this.shut();
        this.stopped("parked");
    }

    private unpark(): void {
        clearTimeout(this.parkTimer);
        this.parkTimer = undefined;
        if (this.disposed || !this.parked || this.hidden()) return;
        this.parked = false;
        this.retryMs = RETRY_MIN_MS;
        this.open();
    }

    private watchPage(): () => void {
        if (typeof document === "undefined" || typeof window === "undefined") return () => undefined;
        const parkLater = () => {
            this.parkTimer ??= setTimeout(() => {
                this.parkTimer = undefined;
                if (document.hidden) this.parkNow();
            }, PARK_HIDDEN_MS);
        };
        const onVisibility = () => {
            if (document.hidden) parkLater();
            else this.unpark();
        };
        const onFreeze = () => {
            this.frozen = true;
            this.parkNow();
        };
        const onResume = () => {
            this.frozen = false;
            this.unpark();
        };
        const onPageHide = (e: PageTransitionEvent) => {
            if (e.persisted) onFreeze();
        };
        const onPageShow = (e: PageTransitionEvent) => {
            if (e.persisted) onResume();
        };
        document.addEventListener("visibilitychange", onVisibility);
        document.addEventListener("freeze", onFreeze);
        document.addEventListener("resume", onResume);
        window.addEventListener("pagehide", onPageHide);
        window.addEventListener("pageshow", onPageShow);
        if (document.hidden) parkLater();
        return () => {
            document.removeEventListener("visibilitychange", onVisibility);
            document.removeEventListener("freeze", onFreeze);
            document.removeEventListener("resume", onResume);
            window.removeEventListener("pagehide", onPageHide);
            window.removeEventListener("pageshow", onPageShow);
        };
    }
}

/** A control the page holds: its page id, stable across links, and its id on the link that carries it now. */
interface Held {
    readonly id: number;
    readonly world: number;
    readonly name: string;
    state: ControlState;
    link: Link | null;
    wire: number;
    beat: ReturnType<typeof setTimeout> | undefined;
}

/** A ready link the controls may ride, and what is theirs on it. */
interface Carrier {
    worlds: ReadonlySet<number>;
    nextWire: number;
    byWire: Map<number, Held>;
}

/** Hears a control's state change: its page id and its state. */
export type ControlListener = (id: number, state: ControlState) => void;

/**
 * The page's control of its characters (docs/2026-11-24-world-map.md §7.8) over the map's links: CONTROL, COMMAND and
 * CONTROLLED. A control is the page's by an id of its own, stable across links; each link it is sent on numbers it
 * afresh. While no link carries it a control is "ended lost", and a link that comes up whose JVM has the control's world
 * is sent its CONTROL again, as the same login, and the world attaches it again; no COMMAND goes before it is granted
 * on that link. A control refused or ended by the world is final: Play again is a new control. While granted it
 * sends the custom client's heartbeat when nothing else went for its interval.
 */
export class MapPlay {
    private nextId = 1;
    private readonly held = new Map<number, Held>();
    private readonly carriers = new Map<Link, Carrier>();
    private readonly listeners = new Set<ControlListener>();

    /**
     * Controls `name` on world `world`, at once on a ready link whose JVM has the world, else when one comes up.
     * Returns the control's page id.
     */
    control(world: number, name: string): number {
        const h: Held = {
            id: this.nextId++,
            world,
            name,
            state: {state: "asking"},
            link: null,
            wire: 0,
            beat: undefined,
        };
        this.held.set(h.id, h);
        this.tell(h);
        this.ask(h);
        return h.id;
    }

    /**
     * Sends control `id` the custom client's packets (encodeCommand's) as one COMMAND; false, and nothing sent, unless
     * it is granted.
     */
    command(id: number, packets: Uint8Array): boolean {
        const h = this.held.get(id);
        if (h?.state.state !== "granted" || !h.link?.command(h.wire, packets)) return false;
        this.beat(h);
        return true;
    }

    /** Control `id`'s state; null for none held. */
    state(id: number): ControlState | null {
        return this.held.get(id)?.state ?? null;
    }

    /** The controls held, by page id. */
    controls(): readonly {id: number; world: number; name: string; state: ControlState}[] {
        return [...this.held.values()].map(({id, world, name, state}) => ({id, world, name, state}));
    }

    /**
     * Forgets control `id`: nothing is sent for it again, and its CONTROLLED frames are not heard. The world keeps the
     * session by its own rules: the logout packet is what logs a character out.
     */
    release(id: number): void {
        const h = this.held.get(id);
        if (!h) return;
        clearTimeout(h.beat);
        this.held.delete(id);
        if (h.link) this.carriers.get(h.link)?.byWire.delete(h.wire);
    }

    /** Hears each control's state change; returns what stops it. */
    subscribe(listener: ControlListener): () => void {
        this.listeners.add(listener);
        return () => this.listeners.delete(listener);
    }

    /** `link` is ready, its JVM's worlds `worlds`: it carries the controls of those worlds that no link carries. */
    attached(link: Link, worlds: readonly number[]): void {
        if (this.carriers.has(link)) return;
        this.carriers.set(link, {worlds: new Set(worlds), nextWire: 1, byWire: new Map()});
        for (const h of this.held.values()) if (!h.link && this.live(h)) this.ask(h);
    }

    /** `link` is gone: each control on it is lost until a link carries it again. */
    detached(link: Link): void {
        const c = this.carriers.get(link);
        if (!c) return;
        this.carriers.delete(link);
        for (const h of c.byWire.values()) {
            h.link = null;
            this.set(h, {state: "ended", code: "lost"});
            this.ask(h);
        }
    }

    /** CONTROLLED on `link` for its control `wire`. */
    controlled(link: Link, wire: number, state: number, code: number): void {
        const c = this.carriers.get(link);
        const h = c?.byWire.get(wire);
        if (!c || !h) return;
        if (state === 0) {
            this.set(h, {state: "granted"});
            this.beat(h);
            return;
        }
        c.byWire.delete(wire);
        h.link = null;
        this.set(h, state === 1 ? {state: "refused", code} : {state: "ended", code});
    }

    /** Whether `h` is still to be carried: neither refused nor ended by the world. */
    private live(h: Held): boolean {
        return h.state.state === "asking" || h.state.state === "granted" || h.state.code === "lost";
    }

    /** Sends `h`'s CONTROL on a ready link whose JVM has its world. */
    private ask(h: Held): void {
        for (const [link, c] of this.carriers) {
            if (!c.worlds.has(h.world)) continue;
            const wire = c.nextWire++;
            if (!link.control(wire, h.world, h.name)) continue;
            h.link = link;
            h.wire = wire;
            c.byWire.set(wire, h);
            if (h.state.state !== "asking") this.set(h, {state: "asking"});
            return;
        }
    }

    /** checkConnection's heartbeat (Client_Base mudclient.java:1633-1646): 67 once nothing went for its interval. */
    private beat(h: Held): void {
        clearTimeout(h.beat);
        h.beat = setTimeout(() => {
            h.beat = undefined;
            if (this.held.get(h.id) === h) this.command(h.id, heartbeatPacket());
        }, HEARTBEAT_MS);
    }

    private set(h: Held, state: ControlState): void {
        if (state.state !== "granted") {
            clearTimeout(h.beat);
            h.beat = undefined;
        }
        h.state = state;
        this.tell(h);
    }

    private tell(h: Held): void {
        for (const l of this.listeners) l(h.id, h.state);
    }
}

/** The page's controls, on the map's links. */
export const MAP_PLAY = new MapPlay();

export interface MapLinkOptions {
    /** World `world`'s route, the first world's for null; null for none, asked again after a drop's wait. */
    route(world: number | null): Promise<MapRoute | null>;
    /** A token of `realm`; `fresh` as {@link TokenSource}'s. */
    token(realm: string, fresh?: boolean): Promise<MapToken>;
    open?: OpenSocket;
    /** The page's controls, which ride the feed's link: {@link MAP_PLAY} but a test's. */
    play?: MapPlay;
}

/**
 * The page's ops a map link carries as MSG; `world` is a WATCH, `interest` an INTEREST, and any other is dropped. An
 * OWN frame comes to the page as the event `ownStream`, its payload the data, and each new link as `ownReset`.
 */
const MSG_OPS = new Set(["inspect", "peek", "inspectNamed", "follow"]);

/**
 * The map's feed over a map link straight to the JVM of the world shown (docs/2026-11-24-world-map.md §7): one link at
 * a time, signed in by a token the website mints and renews. A world of the same JVM is a WATCH on the link; one of
 * another JVM moves the feed to that JVM's link, its world's seed following as a WATCH's would.
 */
export function mapLinkTransport(options: MapLinkOptions): LiveTransport {
    return (args, handler) => new MapFeed(options, args, handler);
}

class MapFeed extends Reconnecting {
    private readonly options: MapLinkOptions;
    private readonly openSocket: OpenSocket;
    private readonly args: () => Record<string, string>;
    private readonly handler: LiveFeedHandler;
    private readonly play: MapPlay;
    /** Each start of a link: what an older start's answers come to is dropped. */
    private gen = 0;
    private link: Link | null = null;
    private route: MapRoute | null = null;
    /** The page's last INTEREST, each new link's too. */
    private interestNames: readonly string[] | null = null;

    constructor(options: MapLinkOptions, args: () => Record<string, string>, handler: LiveFeedHandler) {
        super();
        this.options = options;
        this.openSocket = options.open ?? browserSocket;
        this.args = args;
        this.handler = handler;
        this.play = options.play ?? MAP_PLAY;
        this.begin();
    }

    send(op: object): void {
        if (this.disposed) return;
        const o = op as {op?: unknown; world?: unknown};
        if (o.op === "world") {
            const n = Number(o.world);
            if (Number.isInteger(n) && n > 0) this.show(n);
            return;
        }
        if (o.op === "interest") {
            const names = (op as {names?: unknown}).names;
            if (!Array.isArray(names) || !names.every((n) => typeof n === "string")) return;
            this.interestNames = names;
            this.link?.interest(this.interestNames);
            return;
        }
        if (typeof o.op === "string" && MSG_OPS.has(o.op)) this.link?.msg(op);
    }

    restart(): void {
        if (this.link) this.again();
    }

    close(): void {
        this.dispose();
    }

    protected override open(): void {
        const gen = ++this.gen;
        this.handler.opened();
        this.options.route(this.wanted()).then(
            (route) => {
                if (gen !== this.gen) return;
                if (route) this.start(gen, route);
                else this.lost(null);
            },
            () => {
                if (gen === this.gen) this.lost(null);
            },
        );
    }

    protected override shut(): void {
        this.gen++;
        if (this.link) this.play.detached(this.link);
        this.link?.close();
        this.link = null;
    }

    protected override stopped(why: "dropped" | "parked"): void {
        this.handler.closed(why);
    }

    /** The world the page shows, as the map's args name it; null for none yet. */
    private wanted(): number | null {
        const n = Number(this.args().world);
        return Number.isInteger(n) && n > 0 ? n : null;
    }

    private start(gen: number, route: MapRoute): void {
        const renewal: TokenSource = () => this.options.token(route.realm);
        this.options.token(route.realm, this.fresh()).then(
            (t) => {
                if (gen !== this.gen) return;
                this.route = route;
                let worlds: readonly number[] = [];
                const link: Link = new Link(this.openSocket, route.link, t.token, renewal, {
                    welcome: (w) => {
                        worlds = w.worlds;
                        return this.wanted() ?? route.world;
                    },
                    ready: () => {
                        if (this.link === link) this.play.attached(link, worlds);
                    },
                    controlled: (id, state, code) => {
                        if (this.link === link) this.play.controlled(link, id, state, code);
                    },
                    map: (m) => {
                        if (m.kind === "frame") this.handler.binary(m.bytes.slice().buffer);
                        else this.handler.event(m.e, m.d, {e: m.e, d: m.d});
                    },
                    own: (payload) => {
                        if (this.link === link) this.handler.event("ownStream", payload, {e: "ownStream"});
                    },
                    rejected: () => {
                        if (this.link === link) this.rejected(link.upAt);
                    },
                    lost: () => {
                        if (this.link === link) this.lost(link.upAt);
                    },
                });
                this.link = link;
                this.handler.event("ownReset", null, {e: "ownReset"});
                if (this.interestNames) link.interest(this.interestNames);
            },
            () => {
                if (gen === this.gen) this.lost(null);
            },
        );
    }

    /** Shows world `n`: a WATCH when its JVM's link is this one, else the feed moved to that JVM's link. */
    private show(n: number): void {
        const gen = this.gen;
        this.options.route(n).then(
            (route) => {
                if (gen !== this.gen || !this.active) return;
                if (!route) {
                    this.lost(null);
                    return;
                }
                const now = this.route;
                if (this.link && now?.link === route.link && now.realm === route.realm) {
                    this.route = route;
                    this.link.watch(n);
                    return;
                }
                this.shut();
                this.handler.opened();
                this.start(this.gen, route);
            },
            () => undefined,
        );
    }
}

/** What a staff page sees of a followed character: its records by name, none while no world shows it, or a refusal. */
export type FollowState =
    {kind: "shown"; records: Readonly<Record<string, unknown>>} | {kind: "absent"} | {kind: "refused"; status: number};

export interface FollowOptions {
    /** The routes of the realm's worlds. */
    routes(): Promise<readonly MapRoute[]>;
    /** A token of the realm that may follow the character; `fresh` as {@link TokenSource}'s. */
    token(fresh?: boolean): Promise<MapToken>;
    open?: OpenSocket;
}

/**
 * A staff page's live view of character `name` (docs/2026-11-24-world-map.md §7.6): a link to each JVM of the realm,
 * each following the name and watching no world; the character is the one link's that shows it. `listen` hears each
 * change. Returns what ends it.
 */
export function followCharacter(
    name: string,
    options: FollowOptions,
    listen: (state: FollowState) => void,
): () => void {
    const f = new Follow(name, options, listen, null);
    return () => f.end();
}

/** An owner's or a staff page's watch of a hosted bot: its follow's records as {@link followCharacter}'s, and its `bot` events. */
export interface BotWatching {
    end(): void;
    /** Asks for the bot's variables, which come in a `bot` event's `vars`. */
    askVars(): void;
}

/**
 * A page's watch of the hosted bot of character `name` (docs/hosted-engine.md §13): each JVM of the realm's link
 * follows the character and watches its bot (`{"op": "bot"}`); `listen` hears the follow, `bot` each `bot` event.
 */
export function watchBot(
    name: string,
    options: FollowOptions,
    listen: (state: FollowState) => void,
    bot: (event: unknown) => void,
): BotWatching {
    const f = new Follow(name, options, listen, bot);
    return {end: () => f.end(), askVars: () => f.askVars()};
}

interface Followed {
    link: Link | null;
    /** Whether the link has said anything of the character since it opened. */
    heard: boolean;
    records: Map<string, unknown> | null;
}

class Follow extends Reconnecting {
    private readonly name: string;
    private readonly options: FollowOptions;
    private readonly openSocket: OpenSocket;
    private readonly listen: (state: FollowState) => void;
    private gen = 0;
    private links: Followed[] = [];
    private last = "";
    /** A bot watch's: where its `bot` events go; null for a follow alone. */
    private readonly bot: ((event: unknown) => void) | null;

    constructor(
        name: string,
        options: FollowOptions,
        listen: (state: FollowState) => void,
        bot: ((event: unknown) => void) | null,
    ) {
        super();
        this.name = name;
        this.options = options;
        this.openSocket = options.open ?? browserSocket;
        this.listen = listen;
        this.bot = bot;
        this.begin();
    }

    end(): void {
        this.dispose();
    }

    askVars(): void {
        for (const f of this.links) f.link?.msg({op: "botVars"});
    }

    protected override open(): void {
        const gen = ++this.gen;
        Promise.all([this.options.routes(), this.options.token(this.fresh())]).then(
            ([routes, t]) => {
                if (gen !== this.gen) return;
                const urls = [...new Set(routes.map((r) => r.link))];
                if (urls.length === 0) {
                    this.lost(null);
                    return;
                }
                const renewal: TokenSource = () => this.options.token();
                this.links = urls.map((url) => this.follow(url, t.token, renewal));
            },
            (e: unknown) => {
                if (gen === this.gen) this.failed(e);
            },
        );
    }

    private follow(url: string, token: string, renewal: TokenSource): Followed {
        const f: Followed = {link: null, heard: false, records: null};
        const mine = () => this.links.includes(f);
        f.link = new Link(this.openSocket, url, token, renewal, {
            welcome: () => "none",
            ready: () => f.link?.msg({op: this.bot ? "bot" : "follow", name: this.name}),
            map: (m) => {
                if (m.kind !== "event") return;
                if (m.e === "character") this.heard(f, m.d);
                else if (m.e === "bot" && this.bot && mine()) this.bot(m.d);
            },
            rejected: () => {
                if (mine()) this.rejected(f.link?.upAt ?? null);
            },
            lost: () => {
                if (mine()) this.lost(f.link?.upAt ?? null);
            },
            renewFailed: (e) => {
                if (mine()) this.failed(e);
            },
        });
        return f;
    }

    protected override shut(): void {
        this.gen++;
        for (const f of this.links) f.link?.close();
        this.links = [];
    }

    protected override stopped(): void {
        // What the view shows stays until a link says otherwise.
    }

    private failed(e: unknown): void {
        if (e instanceof TokenRefused) this.refuse(e.status);
        else this.lost(null);
    }

    private refuse(status: number): void {
        this.dispose();
        this.listen({kind: "refused", status});
    }

    private heard(f: Followed, d: unknown): void {
        if (d == null || typeof d !== "object") return;
        const c = d as {
            name?: unknown;
            f?: Record<string, unknown>;
            u?: Record<string, unknown>;
            r?: string[];
            absent?: unknown;
            denied?: unknown;
        };
        if (typeof c.name !== "string" || c.name.toLowerCase() !== this.name.toLowerCase()) return;
        if (c.denied === true) {
            this.refuse(403);
            return;
        }
        f.heard = true;
        if (c.absent === true) {
            f.records = null;
        } else if (c.f) {
            f.records = new Map(Object.entries(c.f));
        } else if (f.records) {
            for (const [k, v] of Object.entries(c.u ?? {})) f.records.set(k, v);
            for (const k of c.r ?? []) f.records.delete(k);
        }
        this.tell();
    }

    /** Tells the view what the links show: the one link's that shows the character, else none once every link said. */
    private tell(): void {
        const shown = this.links.find((f) => (f.records?.size ?? 0) > 0)?.records;
        if (!shown && !this.links.every((f) => f.heard)) return;
        const state: FollowState = shown ? {kind: "shown", records: Object.fromEntries(shown)} : {kind: "absent"};
        const key = JSON.stringify(state);
        if (key === this.last) return;
        this.last = key;
        this.listen(state);
    }
}

/**
 * A map token from the website, the page's login's (a public one for none); `follow` names the character a staff page
 * follows; `fresh` as {@link TokenSource}'s.
 */
export async function fetchMapToken(realm: string, follow?: string, fresh?: boolean): Promise<MapToken> {
    const r = await fetch("/api/map/token", {
        method: "POST",
        credentials: "same-origin",
        headers: {"Content-Type": "application/json", Accept: "application/json"},
        body: JSON.stringify({realm, ...(follow == null ? {} : {follow}), ...(fresh ? {fresh: true} : {})}),
    });
    noteAnswer(r);
    if (r.status === 403 || r.status === 404) throw new TokenRefused(r.status);
    if (!r.ok) throw new Error(`/api/map/token → ${r.status}`);
    return (await r.json()) as MapToken;
}

/** How long the world list's links are used before it is asked again. */
const ROUTES_FRESH_MS = 5_000;
let routesRead: {at: number; routes: Promise<readonly MapRoute[]>} | null = null;

/** The worlds' routes as the website lists them (`/api/worlds`' `link`): those with a link. */
export function worldRoutes(): Promise<readonly MapRoute[]> {
    const now = Date.now();
    if (routesRead && now - routesRead.at < ROUTES_FRESH_MS) return routesRead.routes;
    const routes = fetch(gameUrl("/api/worlds"), {headers: {Accept: "application/json"}})
        .then((r) => {
            noteAnswer(r);
            if (!r.ok) throw new Error(`/api/worlds → ${r.status}`);
            return r.json() as Promise<{world: number; realm: string; link: string | null}[]>;
        })
        .then((list) => list.flatMap((w) => (w.link ? [{world: w.world, link: w.link, realm: w.realm}] : [])));
    const read = {at: now, routes};
    routesRead = read;
    routes.catch(() => {
        if (routesRead === read) routesRead = null;
    });
    return routes;
}

/** World `world`'s route, the first listed for null. */
export async function worldRoute(world: number | null): Promise<MapRoute | null> {
    const routes = await worldRoutes();
    return (world == null ? routes.at(0) : routes.find((r) => r.world === world)) ?? null;
}

/** The map's feed on the worlds' own links, as the website lists them and mints their tokens. */
export const MAP_LINK: LiveTransport = mapLinkTransport({
    route: worldRoute,
    token: (realm, fresh) => fetchMapToken(realm, undefined, fresh),
});

/** The page's login's watch of its bot of `name` of realm `realm` ({@link watchBot}), on the login's own token. */
export function watchBotOnSite(
    realm: string,
    name: string,
    listen: (state: FollowState) => void,
    bot: (event: unknown) => void,
): BotWatching {
    return watchBot(
        name,
        {
            routes: async () => (await worldRoutes()).filter((r) => r.realm === realm),
            token: (fresh) => fetchMapToken(realm, undefined, fresh),
        },
        listen,
        bot,
    );
}

/**
 * A page's watch of its login's hosted bots of a realm (docs/hosted-engine.md §13): one link to a JVM of the realm asks
 * `{"op": "hosted"}`, and `listen` hears each `hosted` event's data, the bots whole, the first at once and again at each
 * change; and each `botStatus` event's, a running bot's status as it changes. A link dropped opens again, and its first
 * event is the bots as they stand: nothing is missed meanwhile but the wait. A refused token ends it.
 */
export function watchHosted(
    options: FollowOptions,
    listen: (data: unknown, event: "hosted" | "botStatus") => void,
): () => void {
    const w = new HostedWatch(options, listen);
    return () => w.end();
}

class HostedWatch extends Reconnecting {
    private readonly options: FollowOptions;
    private readonly openSocket: OpenSocket;
    private readonly listen: (data: unknown, event: "hosted" | "botStatus") => void;
    private gen = 0;
    private link: Link | null = null;

    constructor(options: FollowOptions, listen: (data: unknown, event: "hosted" | "botStatus") => void) {
        super();
        this.options = options;
        this.openSocket = options.open ?? browserSocket;
        this.listen = listen;
        this.begin();
    }

    end(): void {
        this.dispose();
    }

    protected override open(): void {
        const gen = ++this.gen;
        Promise.all([this.options.routes(), this.options.token(this.fresh())]).then(
            ([routes, t]) => {
                if (gen !== this.gen) return;
                const url = routes.at(0)?.link;
                if (url == null) {
                    this.lost(null);
                    return;
                }
                const renewal: TokenSource = () => this.options.token();
                const link: Link = new Link(this.openSocket, url, t.token, renewal, {
                    welcome: () => "none",
                    ready: () => link.msg({op: "hosted"}),
                    map: (m) => {
                        if (m.kind === "event" && (m.e === "hosted" || m.e === "botStatus") && this.link === link)
                            this.listen(m.d, m.e);
                    },
                    rejected: () => {
                        if (this.link === link) this.rejected(link.upAt);
                    },
                    lost: () => {
                        if (this.link === link) this.lost(link.upAt);
                    },
                    renewFailed: (e) => {
                        if (this.link === link) this.failed(e);
                    },
                });
                this.link = link;
            },
            (e: unknown) => {
                if (gen === this.gen) this.failed(e);
            },
        );
    }

    protected override shut(): void {
        this.gen++;
        this.link?.close();
        this.link = null;
    }

    protected override stopped(): void {
        // The bots shown stay until the link opened again sends them.
    }

    private failed(e: unknown): void {
        if (e instanceof TokenRefused) this.dispose();
        else this.lost(null);
    }
}

/** The page's login's watch of its hosted bots of realm `realm` ({@link watchHosted}), on the login's own token. */
export function watchHostedOnSite(
    realm: string,
    listen: (data: unknown, event: "hosted" | "botStatus") => void,
): () => void {
    return watchHosted(
        {
            routes: async () => (await worldRoutes()).filter((r) => r.realm === realm),
            token: (fresh) => fetchMapToken(realm, undefined, fresh),
        },
        listen,
    );
}

/** A staff page's follow of `name` of realm `realm`, its token asked with the follow named each time. */
export function followOnSite(realm: string, name: string, listen: (state: FollowState) => void): () => void {
    return followCharacter(
        name,
        {
            routes: async () => (await worldRoutes()).filter((r) => r.realm === realm),
            token: (fresh) => fetchMapToken(realm, name, fresh),
        },
        listen,
    );
}

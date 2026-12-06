import type {LiveFeed, LiveFeedHandler, LiveTransport} from "@livemap";

/** The page's socket: opening, open (its `session` heard), dropped and to open again, or parked while out of sight. */
export type LiveStatus = "connecting" | "live" | "error" | "idle";

/** Why the service ended a subscription for good: an HTTP status (`403` not allowed, `404` none, …) and its words. */
export interface LiveError {
    code: number;
    msg: string;
}

/** What one subscription hears, in the order it arrived. */
export interface TopicHandler {
    /** The subscription starts, the first time or again: what it held is stale, and its first frames follow. */
    opened(): void;
    /** One of its text frames. */
    event(e: string, d: unknown): void;
    /** A binary frame, for the one subscription of a socket that takes them (the map's). */
    binary?(frame: ArrayBuffer): void;
    /** It stopped: `dropped`, to start again by itself, or `parked` with the page out of sight. */
    closed(why: "dropped" | "parked"): void;
    /** The service refused it, or it failed: it does not start again. */
    refused(error: LiveError): void;
}

/** The page's handle on one subscription. */
export interface Subscription {
    /** A message for it (the map's `world`, `inspect`, `peek`): sent while it is open, dropped otherwise. */
    send(d: object): void;
    /** Ends it and, after the wait a dropped one waits, starts it again from its first frame. */
    restart(): void;
    /** Ends it for good. */
    close(): void;
}

/**
 * Subscriptions the service ends to be made again (`429` too many for now, `503` to start afresh). A binary topic (the
 * map, anyone's) is made again whatever ended it.
 */
const AGAIN = new Set([429, 503]);
const AGAIN_MIN_MS = 1_000;
const AGAIN_MAX_MS = 16_000;

interface Sub {
    topic: string;
    args: () => object;
    handler: TopicHandler;
    binary: boolean;
    /** Its id on the socket now; null while it is not subscribed there. */
    id: number | null;
    /** Whether a frame of it has come since it was subscribed: binary frames before belong to an earlier one. */
    armed: boolean;
    waitMs: number;
    timer: ReturnType<typeof setTimeout> | undefined;
    done: boolean;
}

/**
 * Every subscription of a page over its one socket (docs/page-socket.md): each is subscribed as the socket opens and
 * again after each reopen, under an id of its own each time, and its tagged frames (`{s, e, d}`) are handed to it. The
 * socket's own frames name the login the page is served as (`session`) and the pages' builds (`build`).
 */
export class PageFeed {
    private readonly subs = new Set<Sub>();
    private readonly byId = new Map<number, Sub>();
    private readonly listeners = new Set<() => void>();
    private nextId = 1;
    private open = false;
    private feed: LiveFeed | null = null;
    private readonly transport: LiveTransport;
    private readonly onBuild: (versions: Readonly<Record<string, string>>) => void;
    private readonly handler: LiveFeedHandler;
    status: LiveStatus = "connecting";
    /** The `session` frame's login, null before the first. */
    session: unknown = null;

    /** Its socket is opened by {@link start}. @param onBuild hears each `build` frame's versions, by page */
    constructor(transport: LiveTransport, onBuild: (versions: Readonly<Record<string, string>>) => void) {
        this.transport = transport;
        this.onBuild = onBuild;
        this.handler = {
            opened: () => {
                this.open = true;
                this.byId.clear();
                this.set("connecting");
                // A transport may open as it is made, before start() holds it: start() subscribes them then.
                if (this.feed) for (const s of this.subs) this.subscribe(s);
            },
            event: (e, d, frame) => this.heard(e, d, frame),
            binary: (frame) => {
                for (const s of this.subs) {
                    if (s.binary && s.armed && s.id != null) s.handler.binary?.(frame);
                }
            },
            closed: (why) => {
                this.open = false;
                this.byId.clear();
                for (const s of this.subs) {
                    if (s.id == null) continue;
                    s.id = null;
                    s.handler.closed(why);
                }
                this.set(why === "parked" ? "idle" : "error");
            },
        };
    }

    /** Opens the socket, when it is not. */
    start(): void {
        if (this.feed) return;
        this.feed = this.transport(() => ({}), this.handler);
        if (this.open) for (const s of this.subs) if (s.id == null) this.subscribe(s);
    }

    /** Has `listener` hear each change of {@link status} or {@link session}; returns what stops it. */
    watch = (listener: () => void): (() => void) => {
        this.listeners.add(listener);
        return () => this.listeners.delete(listener);
    };

    /**
     * Subscribes `topic` with what `args` gives at each subscribing. A `binary` topic is handed the socket's binary
     * frames; a socket holds one.
     */
    add(topic: string, args: () => object, handler: TopicHandler, binary = false): Subscription {
        const s: Sub = {
            topic,
            args,
            handler,
            binary,
            id: null,
            armed: false,
            waitMs: AGAIN_MIN_MS,
            timer: undefined,
            done: false,
        };
        this.subs.add(s);
        if (this.open) this.subscribe(s);
        return {
            send: (d) => {
                if (s.id != null) this.feed?.send({op: "msg", id: s.id, d});
            },
            restart: () => {
                if (s.done || s.id == null) return;
                this.drop(s);
                s.handler.closed("dropped");
                this.again(s);
            },
            close: () => {
                if (s.done) return;
                s.done = true;
                clearTimeout(s.timer);
                this.drop(s);
                this.subs.delete(s);
            },
        };
    }

    /** Closes the socket; the subscriptions are kept, to be subscribed again at the next {@link start}. */
    stop(): void {
        const feed = this.feed;
        if (feed == null) return;
        this.feed = null;
        for (const s of this.subs) {
            clearTimeout(s.timer);
            s.timer = undefined;
        }
        this.handler.closed("parked");
        feed.close();
    }

    private subscribe(s: Sub): void {
        clearTimeout(s.timer);
        s.timer = undefined;
        const id = this.nextId++;
        s.id = id;
        s.armed = false;
        this.byId.set(id, s);
        s.handler.opened();
        this.feed?.send({op: "sub", id, topic: s.topic, args: s.args()});
    }

    /** Unsubscribes `s` on the socket, its frames still on their way dropped. */
    private drop(s: Sub): void {
        if (s.id == null) return;
        this.byId.delete(s.id);
        this.feed?.send({op: "unsub", id: s.id});
        s.id = null;
    }

    /** Subscribes `s` again after its wait, which doubles each time until a frame of it comes. */
    private again(s: Sub): void {
        const wait = s.waitMs * (0.75 + Math.random() * 0.5);
        s.waitMs = Math.min(s.waitMs * 2, AGAIN_MAX_MS);
        s.timer = setTimeout(() => {
            s.timer = undefined;
            if (!s.done && this.open && s.id == null) this.subscribe(s);
        }, wait);
    }

    private heard(e: string, d: unknown, frame: Readonly<Record<string, unknown>>): void {
        const tag = frame.s;
        if (typeof tag === "number") {
            const s = this.byId.get(tag);
            if (!s) return;
            if (e === "err") {
                const err = d as LiveError;
                this.byId.delete(tag);
                s.id = null;
                if (AGAIN.has(err.code) || s.binary) {
                    s.handler.closed("dropped");
                    this.again(s);
                } else {
                    s.done = true;
                    this.subs.delete(s);
                    s.handler.refused(err);
                }
                return;
            }
            s.armed = true;
            s.waitMs = AGAIN_MIN_MS;
            s.handler.event(e, d);
            return;
        }
        if (e === "session") {
            this.session = d;
            this.set("live");
        } else if (e === "build" && d != null && typeof d === "object") {
            this.onBuild(d as Record<string, string>);
        }
    }

    private set(status: LiveStatus): void {
        if (status === this.status && status !== "live") return;
        this.status = status;
        for (const l of this.listeners) l();
    }
}

/** The map's feed as a subscription of `feed`'s, topic `map`: its world the map's args name, as a number. */
export function mapTransport(feed: PageFeed): LiveTransport {
    return (args, handler) =>
        feed.add(
            "map",
            () => {
                const world = Number(args().world);
                return Number.isInteger(world) && world > 0 ? {world} : {};
            },
            {
                opened: () => handler.opened(),
                event: (e, d) => handler.event(e, d, {e, d}),
                binary: (frame) => handler.binary(frame),
                closed: (why) => handler.closed(why),
                // Never: a binary topic is made again whatever ended it.
                refused: () => undefined,
            },
            true,
        );
}

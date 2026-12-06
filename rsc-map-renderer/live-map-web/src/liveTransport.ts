/** What the map hears of its feed, in the order it arrived. */
export interface LiveFeedHandler {
    /**
     * A feed began: the first, or a new one after the host reconnected or restarted it. What the map held of the one
     * before is stale; its seed follows.
     */
    opened(): void;
    /** A text event of the feed, parsed: `{e, d}`, and the whole frame, for a host whose frames carry more. */
    event(e: string, d: unknown, frame: Readonly<Record<string, unknown>>): void;
    /** A binary world frame of the feed. */
    binary(frame: ArrayBuffer): void;
    /** The feed stopped: `dropped` (the host opens it again) or `parked` (the page is out of sight). */
    closed(why: "dropped" | "parked"): void;
}

/** The map's handle on its feed. */
export interface LiveFeed {
    /**
     * An op for the feed (`world`, `inspect`, `peek`, `watch`, topic ops): sent at once while the feed is open, held
     * while it is opening and sent as it opens, dropped while it is closed.
     */
    send(op: object): void;
    /**
     * Ends this feed and starts another from a new seed (a frame did not read): `closed`, then `opened`, follow, the
     * host waiting as it does before it reopens a dropped feed.
     */
    restart(): void;
    /** Ends the feed for good. */
    close(): void;
}

/**
 * Subscribes the map to its feed. `args` is asked at each open, the first and every reopen, so a reopened feed starts
 * on what the map shows now (the world it watches).
 */
export type LiveTransport = (args: () => Record<string, string>, handler: LiveFeedHandler) => LiveFeed;

const RETRY_MIN_MS = 1_000;
const RETRY_MAX_MS = 30_000;
// A socket open this long counts as a good one: the next drop retries from the shortest wait again. One that drops
// sooner keeps the wait growing, so a socket dropped soon after every opening cannot churn.
const STABLE_MS = 30_000;

const PARK_HIDDEN_MS = 60_000;

/**
 * A feed on a socket of the map's own at `path`, its args its query: it reconnects when the socket drops, waiting longer
 * each time a socket drops soon after opening, parks a minute after the page is hidden and at once when the page is
 * frozen or put in the back-forward cache, and opens again when the page is seen.
 */
export function webSocketTransport(path = "/api/ws"): LiveTransport {
    return (args, handler) => {
        let ws: WebSocket | null = null;
        let pending: string[] = [];
        let disposed = false;
        let retryTimer: number | undefined;
        let retryMs = RETRY_MIN_MS;
        let parked = false;
        let parkTimer: number | undefined;
        // Frozen by the browser (a phone asleep, a tab discarded) or put in the back-forward cache.
        let frozen = false;

        const drop = (why: "dropped" | "parked") => {
            const was = ws;
            ws = null;
            pending = [];
            if (was) {
                was.onopen = null;
                was.onmessage = null;
                was.onclose = null;
                was.close();
            }
            handler.closed(why);
        };

        const connect = () => {
            if (disposed || parked) return;
            const proto = location.protocol === "https:" ? "wss:" : "ws:";
            const query = new URLSearchParams(args()).toString();
            const socket = new WebSocket(`${proto}//${location.host}${path}${query ? `?${query}` : ""}`);
            socket.binaryType = "arraybuffer";
            let openedAt: number | null = null;
            ws = socket;
            handler.opened();
            socket.onopen = () => {
                if (ws !== socket) return;
                openedAt = performance.now();
                for (const m of pending) socket.send(m);
                pending = [];
            };
            socket.onmessage = (ev: MessageEvent<string | ArrayBuffer>) => {
                if (ws !== socket) return;
                if (ev.data instanceof ArrayBuffer) {
                    handler.binary(ev.data);
                    return;
                }
                let msg: {e: string; d: unknown} & Record<string, unknown>;
                try {
                    msg = JSON.parse(ev.data) as {e: string; d: unknown} & Record<string, unknown>;
                } catch {
                    // A malformed payload: the next event brings a fresh one.
                    return;
                }
                handler.event(msg.e, msg.d, msg);
            };
            socket.onclose = () => {
                if (disposed || ws !== socket) return;
                ws = null;
                pending = [];
                if (openedAt != null && performance.now() - openedAt >= STABLE_MS) retryMs = RETRY_MIN_MS;
                // A tab out of sight, or a page frozen or put away, waits to be seen again before it reconnects.
                if (document.hidden || frozen) {
                    parkNow();
                    return;
                }
                handler.closed("dropped");
                retry();
            };
        };

        const retry = () => {
            if (retryTimer !== undefined) window.clearTimeout(retryTimer);
            // Spread, so the pages a restart dropped come back over a span rather than at one instant.
            retryTimer = window.setTimeout(connect, retryMs * (0.75 + Math.random() * 0.5));
            retryMs = Math.min(retryMs * 2, RETRY_MAX_MS);
        };

        const parkNow = () => {
            if (parkTimer !== undefined) window.clearTimeout(parkTimer);
            parkTimer = undefined;
            if (disposed || (parked && !ws)) return;
            parked = true;
            if (retryTimer !== undefined) window.clearTimeout(retryTimer);
            retryTimer = undefined;
            drop("parked");
        };
        const park = () => {
            parkTimer = undefined;
            if (document.hidden) parkNow();
        };
        const unpark = () => {
            if (parkTimer !== undefined) {
                window.clearTimeout(parkTimer);
                parkTimer = undefined;
            }
            if (!parked || frozen || document.hidden) return;
            parked = false;
            retryMs = RETRY_MIN_MS;
            connect();
        };
        const onVisibility = () => {
            if (document.hidden) {
                parkTimer ??= window.setTimeout(park, PARK_HIDDEN_MS);
                return;
            }
            unpark();
        };
        const onFreeze = () => {
            frozen = true;
            parkNow();
        };
        const onResume = () => {
            frozen = false;
            unpark();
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
        if (document.hidden) parkTimer = window.setTimeout(park, PARK_HIDDEN_MS);
        connect();

        return {
            send(op) {
                const msg = JSON.stringify(op);
                if (!ws) return;
                if (ws.readyState === WebSocket.OPEN) ws.send(msg);
                else if (ws.readyState === WebSocket.CONNECTING) pending.push(msg);
            },
            restart() {
                if (disposed || parked || !ws) return;
                drop("dropped");
                retry();
            },
            close() {
                if (disposed) return;
                disposed = true;
                document.removeEventListener("visibilitychange", onVisibility);
                document.removeEventListener("freeze", onFreeze);
                document.removeEventListener("resume", onResume);
                window.removeEventListener("pagehide", onPageHide);
                window.removeEventListener("pageshow", onPageShow);
                if (parkTimer !== undefined) window.clearTimeout(parkTimer);
                if (retryTimer !== undefined) window.clearTimeout(retryTimer);
                const was = ws;
                ws = null;
                pending = [];
                if (was) {
                    was.onopen = null;
                    was.onmessage = null;
                    was.onclose = null;
                    was.close();
                }
            },
        };
    };
}

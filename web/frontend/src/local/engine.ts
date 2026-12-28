import type {BotWatching, FollowState} from "../live/mapLink";
import type {BotsSource} from "../home/bots/source";
import type {HostedList} from "../home/bots/api";

/**
 * The page's link to the engine that serves it (docs/self-hosted-bots.md §5.1): the port's secret, from the address's
 * fragment as the launcher opens the page, kept for the tab; every call of the page's own origin carrying it; and the
 * engine's events on its WebSocket.
 */

const KEPT = "fastrsc.engine.secret";
/** How long after a lost link it is opened again. */
const AGAIN_MS = 1000;

/** The port's secret: the fragment's, kept for the tab and taken off the address; else the tab's; null for none. */
export function takeSecret(): string | null {
    const given = location.hash.slice(1);
    if (/^[0-9a-f]{16,128}$/.test(given)) {
        sessionStorage.setItem(KEPT, given);
        history.replaceState(history.state, "", location.pathname + location.search);
        return given;
    }
    return sessionStorage.getItem(KEPT);
}

/** Whether a path of the page's origin is a call, which carries the secret, rather than one of the page's files. */
export const isCall = (path: string): boolean =>
    path === "/api" ||
    path.startsWith("/api/") ||
    ["/bots", "/bots/run", "/bots/stop", "/scripts/copy", "/engine/stop"].includes(path);

/** `fetch` with `secret` as the bearer of each call of the page's own origin. */
export function sendingSecret(plain: typeof fetch, secret: string, origin: string): typeof fetch {
    return (input, init) => {
        const url = new URL(input instanceof Request ? input.url : String(input), origin);
        if (url.origin !== origin || !isCall(url.pathname)) return plain(input, init);
        const headers = new Headers(init?.headers ?? (input instanceof Request ? input.headers : undefined));
        headers.set("Authorization", `Bearer ${secret}`);
        return plain(input, {...init, headers});
    };
}

/** A message of the engine's WebSocket. */
interface LiveEvent {
    event: "hosted" | "bot" | "botStatus";
    data: unknown;
}

/**
 * The engine's events, `heard` each, on a link opened again a moment after it is lost; `opened` with the link each time
 * it opens. Ends when the answer is called.
 */
export function live(
    secret: string,
    heard: (e: LiveEvent) => void,
    opened: (send: (message: unknown) => void) => void = () => undefined,
): {end: () => void; send: (message: unknown) => void} {
    let socket: WebSocket | null = null;
    let ended = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const url = new URL("/api/live", location.href);
    url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
    const send = (m: unknown) => {
        if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify(m));
    };
    const open = () => {
        const s = new WebSocket(url, ["fastrsc", secret]);
        socket = s;
        s.onopen = () => opened(send);
        s.onmessage = (m) => {
            try {
                heard(JSON.parse(String(m.data)) as LiveEvent);
            } catch {
                // Not an event.
            }
        };
        s.onclose = () => {
            if (!ended) timer = setTimeout(open, AGAIN_MS);
        };
    };
    open();
    return {
        end: () => {
            ended = true;
            clearTimeout(timer);
            socket?.close();
        },
        send,
    };
}

/** The bots pages' source on the engine (home/bots/source.ts): its events on its WebSocket. */
export function engineSource(secret: string): BotsSource {
    return {
        local: true,
        watchHosted(realm, listen) {
            return live(secret, (e) => {
                if (e.event === "botStatus") listen(e.data, "botStatus");
                else if (e.event === "hosted" && e.data != null && typeof e.data === "object") {
                    const list = e.data as HostedList;
                    listen({...list, bots: list.bots.filter((b) => b.realm === realm)}, "hosted");
                }
            }).end;
        },
        watchBot(_realm, name, listen: (state: FollowState) => void, bot): BotWatching {
            listen({kind: "absent"});
            const link = live(
                secret,
                (e) => {
                    if (e.event === "bot") bot(e.data);
                },
                (send) => send({watch: name}),
            );
            return {end: link.end, askVars: () => link.send({vars: true})};
        },
    };
}

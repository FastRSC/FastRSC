import {createContext, type ReactNode, use, useEffect, useMemo, useState, useSyncExternalStore} from "react";
import {type LiveTransport, webSocketTransport} from "@livemap/liveTransport";
import {reloadForBuild} from "@livemap/pageReload";
import {type LiveError, type LiveStatus, mapTransport, PageFeed} from "./pageFeed";

const FeedContext = createContext<PageFeed | null>(null);

/**
 * The page's one socket (docs/page-socket.md), opened as the provider mounts and closed as it unmounts. `page` is the page's name among the builds the socket tells (`home`, `world`): a build of
 * another reloads the page.
 */
export function LiveProvider({page, children}: {page: "home" | "world"; children: ReactNode}) {
    const [feed] = useState(
        () =>
            new PageFeed(webSocketTransport(), (versions) => {
                const mine = versions[page];
                if (typeof mine === "string") reloadForBuild(mine);
            }),
    );
    useEffect(() => {
        feed.start();
        return () => feed.stop();
    }, [feed]);
    return <FeedContext value={feed}>{children}</FeedContext>;
}

function useFeed(): PageFeed {
    const feed = use(FeedContext);
    if (!feed) throw new Error("a live hook outside its LiveProvider");
    return feed;
}

/** The page's socket's state. */
export function useLiveStatus(): LiveStatus {
    const feed = useFeed();
    return useSyncExternalStore(feed.watch, () => feed.status);
}

/** The login the socket is served as, its `session` frame's (`/api/auth/status`'s shape); null before the first. */
export function useLiveSession(): unknown {
    const feed = useFeed();
    return useSyncExternalStore(feed.watch, () => feed.session);
}

/** The map's feed, on the page's socket. */
export function useMapTransport(): LiveTransport {
    const feed = useFeed();
    return useMemo(() => mapTransport(feed), [feed]);
}

/**
 * A record topic's records as one object, each field a record: null while it has none (before the first frame, and
 * while the topic has nothing to show); `args` null subscribes to nothing. A field a frame does not change keeps its
 * identity. `error` is the refusal that ended it, which a change of `args` starts over from.
 */
export function useLiveObject(
    topic: string,
    args: Record<string, unknown> | null,
): {data: Readonly<Record<string, unknown>> | null; error: LiveError | null} {
    const feed = useFeed();
    const key = args == null ? null : JSON.stringify(args);
    const [state, setState] = useState<{
        key: string | null;
        data: Readonly<Record<string, unknown>> | null;
        error: LiveError | null;
    }>({
        key,
        data: null,
        error: null,
    });
    useEffect(() => {
        if (key == null) return;
        const parsed = JSON.parse(key) as object;
        const records = new Map<string, unknown>();
        const show = () => setState({key, data: records.size > 0 ? Object.fromEntries(records) : null, error: null});
        const sub = feed.add(topic, () => parsed, {
            opened: () => undefined,
            event: (e, d) => {
                if (e !== "rec") return;
                const r = d as {f?: [string, unknown][]; u?: [string, unknown][]; r?: string[]};
                if (r.f) records.clear();
                for (const [k, v] of r.f ?? r.u ?? []) records.set(k, v);
                for (const k of r.r ?? []) records.delete(k);
                show();
            },
            closed: () => undefined,
            refused: (error) => setState({key, data: null, error}),
        });
        return () => sub.close();
    }, [feed, topic, key]);
    return state.key === key ? {data: state.data, error: state.error} : {data: null, error: null};
}

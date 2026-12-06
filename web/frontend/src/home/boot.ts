import {useCallback, useEffect, useRef, useState} from "react";
import {ApiError, fetchMe, fetchSite, type Activity, type Me, type RealmShot, type SiteFacts, type World} from "./api";

/**
 * What the page was sent with ({@code <script id="boot">}, the website's SiteBoot): who is signed in, the site's facts,
 * the worlds, the realms in figures and each realm's card's shot by its key.
 */
interface Boot {
    me: Me | null;
    site: SiteFacts;
    worlds?: World[];
    activity?: Activity;
    realmPlayers?: Record<string, RealmShot>;
}

let read: Boot | null | undefined;

/** The page's boot facts, read once; null for a page sent without them. */
export function boot(): Boot | null {
    if (read === undefined) {
        try {
            const text = document.getElementById("boot")?.textContent;
            read = text ? (JSON.parse(text) as Boot) : null;
        } catch {
            read = null;
        }
    }
    return read;
}

/**
 * Who is signed in: from the page's boot facts at first, so the first paint is right; asked of `/api/me` without them,
 * on `reload`, and every `everyMs` while given, someone is signed in and the page is shown (at once when it is shown
 * again). `signedOut` once known that no one is; `settling` while an answer `reload` asked for is still to come. An
 * answer to an older request never replaces a newer one's.
 */
export function useMe(everyMs: number | null = null): {
    data: Me | null;
    signedOut: boolean;
    settling: boolean;
    reload: () => void;
} {
    const b = boot();
    const [state, setState] = useState<{data: Me | null; signedOut: boolean; answered: number; seq: number}>(() =>
        b
            ? {data: b.me, signedOut: b.me == null, answered: 0, seq: 0}
            : {data: null, signedOut: false, answered: 0, seq: 0},
    );
    const [asked, setAsked] = useState(b ? 0 : 1);
    const sentRef = useRef(0);
    const ask = useCallback((reloaded: number) => {
        const n = ++sentRef.current;
        let alive = true;
        fetchMe().then(
            (data) =>
                alive &&
                setState((s) =>
                    n < s.seq
                        ? {...s, answered: Math.max(s.answered, reloaded)}
                        : {data, signedOut: false, answered: Math.max(s.answered, reloaded), seq: n},
                ),
            (e: unknown) => {
                if (!alive) return;
                setState((s) =>
                    e instanceof ApiError && e.status === 401 && n >= s.seq
                        ? {data: null, signedOut: true, answered: Math.max(s.answered, reloaded), seq: n}
                        : {...s, answered: Math.max(s.answered, reloaded)},
                );
            },
        );
        return () => {
            alive = false;
        };
    }, []);
    useEffect(() => {
        if (asked === 0) return;
        return ask(asked);
    }, [asked, ask]);
    const signedIn = state.data != null;
    useEffect(() => {
        if (everyMs == null || !signedIn) return;
        let timer: ReturnType<typeof setTimeout> | undefined;
        let stop: (() => void) | undefined;
        const tick = () => {
            clearTimeout(timer);
            if (document.visibilityState === "hidden") return;
            stop = ask(0);
            timer = setTimeout(tick, everyMs);
        };
        timer = setTimeout(tick, everyMs);
        document.addEventListener("visibilitychange", tick);
        return () => {
            clearTimeout(timer);
            stop?.();
            document.removeEventListener("visibilitychange", tick);
        };
    }, [everyMs, signedIn, ask]);
    const reload = useCallback(() => setAsked((n) => n + 1), []);
    return {data: state.data, signedOut: state.signedOut, settling: state.answered < asked, reload};
}

let siteAsked: Promise<SiteFacts> | null = null;

/** The site's facts (`/api/site`): the page's boot facts, else asked once for the page. Null until known. */
export function useSite(): SiteFacts | null {
    const b = boot();
    const [site, setSite] = useState<SiteFacts | null>(b?.site ?? null);
    useEffect(() => {
        if (site) return;
        let alive = true;
        siteAsked ??= fetchSite();
        siteAsked.then(
            (s) => alive && setSite(s),
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, [site]);
    return site;
}

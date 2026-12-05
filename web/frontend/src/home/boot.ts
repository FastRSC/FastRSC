import {useCallback, useEffect, useState} from "react";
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
 * Who is signed in: from the page's boot facts at first, so the first paint is right; asked of `/api/me` only without
 * them and on `reload`. `signedOut` once known that no one is; `settling` while an answer asked for is still to come.
 */
export function useMe(): {data: Me | null; signedOut: boolean; settling: boolean; reload: () => void} {
    const b = boot();
    const [state, setState] = useState<{data: Me | null; signedOut: boolean; answered: number}>(() =>
        b ? {data: b.me, signedOut: b.me == null, answered: 0} : {data: null, signedOut: false, answered: 0},
    );
    const [asked, setAsked] = useState(b ? 0 : 1);
    useEffect(() => {
        if (asked === 0) return;
        let alive = true;
        fetchMe().then(
            (data) => alive && setState({data, signedOut: false, answered: asked}),
            (e: unknown) => {
                if (!alive) return;
                if (e instanceof ApiError && e.status === 401) setState({data: null, signedOut: true, answered: asked});
                else setState((s) => ({...s, answered: asked}));
            },
        );
        return () => {
            alive = false;
        };
    }, [asked]);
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

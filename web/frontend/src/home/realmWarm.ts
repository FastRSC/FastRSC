import {type RefObject, useEffect, useState, useSyncExternalStore} from "react";
import {fetchFloors, fetchRealmShots, type Floors, type RealmShot} from "./api";
import {boot} from "./boot";

/**
 * A realm card's requests, made by the card rather than its map, whose code is loaded apart (`RealmView`, with
 * Leaflet): its floors, asked as the card is drawn and kept, and its shot.
 */
const floorsCache = new Map<string, Promise<Floors>>();

/**
 * How often a card on screen asks for its shot: about the map's own live rate, a tick or two. The website makes one
 * answer a tick for every viewer.
 */
const SHOT_EVERY_MS = 1000;

export function floorsOf(root: string): Promise<Floors> {
    let p = floorsCache.get(root);
    if (!p) {
        p = fetchFloors(root);
        floorsCache.set(root, p);
        p.catch(() => floorsCache.delete(root));
    }
    return p;
}

/** Asks for the card's floors now, once per page. */
export function warmRealm(root: string): void {
    void floorsOf(root).catch(() => undefined);
}

/** Whether `ref`'s element is on screen: true until known otherwise. */
export function useOnScreen(ref: RefObject<HTMLElement | null>): boolean {
    const [on, setOn] = useState(true);
    useEffect(() => {
        const el = ref.current;
        if (!el || typeof IntersectionObserver !== "function") return;
        const seen = new IntersectionObserver((e) => setOn(e.some((x) => x.isIntersecting)));
        seen.observe(el);
        return () => seen.disconnect();
    }, [ref]);
    return on;
}

/** How long a shot's request is given before it is dropped: the next ones are asked meanwhile. */
const SHOT_GIVE_UP_MS = 4000;

/**
 * Every realm's shot, one poll for the page: asked every {@link SHOT_EVERY_MS} while some card that wants it is on screen
 * and the tab is shown, and not at all otherwise. A slow answer holds none of the next requests up, and one that comes
 * after a later request's is dropped. The page's boot facts' until the first answer; an error keeps the last answer.
 */
let shots: Record<string, RealmShot> | null | undefined;
const listeners = new Set<() => void>();
let wanted = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let asked = 0;
let answered = 0;

function ask(): void {
    clearTimeout(timer);
    if (wanted === 0 || document.visibilityState === "hidden") return;
    const n = ++asked;
    // Not the browser's cache, which would make each request wait for the one still loading the same address.
    fetchRealmShots({cache: "no-store", signal: AbortSignal.timeout(SHOT_GIVE_UP_MS)}).then(
        (value) => {
            if (n < answered) return;
            answered = n;
            shots = value;
            listeners.forEach((l) => l());
        },
        () => undefined,
    );
    timer = setTimeout(ask, SHOT_EVERY_MS);
}

function want(): () => void {
    wanted++;
    if (wanted === 1) {
        document.addEventListener("visibilitychange", ask);
        ask();
    }
    return () => {
        wanted--;
        if (wanted === 0) {
            clearTimeout(timer);
            document.removeEventListener("visibilitychange", ask);
        }
    };
}

function subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => listeners.delete(listener);
}

function current(): Record<string, RealmShot> | null {
    shots ??= boot()?.realmPlayers ?? null;
    return shots;
}

/** `realm`'s shot from the page's one poll, which runs while `on` (its card on screen) for any card; null until known. */
export function useRealmShot(realm: string, on: boolean): RealmShot | null {
    const all = useSyncExternalStore(subscribe, current);
    useEffect(() => (on && realm !== "" ? want() : undefined), [on, realm]);
    return all && Object.hasOwn(all, realm) ? all[realm] : null;
}

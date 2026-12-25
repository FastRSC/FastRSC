import {useSyncExternalStore} from "react";
import {sameLogin} from "./world/loginState.ts";
import {type StaffStatus, statusOf} from "./world/worldApi.ts";
import {isViewAsTab} from "./viewAs.ts";

/**
 * What a page knows of the website while it is open: the login it is served as and whether a newer build of it is
 * served. Both start from the page's boot block (`<script id="boot">`, the website's SiteBoot) and are corrected by
 * the answers to the page's own API calls ({@link noteAnswer}).
 */

/** The answers' header naming the build the website serves now (`PageBuild`). */
export const BUILD_HEADER = "Fastrsc-Build";

let bootRead: Record<string, unknown> | null | undefined;

/**
 * The page's boot block, read once; null for a page sent without one. A View as tab's leaves out the login and `me`,
 * which are the cookie's: the tab asks for its own.
 */
export function bootBlock(): Record<string, unknown> | null {
    if (bootRead === undefined) {
        try {
            const text = document.getElementById("boot")?.textContent;
            bootRead = text ? (JSON.parse(text) as Record<string, unknown>) : null;
        } catch {
            bootRead = null;
        }
        if (bootRead != null && isViewAsTab()) {
            const rest = {...bootRead};
            delete rest.session;
            delete rest.me;
            bootRead = rest;
        }
    }
    return bootRead;
}

/**
 * The URL of `path` at the game process, which serves the worlds live (the world list, the realms' cards): on the origin
 * the page's boot facts name (`game`), else on the page's own.
 */
export function gameUrl(path: string): string {
    const g = bootBlock()?.game;
    return typeof g === "string" && g !== "" ? g + path : path;
}

/** A build as the website names it, `<digest> <started>`: `started` when the website serving it started, epoch ms. */
function parseBuild(b: string | null | undefined): {id: string; started: number} | null {
    const m = /^(\S+) (\d+)$/.exec(b ?? "");
    return m ? {id: m[1], started: Number(m[2])} : null;
}

/**
 * Whether `served`, the build an answer names, is newer than `own`, the page's: another build, of a website started
 * after the page's. A shared cache may still hand out an answer of the build before; it is not newer.
 */
export function newerBuild(own: string | null | undefined, served: string | null | undefined): boolean {
    const o = parseBuild(own);
    const s = parseBuild(served);
    return o != null && s != null && s.id !== o.id && s.started > o.started;
}

interface State {
    /** Null while unknown: a page sent without a boot block, until it asks. */
    session: StaffStatus | null;
    /** Each refresh of the session asked by an answer: pages that hold more of the login read it again. */
    checks: number;
    outdated: boolean;
}

let state: State | null = null;
const listeners = new Set<() => void>();

function current(): State {
    if (state == null) {
        const s = bootBlock()?.session;
        state = {
            session: s != null && typeof s === "object" ? statusOf(s as Parameters<typeof statusOf>[0]) : null,
            checks: 0,
            outdated: false,
        };
    }
    return state;
}

function set(next: State): void {
    state = next;
    for (const l of listeners) l();
}

function subscribe(l: () => void): () => void {
    listeners.add(l);
    return () => listeners.delete(l);
}

/** The login the page is served as; null while unknown. */
export function pageSession(): StaffStatus | null {
    return current().session;
}

/** {@link pageSession}, kept in step. */
export function usePageSession(): StaffStatus | null {
    return useSyncExternalStore(subscribe, () => current().session);
}

/** Each refresh of the session an answer asked for, counted: a page that holds more of the login reads it again. */
export function useSessionChecks(): number {
    return useSyncExternalStore(subscribe, () => current().checks);
}

/** Whether an answer named a newer build than the page's. */
export function useOutdated(): boolean {
    return useSyncExternalStore(subscribe, () => current().outdated);
}

/** The page's login is `next` from now on; the same login keeps its object, so nothing that depends on it changes. */
export function setPageSession(next: StaffStatus): void {
    const s = current();
    if (s.session != null && sameLogin(s.session, next)) return;
    set({...s, session: next});
}

// While the login cannot be checked, an answer asks again at most this often.
const UNCHECKED_EVERY_MS = 15_000;
let refreshing: Promise<void> | null = null;
let uncheckedAskedAt = -Infinity;

/**
 * Weighs an answer of the website's: a newer build marks the page outdated; a 401 or 403 to a page logged in has it
 * ask who it is again, and count a check; any answer while its login could not be checked has it ask, now and then.
 */
export function noteAnswer(r: Response): void {
    noteBuild(r);
    const session = current().session;
    if ((r.status === 401 || r.status === 403) && session?.authed !== false) {
        void refreshSession(true);
    } else if (session?.unchecked === true && Date.now() - uncheckedAskedAt >= UNCHECKED_EVERY_MS) {
        uncheckedAskedAt = Date.now();
        void refreshSession(false);
    }
}

function noteBuild(r: Response): void {
    const s = current();
    if (!s.outdated && newerBuild(bootBlock()?.build as string | undefined, r.headers.get(BUILD_HEADER))) {
        set({...s, outdated: true});
    }
}

/**
 * Asks the website who the page is logged in as (`/api/auth/status`), one ask at a time; a check is counted when the
 * login changed, or for `refused`, an answer that refused the page.
 */
export function refreshSession(refused: boolean): Promise<void> {
    if (refreshing) return refreshing;
    const asked = askSession(refused);
    refreshing = asked;
    void asked.finally(() => {
        if (refreshing === asked) refreshing = null;
    });
    return asked;
}

async function askSession(refused: boolean): Promise<void> {
    const before = current().session;
    try {
        const r = await fetch("/api/auth/status", {headers: {Accept: "application/json"}});
        noteBuild(r);
        if (r.ok) setPageSession(statusOf((await r.json()) as Parameters<typeof statusOf>[0]));
    } catch {
        // No answer: the page stays as it is.
    }
    const s = current();
    if (refused || s.session !== before) set({...s, checks: s.checks + 1});
}

/** Forgets what the page knows, and takes `boot` as its boot block: for tests. */
export function resetPageState(boot: Record<string, unknown> | null): void {
    bootRead = boot;
    state = null;
    refreshing = null;
    uncheckedAskedAt = -Infinity;
}

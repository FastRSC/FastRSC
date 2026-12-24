import {useEffect, useSyncExternalStore, type MouseEvent} from "react";

/**
 * The page's routes, as the website serves them (fastrsc.web.Home.ROUTES, the staff pages among them, the browser client's
 * page, fastrsc.web.SiteBoot.CLIENT, and the launcher's and runners' sign-in, SiteBoot.LINK): the location's path, moved by the history API
 * without a reload.
 */
export type Route =
    | {page: "home"}
    | {page: "worlds"; realm: string}
    | {page: "lastWorlds"}
    | {page: "play"; world: number}
    | {page: "client"}
    | {page: "characters"; realm: string | null; name: string | null}
    | {page: "account"}
    | {page: "login"}
    | {page: "hiscores"; realm: string | null}
    | {page: "player"; realm: string; name: string}
    | {page: "auctions"; realm: string | null}
    | {page: "news"}
    | {page: "welcome"}
    | {page: "link"}
    | {page: "info"; path: "/faq" | "/rules"}
    | {page: "bots"; realm: string | null}
    | {page: "bot"; realm: string; name: string}
    | {page: "memory"; realm: string | null}
    | {page: "staff"; staff: StaffRoute};

/**
 * A staff page: a player by an account's name or its user's handle, a character by its realm and name, a realm's characters (`/staff` too, whose address
 * the page moves to `/staff/characters`), the logins, the staff rows, the IP bans and mutes.
 */
export type StaffRoute =
    | {view: "player"; account: string}
    | {view: "user"; user: string}
    | {view: "character"; realm: string; name: string}
    | {view: "characters"}
    | {view: "logins"}
    | {view: "audit"}
    | {view: "ips"};

function parseStaff(rest: string): StaffRoute | null {
    if (rest === "" || rest === "/" || rest === "/characters" || rest === "/characters/") return {view: "characters"};
    if (rest === "/logins" || rest === "/logins/") return {view: "logins"};
    if (rest === "/audit" || rest === "/audit/") return {view: "audit"};
    if (rest === "/ips" || rest === "/ips/") return {view: "ips"};
    const c = /^\/c\/([^/]+)\/([^/]+)\/?$/.exec(rest);
    if (c) return {view: "character", realm: decodeURIComponent(c[1]), name: decodeURIComponent(c[2])};
    const m = /^\/(p|u)\/([^/]+)\/?$/.exec(rest);
    if (!m) return null;
    if (m[1] === "p") return {view: "player", account: decodeURIComponent(m[2])};
    return /^[0-9a-z]+$/.test(m[2]) ? {view: "user", user: m[2]} : null;
}

export function parse(path: string): Route {
    if (path === "/faq" || path === "/rules") return {page: "info", path};
    if (path === "/play/web" || path === "/play/web/") return {page: "client"};
    if (path === "/staff" || path.startsWith("/staff/")) {
        const staff = parseStaff(path.slice("/staff".length));
        return staff ? {page: "staff", staff} : {page: "home"};
    }
    if (path === "/link") return {page: "link"};
    if (path === "/bots" || path === "/bots/") return {page: "bots", realm: null};
    const memory = /^\/bots\/memory(?:\/([^/]+))?\/?$/.exec(path);
    if (memory) return {page: "memory", realm: memory[1] ? decodeURIComponent(memory[1]) : null};
    const botsOf = /^\/bots\/([^/]+)\/?$/.exec(path);
    if (botsOf) return {page: "bots", realm: decodeURIComponent(botsOf[1])};
    const bot = /^\/bots\/([^/]+)\/([^/]+)\/?$/.exec(path);
    if (bot) return {page: "bot", realm: decodeURIComponent(bot[1]), name: decodeURIComponent(bot[2])};
    const named = /^\/characters\/([^/]+)\/([^/]+)\/?$/.exec(path);
    if (named) return {page: "characters", realm: decodeURIComponent(named[1]), name: decodeURIComponent(named[2])};
    const player = /^\/hiscores\/([^/]+)\/([^/]+)\/?$/.exec(path);
    if (player) return {page: "player", realm: decodeURIComponent(player[1]), name: decodeURIComponent(player[2])};
    const m = /^\/(worlds|play|characters|account|login|hiscores|auctions|news|welcome)(?:\/([^/]+))?\/?$/.exec(path);
    if (!m) return {page: "home"};
    const [, page, arg] = m;
    if (page === "worlds") return arg ? {page: "worlds", realm: decodeURIComponent(arg)} : {page: "lastWorlds"};
    if (page === "play" && arg && /^\d+$/.test(arg)) return {page: "play", world: Number(arg)};
    if (page === "characters") return {page: "characters", realm: null, name: null};
    if (page === "account" && !arg) return {page: "account"};
    if (page === "login" && !arg) return {page: "login"};
    if (page === "hiscores") return {page: "hiscores", realm: arg ? decodeURIComponent(arg) : null};
    if (page === "auctions") return {page: "auctions", realm: arg ? decodeURIComponent(arg) : null};
    if (page === "news" && !arg) return {page: "news"};
    if (page === "welcome" && !arg) return {page: "welcome"};
    return {page: "home"};
}

const listeners = new Set<() => void>();

function subscribe(changed: () => void): () => void {
    listeners.add(changed);
    addEventListener("popstate", changed);
    return () => {
        listeners.delete(changed);
        removeEventListener("popstate", changed);
    };
}

/** The path and query now. */
export function useLocation(): string {
    return useSyncExternalStore(subscribe, () => location.pathname + location.search);
}

/** The pages' holds: each asks before the address moves to another page. */
const holds = new Set<{question: string}>();

/** Whether every hold lets the page go, each asked in turn. */
function mayLeave(): boolean {
    for (const h of holds) if (!confirm(h.question)) return false;
    return true;
}

/** The path the page shows, to put back where a hold keeps the page through the browser's back or forward. */
let shownPath = typeof location === "undefined" ? "" : location.pathname + location.search + location.hash;

if (typeof window !== "undefined") {
    // First of the popstate listeners, so the routes read the path put back.
    addEventListener("popstate", () => {
        const at = location.pathname + location.search + location.hash;
        if (new URL(shownPath, location.href).pathname === location.pathname || mayLeave()) {
            shownPath = at;
            return;
        }
        history.pushState(null, "", shownPath);
    });
}

/**
 * While `question` is given, leaving the page asks it first: a link or the browser's back or forward to another page,
 * and a reload or a close (the browser's own question).
 */
export function useHoldPage(question: string | null): void {
    useEffect(() => {
        if (question == null) return;
        const h = {question};
        holds.add(h);
        const unload = (e: BeforeUnloadEvent) => e.preventDefault();
        window.addEventListener("beforeunload", unload);
        return () => {
            holds.delete(h);
            window.removeEventListener("beforeunload", unload);
        };
    }, [question]);
}

export function navigate(to: string, replace = false): void {
    if (to === location.pathname + location.search + location.hash) return;
    if (new URL(to, location.href).pathname !== location.pathname && !mayLeave()) return;
    shownPath = to;
    if (replace) history.replaceState(null, "", to);
    else history.pushState(null, "", to);
    for (const l of listeners) l();
    showHash();
}

/** The element the address's `#` names, scrolled to once the page has drawn it (a route's content comes a frame late). */
export function showHash(): void {
    const id = location.hash.slice(1);
    if (id === "") return;
    requestAnimationFrame(() =>
        requestAnimationFrame(() => document.getElementById(id)?.scrollIntoView({block: "start"})),
    );
}

/** Whether a link's click is a plain one: not one asking for a new tab or window, nor one already handled. */
export const plainClick = (e: MouseEvent<HTMLAnchorElement>): boolean =>
    !(e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey);

/** A link's click as a route change, unless the click asks for a new tab or window. */
export function follow(e: MouseEvent<HTMLAnchorElement>): void {
    if (!plainClick(e)) return;
    const href = e.currentTarget.getAttribute("href");
    if (!href?.startsWith("/") || href.startsWith("/map") || href.startsWith("/api") || href.startsWith("/play/web")) {
        return;
    }
    e.preventDefault();
    navigate(href);
}

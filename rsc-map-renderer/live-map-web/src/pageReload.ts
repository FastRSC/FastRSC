/**
 * The page's one way to reload itself: on a service serving another build of the page than this one, and when the
 * service's 3D assets catch up with what this build needs. Each reason reloads the tab at most once, so nothing in
 * front of the service still handing out an old page or old assets can loop it. The page writes where the user is to
 * its URL first, so the reload lands there, and waits until it is in sight and nobody is typing in a field.
 */

/** Dispatched on `window` just before a reload: whatever keeps state in the URL writes it now. */
export const FLUSH_URL_EVENT = "map:flush-url";

const TRIED_KEY = "map:reloaded-for";
// Beside session storage, which a browser may refuse, the tab's name: it too lasts across the tab's reloads.
const NAME_MARK = "map-reloaded-for:";

/** The build of this page: its entry script's file name, as the bundler names it by content; null in a dev build. */
export function pageBuild(doc: Pick<Document, "querySelector"> = document): string | null {
    const s = doc.querySelector<HTMLScriptElement>('script[type="module"][src*="assets/"]');
    const m = s ? /assets\/([^/?#]+\.js)/.exec(s.src || (s.getAttribute("src") ?? "")) : null;
    return m ? m[1] : null;
}

/**
 * The version of everything a page loads as it opens: its build and the roots of the realms' bakes it was given,
 * sorted, joined by spaces, as the service writes the one it serves; null in a dev build, which never reloads.
 */
export function pageVersion(build: string | null, roots: readonly string[]): string | null {
    return build == null ? null : [build, ...[...roots].sort()].join(" ");
}

/**
 * Whether a page of version `own` reloads for the service's version `served`, given the reasons the tab already
 * reloaded for: only for another version than its own, a new page or a new bake alike, and only once per version, so
 * a cache in front of the service still handing out the old page cannot loop it.
 */
export function reloadsFor(served: string, own: string | null, tried: readonly string[]): boolean {
    return own != null && served !== own && !tried.includes(`build ${served}`);
}

// The reasons kept: the latest few, enough that two reasons taking turns cannot loop the tab.
const TRIED_KEPT = 8;

function storage(): Storage | null {
    try {
        return window.sessionStorage;
    } catch {
        return null;
    }
}

/** The reasons this tab reloaded for, by {@link reloadOnce}, oldest first. */
function tried(): string[] {
    const read = (v: string | null | undefined): string[] | null => {
        if (v == null) return null;
        try {
            const list: unknown = JSON.parse(v);
            return Array.isArray(list) ? list.filter((x): x is string => typeof x === "string") : null;
        } catch {
            return null;
        }
    };
    let stored: string | null = null;
    try {
        stored = storage()?.getItem(TRIED_KEY) ?? null;
    } catch {
        // Unreadable storage: the tab's name says.
    }
    // Both, as either may have missed a write the other took: storage that reads but refuses writes, say.
    const named = window.name.startsWith(NAME_MARK) ? read(window.name.slice(NAME_MARK.length)) : null;
    return [...new Set([...(read(stored) ?? []), ...(named ?? [])])];
}

function markTried(reason: string): void {
    const list = JSON.stringify([...tried(), reason].slice(-TRIED_KEPT));
    try {
        storage()?.setItem(TRIED_KEY, list);
    } catch {
        // Unwritable storage: the tab's name keeps it.
    }
    if (window.name === "" || window.name.startsWith(NAME_MARK)) window.name = NAME_MARK + list;
}

// The realms' roots the page opened with, and a version the service told before they were known.
let openedRoots: readonly string[] | null = null;
let servedEarly: string | null = null;

/** Notes the realms' roots the page opened with; a version told before them is weighed now. */
export function noteOpenedRoots(roots: readonly string[]): void {
    if (openedRoots) return;
    openedRoots = roots;
    if (servedEarly != null) reloadForBuild(servedEarly);
}

/** Reloads the page for the service's version `served`, when {@link reloadsFor} says so. */
export function reloadForBuild(served: string): void {
    if (!openedRoots) {
        servedEarly = served;
        return;
    }
    if (reloadsFor(served, pageVersion(pageBuild(), openedRoots), tried())) reloadOnce(`build ${served}`);
}

/** Reloads the page for `reason` unless this tab already reloaded for it. */
export function reloadOnce(reason: string): void {
    if (tried().includes(reason)) return;
    reloadPage(() => markTried(reason));
}

/** A field the user is typing in: a reload waits for it to lose focus. */
function typing(): Element | null {
    const a = document.activeElement;
    if (!(a instanceof HTMLElement)) return null;
    if (a.isContentEditable || a instanceof HTMLTextAreaElement) return a;
    return a instanceof HTMLInputElement && !["button", "checkbox", "radio", "range"].includes(a.type) ? a : null;
}

let pending = false;

/** Reloads the page once it is in sight and nobody types, `before` run and the URL written first. */
export function reloadPage(before?: () => void): void {
    if (pending) return;
    pending = true;
    const go = () => {
        // A tab out of sight, or a phone asleep, reloads when it is looked at again, not in the background.
        if (document.hidden) {
            const seen = () => {
                if (document.hidden) return;
                document.removeEventListener("visibilitychange", seen);
                go();
            };
            document.addEventListener("visibilitychange", seen);
            return;
        }
        // Asked again shortly, rather than on the field's blur, which a field taken out of the page never fires.
        if (typing()) {
            window.setTimeout(go, 500);
            return;
        }
        before?.();
        window.dispatchEvent(new Event(FLUSH_URL_EVENT));
        location.reload();
    };
    go();
}

/**
 * A View as tab (docs/staff-pages.md, View as): a tab an admin opened signed in as another login. Its session's token is
 * in the tab's own `sessionStorage`, and every call of the tab's to the website sends it in {@link VIEW_AS_HEADER} in
 * place of the cookie, which stays the admin's for every other tab. Once its session ends the tab keeps the key with no
 * token in it, so it stays the public's, never the cookie's, until it is closed.
 */

/** The header the website reads a tab's session from (`StaffAuth.HEADER`). */
export const VIEW_AS_HEADER = "Fastrsc-View-As";

/** The key of the tab's token in its `sessionStorage`; the browser client's frame reads it too (`play/frame.html`). */
export const VIEW_AS_KEY = "fastrsc.viewAs";

/** The tab's token: null for a tab that is no View as tab, "" for one whose session ended. */
export function viewAsToken(): string | null {
    try {
        return sessionStorage.getItem(VIEW_AS_KEY);
    } catch {
        return null;
    }
}

/** Whether this tab is a View as tab, its session live or ended. */
export function isViewAsTab(): boolean {
    return viewAsToken() !== null;
}

/** The tab's session is over: it is the public's from now on. */
export function endViewAs(): void {
    try {
        sessionStorage.setItem(VIEW_AS_KEY, "");
    } catch {
        // No storage: no View as tab either.
    }
}

/** Whether `url` is the website's own: the origin the page is served from. */
function own(url: string): boolean {
    try {
        return new URL(url, location.href).origin === location.origin;
    } catch {
        return false;
    }
}

let installed = false;

/** In a View as tab, every `fetch` of the website's own carries the tab's token. Called once, before the page's first call. */
export function installViewAs(): void {
    if (installed || typeof window === "undefined") return;
    installed = true;
    const send = window.fetch.bind(window);
    window.fetch = (input: RequestInfo | URL, init?: RequestInit) => {
        const token = viewAsToken();
        const url = input instanceof Request ? input.url : String(input);
        if (token === null || !own(url)) return send(input, init);
        const headers = new Headers(init?.headers ?? (input instanceof Request ? input.headers : undefined));
        headers.set(VIEW_AS_HEADER, token);
        return send(input, {...init, headers});
    };
}

/**
 * Makes `tab`, a tab this page opened at `about:blank` (so of this page's origin), a View as tab of `token`'s session, and
 * opens the home page in it: the token goes into that tab's `sessionStorage` alone, never into an address.
 */
export function startViewAsTab(tab: Window, token: string): void {
    tab.sessionStorage.setItem(VIEW_AS_KEY, token);
    tab.opener = null;
    tab.location.replace("/");
}

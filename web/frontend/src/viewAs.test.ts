import assert from "node:assert/strict";
import {test} from "node:test";
import {endViewAs, installViewAs, isViewAsTab, VIEW_AS_HEADER, VIEW_AS_KEY, viewAsToken} from "./viewAs.ts";

/** The globals a tab has that the fetch wrapper reads: its storage, its address, `window`, and a `fetch` that records. */
function tab(): {sent: [string, string | null][]; storage: Map<string, string>} {
    const storage = new Map<string, string>();
    const sent: [string, string | null][] = [];
    const define = (name: string, value: unknown) =>
        Object.defineProperty(globalThis, name, {value, configurable: true, writable: true});
    define("sessionStorage", {
        getItem: (k: string) => storage.get(k) ?? null,
        setItem: (k: string, v: string) => storage.set(k, v),
    });
    define("location", new URL("http://site.test/staff/logins"));
    define("window", globalThis);
    define("fetch", (input: RequestInfo | URL, init?: RequestInit) => {
        const url = input instanceof Request ? input.url : String(input);
        sent.push([url, new Headers(init?.headers).get(VIEW_AS_HEADER)]);
        return Promise.resolve(new Response("{}"));
    });
    return {sent, storage};
}

void test("a View as tab's calls to the website carry its token, an ended one's an empty one, others' none", async () => {
    const {sent, storage} = tab();
    installViewAs();
    await fetch("/api/me");
    assert.equal(isViewAsTab(), false);
    storage.set(VIEW_AS_KEY, "t".repeat(43));
    assert.equal(isViewAsTab(), true);
    await fetch("/api/auth/status", {headers: {Accept: "application/json"}});
    await fetch(new Request("http://site.test/api/map/token", {method: "POST"}));
    await fetch("https://elsewhere.test/x");
    endViewAs();
    assert.equal(viewAsToken(), "");
    assert.equal(isViewAsTab(), true, "an ended tab stays one, the public's");
    await fetch("/api/me");
    assert.deepEqual(sent, [
        ["/api/me", null],
        ["/api/auth/status", "t".repeat(43)],
        ["http://site.test/api/map/token", "t".repeat(43)],
        ["https://elsewhere.test/x", null],
        ["/api/me", ""],
    ]);
});

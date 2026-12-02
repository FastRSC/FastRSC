import assert from "node:assert/strict";
import {test} from "node:test";
import {fetchStaffStatus, staffLogin, staffLogout} from "./worldApi.ts";

// The session is the service's HttpOnly cookie, which the browser sends by itself: the page never holds a token, keeps
// nothing of a login in storage, and names no session in a URL.

interface Sent {
    url: string;
    init: RequestInit | undefined;
}

function storage(writes: string[]): Storage {
    const s: Record<string, string> = {};
    return {
        get length() {
            return Object.keys(s).length;
        },
        clear: () => writes.push("clear"),
        getItem: (k: string) => s[k] ?? null,
        key: (i: number) => Object.keys(s)[i] ?? null,
        removeItem: (k: string) => writes.push(`remove ${k}`),
        setItem: (k: string, v: string) => {
            writes.push(`set ${k}=${v}`);
            s[k] = v;
        },
    };
}

void test("logging in, asking the status and logging out keep nothing in storage and send no token", async () => {
    const sent: Sent[] = [];
    const writes: string[] = [];
    const names = ["fetch", "localStorage", "sessionStorage"] as const;
    const saved = names.map((n) => Object.getOwnPropertyDescriptor(globalThis, n));
    const fake = (url: string, init?: RequestInit) => {
        sent.push({url, init});
        const body = {authed: !url.endsWith("/logout"), username: "Kestrel", staff: true, characters: ["Kestrel"]};
        return Promise.resolve(new Response(JSON.stringify(body), {status: 200}));
    };
    const values = [fake, storage(writes), storage(writes)];
    names.forEach((n, i) =>
        Object.defineProperty(globalThis, n, {value: values[i], configurable: true, writable: true}),
    );
    try {
        assert.equal((await staffLogin("Kestrel", "hunter22")).authed, true);
        assert.equal((await fetchStaffStatus()).username, "Kestrel");
        assert.equal((await staffLogout()).authed, false);
    } finally {
        names.forEach((n, i) => {
            const d = saved[i];
            if (d) Object.defineProperty(globalThis, n, d);
            else Reflect.deleteProperty(globalThis, n);
        });
    }
    assert.deepEqual(writes, []);
    assert.deepEqual(
        sent.map((s) => s.url),
        ["/api/auth/login", "/api/auth/status", "/api/auth/logout"],
    );
    for (const s of sent) {
        assert.equal(s.init?.credentials ?? "same-origin", "same-origin", s.url);
        const headers = new Headers(s.init?.headers);
        assert.equal(headers.get("Authorization"), null, s.url);
    }
    assert.deepEqual(JSON.parse(sent[0].init?.body as string), {username: "Kestrel", password: "hunter22"});
});

import assert from "node:assert/strict";
import {test} from "node:test";
import {BUILD_HEADER, newerBuild, noteAnswer, pageSession, refreshSession, resetPageState} from "./pageState.ts";

const STAFF = {
    authed: true,
    authEnabled: true,
    username: "Kestrel",
    staff: true,
    characters: ["Kestrel"],
    unchecked: false,
};
const PUBLIC = {authed: false, authEnabled: true, username: null, staff: false, characters: [], unchecked: false};

/** Runs `body` with `fetch` answering each call with the next of `answers`, a status and body; the URLs asked. */
async function withFetch(answers: [number, unknown][], body: (calls: string[]) => Promise<void>) {
    const saved = Object.getOwnPropertyDescriptor(globalThis, "fetch");
    const calls: string[] = [];
    const fake = (url: string) => {
        calls.push(url);
        const a = answers.shift();
        if (a === undefined) throw new Error("asked once too often");
        return Promise.resolve(new Response(JSON.stringify(a[1]), {status: a[0]}));
    };
    Object.defineProperty(globalThis, "fetch", {value: fake, configurable: true, writable: true});
    try {
        await body(calls);
    } finally {
        if (saved) Object.defineProperty(globalThis, "fetch", saved);
        else Reflect.deleteProperty(globalThis, "fetch");
    }
}

const answer = (status: number, build?: string) =>
    new Response(null, {status, headers: build ? {[BUILD_HEADER]: build} : {}});

void test("a build is newer when it is another, of a website started after the page's", () => {
    assert.equal(newerBuild("aa 100", "bb 200"), true);
    assert.equal(newerBuild("aa 100", "aa 200"), false, "the same build, the website restarted");
    assert.equal(newerBuild("bb 200", "aa 100"), false, "a cache's answer from before the page's build");
    assert.equal(newerBuild(null, "bb 200"), false, "a page with no build is never told");
    assert.equal(newerBuild("aa 100", null), false, "an answer naming none");
    assert.equal(newerBuild("aa 100", "garbage"), false);
});

void test("a refused answer to a page logged in asks who it is, once at a time, and drops it to the public", async () => {
    resetPageState({session: STAFF});
    assert.equal(pageSession()?.staff, true);
    await withFetch([[200, PUBLIC]], async (calls) => {
        noteAnswer(answer(401));
        noteAnswer(answer(403));
        await refreshSession(false);
        assert.deepEqual(calls, ["/api/auth/status"]);
    });
    assert.equal(pageSession()?.authed, false);

    await withFetch([], (calls) => {
        noteAnswer(answer(401));
        assert.deepEqual(calls, [], "a public page is asked nothing");
        return Promise.resolve();
    });
});

void test("while the login cannot be checked, an answer asks again", async () => {
    resetPageState({session: {...PUBLIC, unchecked: true}});
    assert.equal(pageSession()?.unchecked, true);
    await withFetch([[200, STAFF]], async (calls) => {
        noteAnswer(answer(200));
        await refreshSession(false);
        assert.deepEqual(calls, ["/api/auth/status"]);
        noteAnswer(answer(200));
    });
    assert.equal(pageSession()?.staff, true, "checked, the session is shown");
});

void test("a page sent without a boot block knows no login", () => {
    resetPageState(null);
    assert.equal(pageSession(), null);
});

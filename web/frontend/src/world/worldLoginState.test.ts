import assert from "node:assert/strict";
import {test} from "node:test";
import {loginFromSession, sameLogin} from "./loginState.ts";
import {fetchStaffStatus, fetchStaffStatusRetrying, type StaffStatus} from "./worldApi.ts";

const LOGGED_OUT: StaffStatus = {authed: false, username: null, staff: false, characters: []};
const STAFF: StaffStatus = {authed: true, username: "Kestrel", staff: true, characters: ["Kestrel"]};
const OWNER: StaffStatus = {authed: true, username: "Wren", staff: false, characters: ["Wren", "Finch"]};

/** Runs `body` with `fetch` answering each call with the next of `answers`: a status and body, or an error thrown. */
async function withFetch(answers: (Error | [number, unknown])[], body: (calls: string[]) => Promise<void>) {
    const saved = Object.getOwnPropertyDescriptor(globalThis, "fetch");
    const calls: string[] = [];
    const fake = (url: string) => {
        calls.push(url);
        const a = answers.shift();
        if (a === undefined) throw new Error("asked once too often");
        if (a instanceof Error) return Promise.reject(a);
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

void test("a status the service gives no answer to is a failure, never a logout", async () => {
    const failures: [string, Error | [number, unknown]][] = [
        ["refused", new TypeError("connection refused")],
        ["502", [502, "bad gateway"]],
        ["503", [503, {}]],
    ];
    for (const [what, failure] of failures) {
        await withFetch([failure], async () => {
            await assert.rejects(fetchStaffStatus(), what);
        });
    }
    await withFetch([[200, {authed: false, username: null}]], async () => {
        assert.equal((await fetchStaffStatus()).authed, false, "an answer of no session logs out");
    });
});

void test("a failing status is asked again after each wait, and the first answer wins", async () => {
    const slept: number[] = [];
    const sleep = (ms: number) => {
        slept.push(ms);
        return Promise.resolve();
    };
    await withFetch(
        [new TypeError("refused"), [502, ""], [503, {}], [200, {authed: true, username: "Kestrel", staff: true}]],
        async (calls) => {
            const s = await fetchStaffStatusRetrying([10, 20, 40, 80], sleep);
            assert.equal(s.username, "Kestrel");
            assert.equal(s.staff, true);
            assert.equal(calls.length, 4);
        },
    );
    assert.deepEqual(slept, [10, 20, 40]);

    slept.length = 0;
    await withFetch(
        [
            [502, ""],
            [502, ""],
            [502, ""],
        ],
        async (calls) => {
            await assert.rejects(fetchStaffStatusRetrying([10, 20], sleep), /502/);
            assert.equal(calls.length, 3, "once, then after each wait");
        },
    );
    assert.deepEqual(slept, [10, 20]);
});

void test("a socket's session event names the login the page shows, whichever it showed before", () => {
    const staff = loginFromSession(LOGGED_OUT, {
        authed: true,
        username: "Kestrel",
        staff: true,
        characters: ["Kestrel"],
    });
    assert.equal(staff.authed, true, "served staff's view while the page showed itself logged out: staff");
    assert.equal(staff.staff, true);
    assert.equal(staff.username, "Kestrel");

    const out = loginFromSession(STAFF, {
        authed: false,
        authEnabled: true,
        username: null,
        staff: false,
        characters: [],
    });
    assert.equal(out.authed, false, "served the public's view while the page showed staff: logged out");
    assert.equal(out.staff, false);

    const owner = loginFromSession(STAFF, {
        authed: true,
        username: "Wren",
        staff: false,
        characters: ["Wren", "Finch"],
    });
    assert.equal(owner.staff, false, "a demoted session shows no staff");
    assert.deepEqual(owner.characters, ["Wren", "Finch"]);
});

void test("a session event naming the login the page shows changes nothing", () => {
    assert.equal(loginFromSession(STAFF, {...STAFF, authEnabled: true}), STAFF);
    assert.equal(loginFromSession(OWNER, {...OWNER}), OWNER);
    assert.equal(loginFromSession(LOGGED_OUT, {authed: false, username: null}), LOGGED_OUT);
    assert.ok(!sameLogin(OWNER, {...OWNER, characters: ["Wren"]}), "another set of characters");
    assert.ok(!sameLogin(STAFF, {...STAFF, staff: false}), "staff no more");
});

void test("a login the service cannot check is shown as such, apart from a logout", () => {
    const unchecked = loginFromSession(STAFF, {authed: false, username: null, staff: false, unchecked: true});
    assert.equal(unchecked.authed, false, "served the public's view: not shown as staff");
    assert.equal(unchecked.unchecked, true, "and said to be unchecked, not logged out");
    assert.ok(!sameLogin(LOGGED_OUT, unchecked), "unchecked is not the same as logged out");
    assert.equal(loginFromSession(unchecked, {authed: false, username: null, unchecked: true}), unchecked);
    const checked = loginFromSession(unchecked, {authed: false, username: null, unchecked: false});
    assert.equal(checked.unchecked, undefined, "checked at last, and logged out");
    assert.equal(
        loginFromSession(LOGGED_OUT, {authed: true, username: "Kestrel", staff: true, unchecked: true}).unchecked,
        undefined,
        "a session served is checked",
    );
});

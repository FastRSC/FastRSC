import assert from "node:assert/strict";
import {mock, test} from "node:test";
import {type LiveFeedHandler, webSocketTransport} from "./liveTransport.ts";

class FakeSocket {
    static readonly CONNECTING = 0;
    static readonly OPEN = 1;
    static made: FakeSocket[] = [];
    readyState = FakeSocket.CONNECTING;
    binaryType = "blob";
    sent: string[] = [];
    closed = false;
    onopen: (() => void) | null = null;
    onmessage: ((ev: {data: unknown}) => void) | null = null;
    onclose: (() => void) | null = null;

    readonly url: string;

    constructor(url: string) {
        this.url = url;
        FakeSocket.made.push(this);
    }

    send(m: string) {
        assert.equal(this.readyState, FakeSocket.OPEN, "sent on an open socket only");
        this.sent.push(m);
    }

    close() {
        this.closed = true;
    }

    open() {
        this.readyState = FakeSocket.OPEN;
        this.onopen?.();
    }

    drop() {
        this.readyState = 3;
        this.onclose?.();
    }
}

type Listener = (e: {persisted?: boolean}) => void;

/** A page for the transport: its socket, document and window, and what its handler heard. */
function page() {
    FakeSocket.made = [];
    const docListeners = new Map<string, Set<Listener>>();
    const winListeners = new Map<string, Set<Listener>>();
    const on = (m: Map<string, Set<Listener>>) => (type: string, l: Listener) => {
        const set = m.get(type) ?? new Set();
        set.add(l);
        m.set(type, set);
    };
    const off = (m: Map<string, Set<Listener>>) => (type: string, l: Listener) => m.get(type)?.delete(l);
    const doc = {hidden: false, addEventListener: on(docListeners), removeEventListener: off(docListeners)};
    Object.assign(globalThis, {
        WebSocket: FakeSocket,
        document: doc,
        location: {protocol: "https:", host: "map.example"},
        window: {
            setTimeout: (f: () => void, ms: number) => setTimeout(f, ms),
            clearTimeout: (t: number) => clearTimeout(t),
            addEventListener: on(winListeners),
            removeEventListener: off(winListeners),
        },
    });
    const heard: string[] = [];
    const handler: LiveFeedHandler = {
        opened: () => heard.push("opened"),
        event: (e, d, frame) =>
            heard.push(`event ${e} ${JSON.stringify(d)}${"s" in frame ? ` s=${String(frame.s)}` : ""}`),
        binary: (f) => heard.push(`binary ${f.byteLength}`),
        closed: (why) => heard.push(`closed ${why}`),
    };
    const fire = (type: string, e: {persisted?: boolean} = {}) => {
        for (const l of docListeners.get(type) ?? []) l(e);
        for (const l of winListeners.get(type) ?? []) l(e);
    };
    const listening = () => [...docListeners.values(), ...winListeners.values()].reduce((n, s) => n + s.size, 0);
    return {doc, handler, heard, fire, listening};
}

void test("a feed opens a socket on its args, holds ops until it opens, and hands on what it is sent", () => {
    const p = page();
    const feed = webSocketTransport()(() => ({world: "3"}), p.handler);
    const ws = FakeSocket.made[0];
    assert.equal(ws.url, "wss://map.example/api/ws?world=3");
    assert.equal(ws.binaryType, "arraybuffer");
    feed.send({op: "inspect", key: 7});
    assert.deepEqual(ws.sent, [], "held while it opens");
    ws.open();
    assert.deepEqual(ws.sent, ['{"op":"inspect","key":7}']);
    feed.send({op: "peek", key: 2});
    assert.equal(ws.sent.length, 2);
    ws.onmessage?.({data: '{"e":"worlds","d":[1]}'});
    ws.onmessage?.({data: "not json"});
    ws.onmessage?.({data: new ArrayBuffer(5)});
    ws.onmessage?.({data: '{"s":2,"e":"rec","d":{}}'});
    assert.deepEqual(p.heard, ["opened", "event worlds [1]", "binary 5", "event rec {} s=2"], "the whole frame beside");
    feed.close();
    assert.equal(ws.closed, true);
    assert.equal(p.listening(), 0, "the page's listeners are let go");
});

void test("a dropped feed opens again after a wait, on the args asked then", () => {
    mock.timers.enable({apis: ["setTimeout"]});
    try {
        const p = page();
        let world = "1";
        const feed = webSocketTransport("/feed")(() => ({world}), p.handler);
        FakeSocket.made[0].open();
        world = "2";
        FakeSocket.made[0].drop();
        assert.deepEqual(p.heard, ["opened", "closed dropped"]);
        feed.send({op: "world"});
        assert.equal(FakeSocket.made.length, 1, "no socket while it waits");
        mock.timers.tick(1_250);
        assert.equal(FakeSocket.made.length, 2);
        assert.equal(FakeSocket.made[1].url, "wss://map.example/feed?world=2");
        FakeSocket.made[1].open();
        assert.deepEqual(FakeSocket.made[1].sent, [], "an op sent while it waited is dropped");
        assert.deepEqual(p.heard, ["opened", "closed dropped", "opened"]);
        feed.close();
    } finally {
        mock.timers.reset();
    }
});

void test("a restart closes the feed and opens another after the wait a drop waits", () => {
    mock.timers.enable({apis: ["setTimeout"]});
    try {
        const p = page();
        const feed = webSocketTransport()(() => ({}), p.handler);
        const first = FakeSocket.made[0];
        first.open();
        feed.restart();
        assert.equal(first.closed, true);
        assert.equal(FakeSocket.made.length, 1, "not at once: a seed that fails each time must not loop");
        first.drop();
        assert.deepEqual(p.heard, ["opened", "closed dropped"], "the old socket's close is not heard again");
        mock.timers.tick(1_250);
        assert.equal(FakeSocket.made.length, 2);
        assert.equal(FakeSocket.made[1].url, "wss://map.example/api/ws");
        assert.deepEqual(p.heard, ["opened", "closed dropped", "opened"]);
        feed.close();
    } finally {
        mock.timers.reset();
    }
});

void test("a page parked while its feed waits to reopen is told once", () => {
    mock.timers.enable({apis: ["setTimeout"]});
    try {
        const p = page();
        const feed = webSocketTransport()(() => ({}), p.handler);
        FakeSocket.made[0].open();
        FakeSocket.made[0].drop();
        p.fire("freeze");
        p.fire("freeze");
        assert.deepEqual(p.heard, ["opened", "closed dropped", "closed parked"]);
        mock.timers.tick(60_000);
        assert.equal(FakeSocket.made.length, 1, "no socket while parked");
        p.fire("resume");
        assert.equal(FakeSocket.made.length, 2);
        feed.close();
    } finally {
        mock.timers.reset();
    }
});

void test("a page out of sight parks its feed after a minute, and opens it again when seen", () => {
    mock.timers.enable({apis: ["setTimeout"]});
    try {
        const p = page();
        const feed = webSocketTransport()(() => ({}), p.handler);
        FakeSocket.made[0].open();
        p.doc.hidden = true;
        p.fire("visibilitychange");
        mock.timers.tick(59_000);
        assert.deepEqual(p.heard, ["opened"]);
        mock.timers.tick(1_000);
        assert.deepEqual(p.heard, ["opened", "closed parked"]);
        assert.equal(FakeSocket.made[0].closed, true);
        p.doc.hidden = false;
        p.fire("visibilitychange");
        assert.equal(FakeSocket.made.length, 2);
        assert.deepEqual(p.heard, ["opened", "closed parked", "opened"]);
        p.fire("pagehide", {persisted: true});
        assert.deepEqual(p.heard.at(-1), "closed parked", "put in the back-forward cache: parked at once");
        p.fire("pageshow", {persisted: true});
        assert.equal(FakeSocket.made.length, 3);
        feed.close();
    } finally {
        mock.timers.reset();
    }
});

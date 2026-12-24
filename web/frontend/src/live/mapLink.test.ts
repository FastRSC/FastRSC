import {afterEach, beforeEach, mock, test} from "node:test";
import assert from "node:assert/strict";
import type {LiveFeedHandler} from "@rsc-map-renderer/livemap";
import {
    followCharacter,
    type FollowState,
    type LinkSocket,
    MapPlay,
    type MapRoute,
    mapLinkTransport,
    TokenRefused,
    watchHosted,
} from "./mapLink.ts";
import {
    commandFrame,
    control,
    controlFrame,
    FrameReader,
    hello,
    msg,
    Out,
    ping,
    readControlled,
    renew,
    watch,
} from "./mapWire.ts";

const UTF8 = new TextEncoder();

beforeEach(() => mock.timers.enable({apis: ["setTimeout", "setInterval", "Date"], now: 1_000_000}));
afterEach(() => mock.timers.reset());

/** Lets the promises waiting settle: routes, tokens. */
const flush = async () => {
    for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r));
};

class FakeSocket implements LinkSocket {
    binaryType: BinaryType = "blob";
    readyState = 0;
    onopen: ((ev: Event) => unknown) | null = null;
    onmessage: ((ev: MessageEvent) => unknown) | null = null;
    onclose: ((ev: CloseEvent) => unknown) | null = null;
    readonly sent: Uint8Array[] = [];
    closed = false;
    readonly url: string;

    constructor(url: string) {
        this.url = url;
    }

    send(data: Uint8Array): void {
        this.sent.push(data);
    }

    close(): void {
        this.closed = true;
        this.readyState = 3;
    }

    open(): void {
        this.readyState = 1;
        this.onopen?.(new Event("open"));
    }

    receive(...chunks: Uint8Array[]): void {
        for (const c of chunks) this.onmessage?.({data: c.slice().buffer} as MessageEvent);
    }

    drop(): void {
        this.readyState = 3;
        this.onclose?.({} as CloseEvent);
    }

    /** What the page sent after its preamble, as `type payload-as-text` lines. */
    frames(): string[] {
        const r = new FrameReader();
        return this.sent.slice(1).flatMap((b) => r.push(b).map((f) => `${f.type} ${text(f.payload)}`));
    }
}

const text = (b: Uint8Array) => [...b].map((c) => (c >= 0x20 && c < 0x7f ? String.fromCharCode(c) : `<${c}>`)).join("");

const concat = (...parts: Uint8Array[]) => {
    const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
    let at = 0;
    for (const p of parts) {
        out.set(p, at);
        at += p.length;
    }
    return out;
};

const welcome = (worlds: number[], heartbeatS = 20, renewS = 60) => {
    const o = new Out().uv(1).str("radium").uv(worlds.length);
    for (const w of worlds) o.uv(w);
    return control(1, o.uv(heartbeatS).uv(renewS));
};
const mapEvent = (e: string, d: unknown) =>
    control(17, concat(new Uint8Array([1]), UTF8.encode(JSON.stringify({e, d}))));
const mapFrame = (bytes: number[]) => control(17, new Uint8Array([0, ...bytes]));
const error = (code: number, why: string) => control(9, new Out().uv(code).str(why));

function sockets() {
    const all: FakeSocket[] = [];
    return {
        all,
        open: (url: string) => {
            const s = new FakeSocket(url);
            all.push(s);
            return s;
        },
        last: () => {
            const s = all.at(-1);
            if (!s) throw new Error("no socket");
            return s;
        },
    };
}

/** What the feed tells the map, but the owner streams' events, which their own test reads. */
function feedLog() {
    const log: string[] = [];
    const own: string[] = [];
    const handler: LiveFeedHandler = {
        opened: () => log.push("opened"),
        event: (e, d) => {
            if (e === "ownStream") own.push(`${e} ${[...(d as Uint8Array)].join(",")}`);
            else if (e === "ownReset") own.push(e);
            else log.push(`${e} ${JSON.stringify(d)}`);
        },
        binary: (f) => log.push(`binary ${[...new Uint8Array(f)].join(",")}`),
        closed: (why) => log.push(`closed ${why}`),
    };
    return {log, own, handler};
}

const ROUTES: Record<number, MapRoute> = {
    1: {world: 1, link: "wss://m/ws/one", realm: "radium"},
    2: {world: 2, link: "wss://m/ws/one", realm: "radium"},
    3: {world: 3, link: "wss://m/ws/two", realm: "radium"},
};

void test("a frame's bytes are read however the messages cut them", () => {
    const big = new Uint8Array(300).map((_, i) => i % 251);
    const stream = concat(control(1, new Uint8Array([7])), control(17, big), control(8, new Uint8Array([2])));
    const whole = new FrameReader().push(stream);
    assert.deepEqual(
        whole.map((f) => [f.type, f.payload.length]),
        [
            [1, 1],
            [17, 300],
            [8, 1],
        ],
    );
    assert.deepEqual(whole[1].payload, big);
    const r = new FrameReader();
    const bytewise = [...stream].flatMap((b) => r.push(new Uint8Array([b])));
    assert.deepEqual(bytewise, whole, "one byte a message");
    for (const cut of [1, 2, 3, 4, 150, 305, stream.length - 1]) {
        const s = new FrameReader();
        assert.deepEqual([...s.push(stream.slice(0, cut)), ...s.push(stream.slice(cut))], whole, `cut at ${cut}`);
    }
    assert.deepEqual(new FrameReader().push(concat(stream, stream)).length, 6, "two streams' frames in one message");
});

void test("the page's frames are encoded as the bot transport frames them", () => {
    assert.deepEqual([...hello("t")], [1, 15, 11, ...UTF8.encode("fastrsc-map"), 1, 0x74, 0]);
    assert.deepEqual([...watch(300)], [33, 2, 0xac, 0x02]);
    const peek = UTF8.encode('{"op":"peek","key":3}');
    assert.deepEqual([...msg({op: "peek", key: 3})], [37, peek.length, ...peek]);
    assert.deepEqual([...renew("ab")], [43, 3, 2, 0x61, 0x62]);
    assert.deepEqual([...ping(1)], [15, 1, 1]);
});

void test("a link says HELLO, WATCHes the world shown, carries the map's asks and hands it the MAP frames", async () => {
    const s = sockets();
    const tokens: string[] = [];
    const f = feedLog();
    const feed = mapLinkTransport({
        route: (n) => Promise.resolve(ROUTES[n ?? 1] ?? null),
        token: (realm) => {
            tokens.push(realm);
            return Promise.resolve({token: `tok${tokens.length}`, expires: 0});
        },
        open: s.open,
    })(() => ({world: "2"}), f.handler);
    await flush();
    const ws = s.last();
    assert.equal(ws.url, "wss://m/ws/one");
    assert.equal(ws.binaryType, "arraybuffer");
    ws.open();
    assert.deepEqual([...ws.sent[0]], [0x46, 0x52, 0x42, 0x54, 2]);
    feed.send({op: "inspect", key: 7});
    feed.send({op: "sub", id: 1, topic: "t", args: {}});
    assert.deepEqual(ws.frames(), ["0 <11>fastrsc-map<4>tok1<0>"], "the ask waits for the WATCH");
    ws.receive(welcome([1, 2]));
    assert.deepEqual(ws.frames().slice(1), ["16 <2>", '18 {"op":"inspect","key":7}']);
    // A MAP event and a frame in one message, then a frame cut across two.
    const split = mapFrame([9, 8, 7]);
    ws.receive(concat(mapEvent("snapshot", []), mapFrame([1, 2])), split.slice(0, 3), split.slice(3));
    assert.deepEqual(f.log, ["opened", "snapshot []", "binary 1,2", "binary 9,8,7"]);
    mock.timers.tick(20_000);
    assert.equal(ws.frames().at(-1), "7 <1>", "a PING each heartbeat");
    mock.timers.tick(40_000);
    await flush();
    assert.deepEqual(tokens, ["radium", "radium"]);
    assert.equal(ws.frames().at(-1), "21 <4>tok2", "a fresh token each renewal");
    feed.close();
    assert.ok(ws.closed);
});

void test("an INTEREST goes once the link watches, again on each new link; OWN frames come to the map as events", async () => {
    const s = sockets();
    const f = feedLog();
    let world = "1";
    const feed = mapLinkTransport({
        route: (n) => Promise.resolve(ROUTES[n ?? 1] ?? null),
        token: () => Promise.resolve({token: "t", expires: 0}),
        open: s.open,
    })(() => ({world}), f.handler);
    await flush();
    const one = s.last();
    one.open();
    feed.send({op: "interest", names: ["Alpha", "", "Bravo"]});
    feed.send({op: "interest", names: [7]});
    assert.equal(one.frames().length, 1, "INTEREST waits for the WATCH");
    one.receive(welcome([1, 2]));
    assert.deepEqual(one.frames().slice(1), ["16 <1>", "19 <3><5>Alpha<0><5>Bravo"]);
    feed.send({op: "interest", names: ["Alpha"]});
    assert.equal(one.frames().at(-1), "19 <1><5>Alpha");
    one.receive(control(20, new Uint8Array([2, 0, 9, 9])), control(20, new Uint8Array([2, 2])));
    assert.deepEqual(f.own, ["ownReset", "ownStream 2,0,9,9", "ownStream 2,2"]);
    world = "3";
    feed.send({op: "world", world: 3});
    await flush();
    const two = s.last();
    two.open();
    two.receive(welcome([3]));
    assert.deepEqual(two.frames().slice(1), ["16 <3>", "19 <1><5>Alpha"], "the last INTEREST on the new link");
    assert.equal(f.own.at(-1), "ownReset", "a new link's streams start afresh");
    feed.close();
});

void test("a world of the link's JVM is a WATCH; one of another JVM moves the feed to its link", async () => {
    const s = sockets();
    const f = feedLog();
    let world = "1";
    const feed = mapLinkTransport({
        route: (n) => Promise.resolve(ROUTES[n ?? 1] ?? null),
        token: () => Promise.resolve({token: "t", expires: 0}),
        open: s.open,
    })(() => ({world}), f.handler);
    await flush();
    const one = s.last();
    one.open();
    one.receive(welcome([1, 2]));
    world = "2";
    feed.send({op: "world", world: 2});
    await flush();
    assert.deepEqual(one.frames().slice(1), ["16 <1>", "16 <2>"]);
    world = "3";
    feed.send({op: "world", world: 3});
    await flush();
    assert.ok(one.closed);
    const two = s.last();
    assert.equal(two.url, "wss://m/ws/two");
    two.open();
    two.receive(welcome([3]));
    assert.deepEqual(two.frames().slice(1), ["16 <3>"]);
    assert.deepEqual(f.log, ["opened", "opened"], "the map starts afresh, never told the feed dropped");
    feed.close();
});

void test("ERROR 11 opens the link again at once with a fresh token; again soon after, it waits as a drop does", async () => {
    const statuses: string[] = [];
    mock.method(globalThis, "fetch", (url: string) => {
        statuses.push(url);
        return Promise.resolve(new Response("{}", {status: 503}));
    });
    const s = sockets();
    const f = feedLog();
    let n = 0;
    const asked: string[] = [];
    const feed = mapLinkTransport({
        route: (w) => Promise.resolve(ROUTES[w ?? 1] ?? null),
        token: (_, fresh) => {
            asked.push(fresh ? "fresh" : "held");
            return Promise.resolve({token: `tok${++n}`, expires: 0});
        },
        open: s.open,
    })(() => ({world: "1"}), f.handler);
    await flush();
    s.last().open();
    s.last().receive(welcome([1, 2], 20, 60));
    mock.timers.tick(60_000);
    await flush();
    s.last().receive(error(11, "signed out: ask the website for another token"));
    await flush();
    assert.equal(s.all.length, 2);
    assert.ok(s.all[0].closed);
    assert.deepEqual(asked, ["held", "held", "fresh"], "the website asks the logins for the token after a refusal");
    assert.deepEqual(statuses, ["/api/auth/status"], "and the page asks who it is");
    s.last().open();
    assert.deepEqual(s.last().frames(), ["0 <11>fastrsc-map<4>tok3<0>"]);
    assert.deepEqual(f.log, ["opened", "opened"]);
    s.last().receive(error(11, "a token of another login"));
    await flush();
    assert.equal(s.all.length, 2, "a second refusal within seconds waits");
    assert.deepEqual(f.log.at(-1), "closed dropped");
    mock.timers.tick(1_300);
    await flush();
    assert.equal(s.all.length, 3);
    assert.equal(asked.at(-1), "fresh", "and asks for it fresh after the wait");
    feed.close();
    mock.restoreAll();
});

void test("any other ERROR, and a drop, reconnect after a wait that grows", async () => {
    const s = sockets();
    const f = feedLog();
    const feed = mapLinkTransport({
        route: (w) => Promise.resolve(ROUTES[w ?? 1] ?? null),
        token: () => Promise.resolve({token: "t", expires: 0}),
        open: s.open,
    })(() => ({world: "1"}), f.handler);
    await flush();
    s.last().open();
    s.last().receive(error(6, "too many"));
    assert.deepEqual(f.log, ["opened", "closed dropped"]);
    mock.timers.tick(1_300);
    await flush();
    assert.equal(s.all.length, 2);
    s.last().open();
    s.last().drop();
    mock.timers.tick(1_300);
    await flush();
    assert.equal(s.all.length, 2, "the second wait is longer");
    mock.timers.tick(1_300);
    await flush();
    assert.equal(s.all.length, 3);
    assert.deepEqual(f.log, ["opened", "closed dropped", "opened", "closed dropped", "opened"]);
    feed.close();
});

void test("a follow watches no world of each JVM and shows the link's records that show the character", async () => {
    const s = sockets();
    const states: FollowState[] = [];
    const asked: string[] = [];
    const end = followCharacter(
        "Wren",
        {
            routes: () => Promise.resolve([ROUTES[1], ROUTES[2], ROUTES[3]]),
            token: (fresh) => {
                asked.push(fresh ? "fresh" : "held");
                return Promise.resolve({token: "f", expires: 0});
            },
            open: s.open,
        },
        (st) => states.push(st),
    );
    await flush();
    assert.deepEqual(
        s.all.map((w) => w.url),
        ["wss://m/ws/one", "wss://m/ws/two"],
    );
    const [one, two] = s.all;
    one.open();
    two.open();
    one.receive(welcome([1, 2]));
    two.receive(welcome([]));
    assert.deepEqual(one.frames().slice(1), ['18 {"op":"follow","name":"Wren"}'], "no WATCH: the follow alone");
    assert.deepEqual(two.frames().slice(1), ['18 {"op":"follow","name":"Wren"}'], "a JVM of no world followed too");
    one.receive(mapEvent("character", {name: "Wren", absent: true}));
    assert.deepEqual(states, [], "nothing is told before every link has said");
    two.receive(mapEvent("character", {name: "Wren", f: {tile: [1, 2], hits: 10}}));
    two.receive(mapEvent("character", {name: "Wren", u: {hits: 9}, r: ["tile"]}));
    two.receive(mapEvent("character", {name: "Wren", absent: true}));
    one.receive(mapEvent("character", {name: "Wren", denied: true}));
    assert.deepEqual(states, [
        {kind: "shown", records: {tile: [1, 2], hits: 10}},
        {kind: "shown", records: {hits: 9}},
        {kind: "absent"},
        {kind: "refused", status: 403},
    ]);
    assert.ok(one.closed);
    assert.ok(two.closed);
    assert.deepEqual(asked, ["held"]);
    end();
});

void test("a follow's link ended by ERROR 11 opens again with a fresh token", async () => {
    const s = sockets();
    const asked: string[] = [];
    const end = followCharacter(
        "Wren",
        {
            routes: () => Promise.resolve([ROUTES[1]]),
            token: (fresh) => {
                asked.push(fresh ? "fresh" : "held");
                return Promise.resolve({token: `f${asked.length}`, expires: 0});
            },
            open: s.open,
        },
        () => undefined,
    );
    await flush();
    s.last().open();
    s.last().receive(welcome([1]));
    s.last().receive(error(11, "your sign-in changed: ask the website for another token"));
    await flush();
    assert.equal(s.all.length, 2);
    assert.deepEqual(asked, ["held", "fresh"]);
    s.last().open();
    s.last().receive(welcome([1]));
    assert.deepEqual(s.last().frames(), ["0 <11>fastrsc-map<2>f2<0>", '18 {"op":"follow","name":"Wren"}']);
    end();
});

void test("a watch of the login's hosted bots asks one JVM of the realm and hears each hosted and botStatus event, afresh after a drop", async () => {
    const s = sockets();
    const heard: unknown[] = [];
    const end = watchHosted(
        {
            routes: () => Promise.resolve([ROUTES[1], ROUTES[3]]),
            token: () => Promise.resolve({token: "h", expires: 0}),
            open: s.open,
        },
        (d, e) => heard.push(e === "hosted" ? d : {[e]: d}),
    );
    await flush();
    assert.deepEqual(
        s.all.map((w) => w.url),
        ["wss://m/ws/one"],
        "one link: every JVM of the realm sends the same bots",
    );
    const one = s.last();
    one.open();
    one.receive(welcome([1, 2]));
    assert.deepEqual(one.frames().slice(1), ['18 {"op":"hosted"}'], "no WATCH: the bots alone");
    one.receive(mapEvent("hosted", {bots: [{character: "Wren", state: "starting"}], running: 1}));
    one.receive(mapEvent("bot", {name: "wren"}));
    one.receive(mapEvent("hosted", {bots: [{character: "Wren", state: "running"}], running: 1}));
    one.receive(mapEvent("botStatus", {name: "wren", status: null}));
    assert.deepEqual(heard, [
        {bots: [{character: "Wren", state: "starting"}], running: 1},
        {bots: [{character: "Wren", state: "running"}], running: 1},
        {botStatus: {name: "wren", status: null}},
    ]);
    one.drop();
    mock.timers.tick(5_000);
    await flush();
    assert.equal(s.all.length, 2, "opened again after the drop");
    s.last().open();
    s.last().receive(welcome([1, 2]));
    assert.deepEqual(
        s.last().frames().slice(1),
        ['18 {"op":"hosted"}'],
        "asked again: its first event is the bots whole",
    );
    end();
    assert.ok(s.last().closed);
});

void test("a follow the website refuses ends with its status", async () => {
    const states: FollowState[] = [];
    const s = sockets();
    followCharacter(
        "nobody",
        {
            routes: () => Promise.resolve([ROUTES[1]]),
            token: () => Promise.reject(new TokenRefused(404)),
            open: s.open,
        },
        (st) => states.push(st),
    );
    await flush();
    assert.deepEqual(states, [{kind: "refused", status: 404}]);
    assert.equal(s.all.length, 0);
});

const controlled = (id: number, state: number, code: number) =>
    control(24, new Out().uv(id).raw(new Uint8Array([state, code])));
const HEARTBEAT = new Uint8Array([0, 1, 67]);

/** A feed on world 1's link with its own MapPlay, and the control states it told. */
async function playing(worlds = [1, 2]) {
    const s = sockets();
    const play = new MapPlay();
    const told: string[] = [];
    play.subscribe((id, st) => told.push(`${id} ${JSON.stringify(st)}`));
    const feed = mapLinkTransport({
        route: (n) => Promise.resolve(ROUTES[n ?? 1] ?? null),
        token: () => Promise.resolve({token: "t", expires: 0}),
        open: s.open,
        play,
    })(() => ({world: "1"}), feedLog().handler);
    await flush();
    s.last().open();
    s.last().receive(welcome(worlds));
    return {s, play, told, feed};
}

void test("the control frames are encoded and read as §7.8 lays them out", () => {
    assert.deepEqual([...controlFrame(3, 2, "Ab")], [45, 5, 3, 2, 2, 0x41, 0x62]);
    assert.deepEqual([...commandFrame(3, HEARTBEAT)], [47, 4, 3, 0, 1, 67]);
    assert.deepEqual(readControlled(new Uint8Array([0x81, 0x01, 2, 3])), {id: 129, state: 2, code: 3});
});

void test("a control is asked on the link of its world's JVM, and sends commands once granted", async () => {
    const {s, play, told, feed} = await playing();
    const id = play.control(2, "Zezima");
    const ws = s.last();
    assert.deepEqual(ws.frames().slice(2), ["22 <1><2><6>Zezima"]);
    assert.equal(play.command(id, new Uint8Array([0, 2, 216, 0])), false, "nothing before the grant");
    ws.receive(controlled(1, 0, 0));
    assert.deepEqual(play.state(id), {state: "granted"});
    assert.ok(play.command(id, new Uint8Array([0, 1, 102])));
    assert.equal(ws.frames().at(-1), "23 <1><0><1>f");
    const other = play.control(9, "Elsewhere");
    assert.equal(ws.frames().length, 4, "a world of no link's JVM waits");
    ws.receive(controlled(2, 1, 4));
    assert.deepEqual(play.state(other), {state: "asking"}, "a CONTROLLED for no control of the link is dropped");
    ws.receive(controlled(1, 2, 0));
    assert.deepEqual(play.state(id), {state: "ended", code: 0});
    assert.equal(play.command(id, HEARTBEAT), false, "nothing after the end");
    assert.deepEqual(told, [
        '1 {"state":"asking"}',
        '1 {"state":"granted"}',
        '2 {"state":"asking"}',
        '1 {"state":"ended","code":0}',
    ]);
    feed.close();
});

void test("a refused control is final; a released one is not heard again", async () => {
    const {s, play, feed} = await playing();
    const a = play.control(1, "Alpha");
    const b = play.control(1, "Bravo");
    s.last().receive(controlled(1, 1, 4));
    assert.deepEqual(play.state(a), {state: "refused", code: 4});
    play.release(b);
    s.last().receive(controlled(2, 0, 0));
    assert.equal(play.state(b), null);
    assert.deepEqual(
        play.controls().map((c) => c.name),
        ["Alpha"],
    );
    s.last().drop();
    mock.timers.tick(1_300);
    await flush();
    s.last().open();
    s.last().receive(welcome([1, 2]));
    assert.deepEqual(s.last().frames().slice(1), ["16 <1>"], "neither asked again");
    feed.close();
});

void test("a dropped link's controls are lost, then asked again on the next link with its own ids", async () => {
    const {s, play, told, feed} = await playing();
    const a = play.control(1, "Alpha");
    const b = play.control(2, "Bravo");
    s.last().receive(controlled(1, 0, 0), controlled(2, 0, 0));
    s.last().drop();
    assert.deepEqual(play.state(a), {state: "ended", code: "lost"});
    assert.deepEqual(play.state(b), {state: "ended", code: "lost"});
    assert.equal(play.command(a, HEARTBEAT), false);
    mock.timers.tick(1_300);
    await flush();
    const two = s.last();
    two.open();
    assert.deepEqual(two.frames(), ["0 <11>fastrsc-map<1>t<0>"], "nothing before WELCOME");
    const charlie = play.control(3, "Charlie");
    two.receive(welcome([1, 2]));
    assert.deepEqual(two.frames().slice(1), ["16 <1>", "22 <1><1><5>Alpha", "22 <2><2><5>Bravo"]);
    assert.deepEqual(play.state(a), {state: "asking"});
    assert.deepEqual(play.state(charlie), {state: "asking"}, "a world of another JVM waits for its link");
    assert.equal(play.command(a, HEARTBEAT), false, "nothing before the new grant");
    two.receive(controlled(2, 0, 0));
    assert.ok(play.command(b, new Uint8Array([0, 1, 102])));
    assert.equal(two.frames().at(-1), "23 <2><0><1>f");
    assert.deepEqual(told.slice(-3), ['1 {"state":"asking"}', '2 {"state":"asking"}', '2 {"state":"granted"}']);
    feed.close();
    assert.deepEqual(play.state(b), {state: "ended", code: "lost"}, "a closed feed loses its controls too");
});

void test("a granted control sends the client's heartbeat once nothing went for 5 s", async () => {
    const {s, play, feed} = await playing();
    const id = play.control(1, "Alpha");
    const ws = s.last();
    ws.receive(controlled(1, 0, 0));
    mock.timers.tick(4_000);
    play.command(id, new Uint8Array([0, 1, 102]));
    mock.timers.tick(4_999);
    assert.equal(ws.frames().filter((f) => f.startsWith("23 ")).length, 1, "a command puts the heartbeat off");
    mock.timers.tick(1);
    assert.equal(ws.frames().at(-1), "23 <1><0><1>C");
    mock.timers.tick(5_000);
    assert.equal(ws.frames().filter((f) => f === "23 <1><0><1>C").length, 2, "and again each 5 s");
    ws.receive(controlled(1, 2, 1));
    mock.timers.tick(10_000);
    assert.equal(ws.frames().filter((f) => f.startsWith("23 ")).length, 3, "none once ended");
    feed.close();
});

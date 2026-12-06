import {test, mock} from "node:test";
import assert from "node:assert/strict";
import type {LiveFeedHandler, LiveTransport} from "@livemap";
import {mapTransport, PageFeed, type TopicHandler} from "./pageFeed.ts";

/** A transport the test drives: what the page sent, and the handler to hand it frames. */
function fakeTransport() {
    const sent: object[] = [];
    let handler: LiveFeedHandler | null = null;
    let closed = false;
    const transport: LiveTransport = (_args, h) => {
        handler = h;
        return {
            send: (op) => sent.push(op),
            restart: () => undefined,
            close: () => {
                closed = true;
            },
        };
    };
    const h = () => {
        if (!handler) throw new Error("not opened");
        return handler;
    };
    return {
        transport,
        sent,
        closed: () => closed,
        open: () => h().opened(),
        frame: (f: Record<string, unknown>) => h().event(f.e as string, f.d, f),
        binary: (n: number) => h().binary(new ArrayBuffer(n)),
        drop: (why: "dropped" | "parked" = "dropped") => h().closed(why),
    };
}

function heard(): {log: string[]; handler: TopicHandler} {
    const log: string[] = [];
    return {
        log,
        handler: {
            opened: () => log.push("opened"),
            event: (e, d) => log.push(`${e} ${JSON.stringify(d)}`),
            binary: (f) => log.push(`binary ${f.byteLength}`),
            closed: (why) => log.push(`closed ${why}`),
            refused: (err) => log.push(`refused ${err.code}`),
        },
    };
}

void test("each subscription is subscribed as the socket opens and hears its own frames", () => {
    const t = fakeTransport();
    const builds: unknown[] = [];
    const feed = new PageFeed(t.transport, (v) => builds.push(v));
    feed.start();
    const a = heard();
    const b = heard();
    feed.add("staff/character", () => ({realm: "radium", name: "wren"}), a.handler);
    t.open();
    feed.add("map", () => ({world: 2}), b.handler, true);
    assert.deepEqual(t.sent, [
        {op: "sub", id: 1, topic: "staff/character", args: {realm: "radium", name: "wren"}},
        {op: "sub", id: 2, topic: "map", args: {world: 2}},
    ]);
    t.frame({e: "session", d: {authed: true}});
    t.frame({e: "build", d: {home: "h", world: "w"}});
    assert.equal(feed.status, "live");
    assert.deepEqual(feed.session, {authed: true});
    assert.deepEqual(builds, [{home: "h", world: "w"}]);
    t.binary(3);
    t.frame({s: 2, e: "snapshot", d: []});
    t.binary(4);
    t.frame({s: 1, e: "rec", d: {f: [["x", 1]]}});
    t.frame({s: 9, e: "rec", d: {f: []}});
    assert.deepEqual(a.log, ["opened", 'rec {"f":[["x",1]]}']);
    assert.deepEqual(
        b.log,
        ["opened", "snapshot []", "binary 4"],
        "a binary frame before the map's first is an earlier one's",
    );
});

void test("a refusal ends a subscription alone, and one to be made again is, after a wait", () => {
    mock.timers.enable({apis: ["setTimeout"]});
    try {
        const t = fakeTransport();
        const feed = new PageFeed(t.transport, () => undefined);
        feed.start();
        const a = heard();
        const m = heard();
        feed.add("staff/character", () => ({}), a.handler);
        feed.add("map", () => ({}), m.handler, true);
        t.open();
        t.frame({s: 1, e: "err", d: {code: 403, msg: "no"}});
        t.frame({s: 2, e: "err", d: {code: 503, msg: "again"}});
        assert.deepEqual(a.log, ["opened", "refused 403"]);
        assert.deepEqual(m.log, ["opened", "closed dropped"]);
        t.sent.length = 0;
        mock.timers.tick(1_250);
        assert.deepEqual(t.sent, [{op: "sub", id: 3, topic: "map", args: {}}], "the map alone, under a new id");
        t.drop();
        t.open();
        assert.deepEqual(
            t.sent.map((o) => (o as {topic?: string}).topic),
            ["map", "map"],
            "the refused one is not subscribed at a reopen",
        );
    } finally {
        mock.timers.reset();
    }
});

void test("a drop or a park closes the subscriptions, and the next open subscribes them again", () => {
    const t = fakeTransport();
    const feed = new PageFeed(t.transport, () => undefined);
    feed.start();
    const statuses: string[] = [];
    feed.watch(() => statuses.push(feed.status));
    const a = heard();
    feed.add("staff/character", () => ({}), a.handler);
    t.open();
    t.frame({e: "session", d: null});
    t.drop("parked");
    t.open();
    t.drop("dropped");
    assert.deepEqual(a.log, ["opened", "closed parked", "opened", "closed dropped"]);
    assert.deepEqual(statuses, ["live", "idle", "connecting", "error"]);
    t.open();
    feed.stop();
    assert.ok(t.closed());
    assert.deepEqual(a.log.at(-1), "closed parked", "a stop closes the subscriptions");
    t.sent.length = 0;
    feed.start();
    t.open();
    assert.deepEqual(
        t.sent,
        [{op: "sub", id: 4, topic: "staff/character", args: {}}],
        "and a start subscribes them again",
    );
});

void test("the map's transport is a map subscription: its world a number, its ops messages, its restart a new one", () => {
    mock.timers.enable({apis: ["setTimeout"]});
    try {
        const t = fakeTransport();
        const feed = new PageFeed(t.transport, () => undefined);
        feed.start();
        t.open();
        const events: string[] = [];
        const map = mapTransport(feed)(() => ({world: "4"}), {
            opened: () => events.push("opened"),
            event: (e) => events.push(e),
            binary: () => events.push("binary"),
            closed: (why) => events.push(`closed ${why}`),
        });
        map.send({op: "inspect", key: 7});
        t.frame({s: 1, e: "snapshot", d: []});
        map.restart();
        mock.timers.tick(1_250);
        assert.deepEqual(t.sent, [
            {op: "sub", id: 1, topic: "map", args: {world: 4}},
            {op: "msg", id: 1, d: {op: "inspect", key: 7}},
            {op: "unsub", id: 1},
            {op: "sub", id: 2, topic: "map", args: {world: 4}},
        ]);
        assert.deepEqual(events, ["opened", "snapshot", "closed dropped", "opened"]);
        map.close();
        assert.deepEqual(t.sent.at(-1), {op: "unsub", id: 2});
    } finally {
        mock.timers.reset();
    }
});

void test("a transport that opens as it is made: what was added before is subscribed", () => {
    const sent: object[] = [];
    const transport: LiveTransport = (_args, h) => {
        h.opened();
        return {send: (op) => sent.push(op), restart: () => undefined, close: () => undefined};
    };
    const feed = new PageFeed(transport, () => undefined);
    feed.add("map", () => ({}), heard().handler, true);
    feed.start();
    assert.deepEqual(sent, [{op: "sub", id: 1, topic: "map", args: {}}]);
});

void test("the map is made again whatever ended it", () => {
    mock.timers.enable({apis: ["setTimeout"]});
    try {
        const t = fakeTransport();
        const feed = new PageFeed(t.transport, () => undefined);
        feed.start();
        t.open();
        const m = heard();
        feed.add("map", () => ({}), m.handler, true);
        t.frame({s: 1, e: "err", d: {code: 500, msg: "failed"}});
        assert.deepEqual(m.log, ["opened", "closed dropped"]);
        mock.timers.tick(1_250);
        assert.deepEqual(t.sent.at(-1), {op: "sub", id: 2, topic: "map", args: {}});
    } finally {
        mock.timers.reset();
    }
});

import {test} from "node:test";
import assert from "node:assert/strict";
import type {WireChat} from "@rsc-map-renderer/livemap";
import {ChatFeed} from "./chatFeed.ts";

const wire = (seq: number, from: string, text: string, at: number): WireChat => ({
    kind: "public",
    from,
    index: 3,
    to: null,
    text,
    seq,
    at,
    distant: false,
    heard: [],
});

const shown = (f: ChatFeed) => f.snapshot().lines.map((l) => `${l.kind} ${l.from}: ${l.text}`);

// A deliberate deviation (design §2, D-map-link).
void test("a stream's line the world's chat holds is listed once, whichever lands first", () => {
    const world = new ChatFeed(10);
    world.append(1, [wire(1, "Pal", "Hello there, adventurer!", 1000)]);
    world.appendStream(1, 1200, [
        {kind: "public", from: "pal", text: "Hello there adventurer"},
        {kind: "quest", from: "Man", text: "Hi friend"},
    ]);
    assert.deepEqual(shown(world), ["public Pal: Hello there, adventurer!", "quest Man: Hi friend"]);

    const stream = new ChatFeed(10);
    stream.appendStream(1, 1000, [{kind: "public", from: "Pal", text: "Hello there adventurer"}]);
    stream.appendStream(1, 1100, [{kind: "public", from: "Pal", text: "Hello there adventurer"}]);
    stream.append(2, [wire(1, "Pal", "Hello there, adventurer!", 1300)]);
    assert.deepEqual(shown(stream), ["public Pal: Hello there, adventurer!"], "the world's line in the stream's place");
    stream.appendStream(3, 30_000, [{kind: "public", from: "Pal", text: "Hello there adventurer"}]);
    assert.equal(stream.snapshot().lines.length, 2, "the same words said again later are another line");
    stream.append(4, [wire(2, "Pal", "Again", 31_000)]);
    assert.deepEqual(
        stream.snapshot().lines.map((l) => l.seq < 2),
        [true, true, false],
        "a stream's line is numbered between the world's",
    );
});

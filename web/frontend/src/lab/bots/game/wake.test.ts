// What woke a bot's script: the reads the skip gate checked in a tick, those that changed, and what the run after read.
import assert from "node:assert/strict";
import {test} from "node:test";
import type {Elem, GateRead, GateReads} from "../lang/trace.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, oneFile} from "./session.ts";
import {
    badges,
    diffParts,
    skippedSame,
    slotOf,
    tickSlots,
    withSlots,
    wokeBy,
    wokeCounts,
    wroteVars,
    type TickWake,
} from "./wake.ts";

const site = (at: number) => ({at, end: at + 5, file: 0});
const read = (key: string, name: string, value: string, at: number, of: GateRead["of"] = null): GateRead => ({
    k: "fact",
    key,
    name,
    of,
    got: null,
    site: site(at),
    value,
    parts: null,
    input: [],
});
const reads = (...r: GateRead[]): GateReads => ({count: r.length, most: 64, blind: false, reads: r});

void test("a tick's badges: one a call's reads, lit where any changed, with the answer the run after read", () => {
    const guard = {kind: "npc", id: 412};
    const checked = reads(
        read("1:0", "x", "3201", 10),
        read("2:0", "npcs", "[[npc]]", 20),
        read("3:0", "npcs", "[[npc]]", 20),
        read("4:0", "x", "120", 30, guard),
    );
    const then = reads(read("1:0", "x", "3202", 10), read("2:0", "npcs", "[]", 20));
    const wake: TickWake = {checked, changed: [0, 2, 3], moved: new Map(), then};
    const b = badges(wake);
    assert.deepEqual(
        b.map((x) => [x.read.name, x.n, x.changed, x.now]),
        [
            ["x", 1, true, "3202"],
            ["npcs", 2, true, "[]"],
            ["x", 1, true, null],
        ],
    );
    assert.deepEqual(
        wokeBy("x", wake).map((w) => w.label),
        ["bot.x", "bot.npcs", "npc.x"],
        "every change, not the first alone",
    );
    // Skipped: nothing lit, no reason.
    const skipped: TickWake = {checked, changed: [], moved: new Map(), then: null};
    assert.ok(badges(skipped).every((x) => !x.changed && x.now === null));
    assert.deepEqual(wokeBy(null, skipped), []);
    // The engine's own reasons stand alone.
    assert.deepEqual(wokeBy("variables", wake), [{label: "variables", site: null}]);
    assert.deepEqual(wokeBy("start", {checked: null, changed: [], moved: new Map(), then}), [
        {label: "start", site: null},
    ]);
    assert.deepEqual(
        wokeBy("too many reads", {checked: {...checked, blind: true}, changed: [0], moved: new Map(), then}),
        [{label: "too many reads", site: null}],
    );
});

const part = (name: string, value: string, got: Elem["got"] = null): Elem => ({name, value, got});

void test("reads the gate asked again: the same answer a skip's reason, a changed one the wake", () => {
    const checked = reads(
        read("1:0", "x", "3201", 10),
        read("2:0", "seenBy", "[false]", 20),
        read("3:0", "seenBy", "[false]", 20),
        read("4:0", "idleLogoutAt", "undefined", 30),
    );
    // The NPCs moved for both seenBy reads, and the tile: asked again, each answered the same.
    const same: TickWake = {checked, changed: [0, 1, 2], same: [0, 1, 2], woke: [], moved: new Map(), then: null};
    assert.ok(skippedSame(null, same));
    assert.deepEqual(wokeBy(null, same), []);
    assert.deepEqual(
        badges(same).map((x) => [x.read.name, x.changed, x.same]),
        [
            ["x", true, true],
            ["seenBy", true, true],
            ["idleLogoutAt", false, false],
        ],
    );
    // One of the seenBy reads answered otherwise: it woke the script, the other asked the same not its reason.
    const then = reads(read("1:0", "x", "3201", 10), read("2:0", "seenBy", "[true]", 20));
    const woke: TickWake = {checked, changed: [0, 1, 2], same: [0], woke: [1], moved: new Map(), then};
    assert.ok(!skippedSame("seenBy", woke));
    assert.deepEqual(
        wokeBy("bot.seenBy", woke).map((w) => w.label),
        ["bot.seenBy"],
    );
    assert.deepEqual(
        badges(woke).map((x) => [x.read.name, x.changed, x.same]),
        [
            ["x", true, true],
            ["seenBy", true, false],
            ["idleLogoutAt", false, false],
        ],
    );
});

void test("what changed in a list: each part by its name, those of none by what they are, the same twice by order", () => {
    const d = diffParts(
        [
            part("548,599", "false"),
            part("549,599", "true"),
            part("", "", {kind: "npc", id: 1}),
            part("", "a"),
            part("", "a"),
        ],
        [part("548,599", "true"), part("549,599", "true"), part("", "", {kind: "npc", id: 2}), part("", "a")],
    );
    const v = (e: Elem | null) => (e ? (e.got?.id ?? e.value) : null);
    assert.deepEqual(
        d.changes.map((c) => [c.was?.name ?? null, v(c.was), v(c.now)]),
        [
            ["548,599", "false", "true"],
            ["", 1, null],
            ["", "a", null],
            [null, null, 2],
        ],
    );
    assert.equal(d.of, 6);
    assert.deepEqual(diffParts([part("a", "1")], [part("a", "1")]), {changes: [], of: 1}, "nothing changed");
});

void test("a badge whose read changed in its input: what moved, of each of its reads that changed", () => {
    const guard = (x: number) => part("Guard #412", `${String(x)},599`);
    const checked = reads(
        {...read("5:0", "seenBy", "false", 10), input: [guard(548), part("Rat #3", "550,600")]},
        {...read("6:0", "seenBy", "false", 10), input: [part("tick", "7")]},
    );
    const then = reads(read("5:0", "seenBy", "false", 10));
    const b = badges({checked, changed: [0], moved: new Map([[0, [guard(549), part("Rat #3", "550,600")]]]), then});
    assert.equal(b.length, 1);
    assert.deepEqual(b[0].moved, {changes: [{was: guard(548), now: guard(549)}], of: 2});
});

void test("the strip's badges: each where it came first, those after appended, a handle's of the same place one", () => {
    const guard = (id: number) => ({kind: "npc", id});
    const first = reads(read("1:0", "x", "3201", 10), read("4:0", "x", "120", 30, guard(1)));
    const a = tickSlots("x", {checked: first, changed: [0], moved: new Map(), then: null});
    assert.deepEqual(
        a.map((x) => x.label),
        ["bot.x", "npc.x"],
    );
    const next = reads(
        read("9:0", "fatigue", "3", 5),
        read("5:0", "x", "121", 30, guard(2)),
        read("1:0", "x", "3202", 10),
    );
    const b = withSlots(a, tickSlots("variables", {checked: next, changed: [], moved: new Map(), then: null}));
    assert.deepEqual(
        b.map((x) => x.label),
        ["bot.x", "npc.x", "variables", "bot.fatigue"],
        "the new after the old, in their order",
    );
    assert.equal(slotOf(badges({checked: next, changed: [], moved: new Map(), then: null})[1]).key, a[1].key);
    assert.equal(withSlots(b, a), b, "none new: the same list");
});

void test("the variables a run changed: each by its name, then and now", () => {
    const d = wroteVars(
        {"examples/stallthief.ts#banking": "false", "examples/stallthief.ts#trips": "3"},
        {"examples/stallthief.ts#banking": "true", "examples/stallthief.ts#trips": "3"},
    );
    assert.deepEqual(d, {
        changes: [{was: part("banking", "false"), now: part("banking", "true")}],
        of: 2,
    });
});

void test("the woken-by counts: each reason by the ticks it woke the script in, the most first", () => {
    const x = {label: "bot.x", site: site(10)};
    const y = {label: "bot.x", site: site(40)};
    const counts = wokeCounts([{woke: [{label: "start", site: null}]}, {woke: [x]}, {woke: []}, {woke: [x, y]}, {}]);
    assert.deepEqual(
        counts.map((c) => [c.label, c.site?.at ?? null, c.ticks]),
        [
            ["bot.x", 10, 2],
            ["start", null, 1],
            ["bot.x", 40, 1],
        ],
    );
});

/** Walks east a tile a tick to x 510, then stands; its tile read where it is compared and where it is walked from. */
const WALKER = `export const scriptConfig: ScriptConfig = {lab: {start: {x: 505, y: 441}}};
export function onTick(): Action {
    if (bot.x < 510) return bot.walk(bot.x + 1, bot.y);
    return idle();
}
`;

void worldTest("the engine tells each tick's reads, their lines and answers, and which changed", async () => {
    const s = await LabSession.start(nodeWorldSource("radium"), {
        seed: "1",
        ...oneFile(WALKER),
        bots: [{name: "Waker", entry: "script.ts"}],
    });
    try {
        const b = s.bot("Waker");
        assert.ok(b);
        const lines = WALKER.split("\n");
        const lineOf = (at: number) => WALKER.slice(0, at).split("\n").length - 1;
        let moved = 0;
        let skipped = 0;
        let tested = false;
        for (let i = 0; i < 60 && (moved < 2 || skipped < 3); i++) {
            await s.step();
            const w: TickWake | null = b.wake;
            const e = b.evals.at(-1);
            if (!w || !e || e.out) continue;
            if (w.then) {
                // Each read at a line of the script that reads it.
                for (const r of w.then.reads) {
                    if (r.k !== "fact") continue;
                    assert.match(lines[lineOf(r.site.at)], /bot\.(x|y)/, `${r.name} read where the script reads it`);
                }
                assert.equal(w.then.most, 64);
            }
            if (e.why === null) {
                assert.deepEqual(w.changed, w.same, "a tick skipped changed nothing it did not ask again the same");
                assert.equal(w.then, null);
                skipped++;
                continue;
            }
            // The tile as a number, not as the test against 510 the host answers.
            const x = w.checked?.reads.findIndex((r) => r.name === "x" && !r.value.startsWith("<")) ?? -1;
            if (x >= 0 && w.changed.includes(x) && w.then) {
                const was = w.checked?.reads[x];
                const now = w.then.reads.find((r) => r.key === was?.key);
                assert.ok(was);
                assert.ok(
                    e.woke?.some((k) => k.label === "bot.x"),
                    "woken by the tile",
                );
                // Its input moved: the tile then and now.
                const tile = (parts: readonly Elem[] | undefined) => parts?.find((p) => p.name === "tile")?.value;
                assert.ok(tile(was.input));
                assert.notEqual(tile(w.moved.get(x)), tile(was.input), "the tile moved");
                // Read again, but by a run that walks on alone.
                if (now) {
                    assert.notEqual(now.value, was.value, "the tile read before and after");
                    moved++;
                }
            }
            // The step onto 510 flips the test, read first: its answer woke the script, and the tile's read after it,
            // changed too, was not asked again.
            const flip: number = w.checked?.reads.findIndex((r) => r.value === "< 510: true") ?? -1;
            if (flip >= 0 && w.changed.includes(flip)) {
                assert.equal(w.then?.reads.find((r) => r.key === w.checked?.reads[flip].key)?.value, "< 510: false");
                assert.deepEqual(w.woke, [flip]);
                assert.equal(e.woke?.length, 1);
                tested = true;
            }
        }
        assert.ok(tested, "woken by the test");
        assert.ok(moved >= 2, `woken by the tile ${String(moved)} times`);
        assert.ok(skipped >= 3, `skipped ${String(skipped)} times`);
        const record = b.ticks.at(b.evals.at(-1)?.tick ?? -1);
        assert.ok(record?.wake, "a tick kept keeps its wake");
    } finally {
        s.close();
    }
});

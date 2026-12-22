// What the lab keeps of a bot's recent ticks for looking back at one (ticks.ts): each tick the strip shows, the run and
// the variables in force after it, a tick the script did not run in keeping the last run's; and the page's looking at
// one, until it goes back to live.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import test from "node:test";
import type {TickResult} from "../lang/value.ts";
import {USE_KEPT, type TickUse} from "./cpu.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, oneFile} from "./session.ts";
import {answered, beside, lookAt, shownRun, TickHistory, type TickRecord} from "./ticks.ts";

const SOURCE = readFileSync(new URL("../scripts/woodcutter.ts", import.meta.url), "utf8");
const EDITED = `${SOURCE}\nconst edited = 1;\n`;

const spent = (tick: number, skipped = false, out = false): TickUse => ({
    tick,
    interpreter: skipped ? 0 : 10,
    host: 0,
    plan: 0,
    by: {},
    saved: 0,
    cap: 0,
    all: 0,
    skipped,
    out,
    waited: false,
});
const result = (doing: string) => ({doing}) as TickResult;

/** A bot's ticks as LabBot keeps them: each its use, and why its script ran, null for not. */
function bot() {
    const b = {
        uses: [] as TickUse[],
        evals: [] as {tick: number; why: string | null; out?: true}[],
        profile: null as Uint8Array | null,
        wake: null,
    };
    return {
        b,
        tick: (tick: number, why: string | null, out = false) => {
            b.uses.push(spent(tick, out, out));
            b.evals.push(out ? {tick, why: null, out: true} : {tick, why});
        },
    };
}

void test("a tick the script did not run in keeps the run and the variables in force, saying which tick's", () => {
    const h = new TickHistory();
    const {b, tick} = bot();
    const first = result("first");
    const second = result("second");
    const vars = {a: "1"};
    tick(10, "start");
    h.record(b, first, "src", () => vars);
    tick(11, null);
    h.record(b, first, "src", () => vars);
    tick(12, null, true);
    h.record(b, first, "src", () => vars);
    tick(13, "variables");
    h.record(b, second, "src", () => ({a: "2"}));
    // Asked again with no new tick, nothing is kept.
    h.record(b, second, "src", () => ({a: "3"}));

    assert.equal(h.size, 4);
    const at = (t: number) => h.at(t) ?? assert.fail(`tick ${String(t)} kept`);
    assert.deepEqual(
        [10, 11, 12, 13].map((t) => [at(t).why, at(t).out, at(t).ranAt, at(t).run?.doing, at(t).state.a]),
        [
            ["start", false, 10, "first", "1"],
            [null, false, 10, "first", "1"],
            [null, true, 10, "first", "1"],
            ["variables", false, 13, "second", "2"],
        ],
    );
    assert.equal(at(11).use, b.uses[1], "the use as the bot keeps it, so that what the world's tick adds is in it");
    assert.equal(h.at(9), null);
    assert.equal(h.at(14), null);
});

void test("the ticks kept are the strip's, the oldest let go", () => {
    const h = new TickHistory();
    const {b, tick} = bot();
    const r = result("r");
    for (let t = 0; t < USE_KEPT + 30; t++) {
        tick(100 + t, t % 3 === 0 ? "facts" : null);
        h.record(b, t === 0 ? null : r, t === 0 ? null : "src", () => ({}));
    }
    assert.equal(h.size, USE_KEPT);
    assert.equal(h.at(129), null);
    assert.equal(h.at(130)?.tick, 130);
    assert.equal(h.at(100 + USE_KEPT + 29)?.tick, 100 + USE_KEPT + 29);
});

void test("a column picked is looked at; picked again, or Live, goes back to live; an answer fills it in", () => {
    const record = {tick: 5} as TickRecord;
    const a = lookAt(null, "1", 5);
    assert.deepEqual(a, {seed: "1", tick: 5, record: null});
    assert.equal(lookAt(a, "1", 5), null, "the same column again");
    assert.equal(lookAt(a, "1", null), null, "Live, or Esc");
    assert.deepEqual(lookAt(a, "1", 6), {seed: "1", tick: 6, record: null});
    assert.deepEqual(lookAt(a, "2", 5), {seed: "2", tick: 5, record: null}, "a run of another seed");

    assert.deepEqual(answered(a, "1", 5, record), {seed: "1", tick: 5, record});
    assert.equal(answered(a, "1", 6, record), a, "an answer for a tick looked at before");
    assert.equal(answered(a, "2", 5, record), a, "an answer of another run");
    assert.equal(answered(a, "1", 5, null), null, "a tick no longer kept");
    assert.equal(answered(null, "1", 5, record), null, "live since it was asked");
});

void test("the arrows go to the tick beside, within the strip", () => {
    const uses = [spent(7), spent(8), spent(9)];
    assert.equal(beside(uses, 8, -1), 7);
    assert.equal(beside(uses, 8, 1), 9);
    assert.equal(beside(uses, 7, -1), null);
    assert.equal(beside(uses, 9, 1), null);
    assert.equal(beside(uses, 3, 1), null, "a tick past the strip");
});

void test("the code is marked with the run looked at, or the latest, while the entry's text is the one it ran", () => {
    const live = {run: result("live"), runSource: "now"};
    const looked = {run: result("then"), runSource: "now"} as TickRecord;
    assert.equal(shownRun("now", live, null)?.doing, "live");
    assert.equal(shownRun("now", live, looked)?.doing, "then");
    assert.equal(shownRun("edited", live, looked), null);
    assert.equal(shownRun("now", live, {...looked, runSource: "before"}), null, "a tick of the text before an edit");
    assert.equal(shownRun("now", null, null), null);
});

void worldTest("a run keeps each tick it shows: its run, its variables, the text it ran, as they were", async () => {
    const s = await LabSession.start(nodeWorldSource(), {
        seed: "424242",
        ...oneFile(SOURCE),
        bots: [{name: "Labbot", entry: "script.ts"}],
    });
    const b = s.bot("Labbot");
    assert.ok(b);
    const editAt = s.tick + 60;
    for (let t = 0; t < USE_KEPT + 40; t++) {
        if (s.tick === editAt) assert.equal(s.input({k: "edit", files: oneFile(EDITED).files}), null);
        await s.step();
    }
    const uses = b.uses;
    assert.equal(b.ticks.size, USE_KEPT);
    const kept = uses.map((u) => b.ticks.at(u.tick) ?? assert.fail(`tick ${String(u.tick)} kept`));
    assert.equal(b.ticks.at(uses[0].tick - 1), null, "a tick past the strip");
    kept.forEach((r, i) => assert.equal(r.use, uses[i]));

    const ran = kept.filter((r) => r.why !== null);
    const skipped = kept.filter((r) => r.why === null && !r.out);
    assert.ok(ran.length > 0 && skipped.length > 0, `ran ${String(ran.length)}, skipped ${String(skipped.length)}`);
    for (const r of ran) assert.equal(r.ranAt, r.tick);
    for (const r of skipped) {
        const at = r.ranAt ?? assert.fail("a run in force");
        assert.ok(at < r.tick);
        const then = b.ticks.at(at);
        if (then) {
            assert.equal(r.run, then.run, "the run in force, not a copy");
            assert.deepEqual(r.state, then.state);
        }
    }
    // The edit's tick runs the new text; the ticks before it keep the text they ran.
    const edit = kept.findIndex((r) => r.why === "edited");
    assert.ok(edit > 0, "the edit's tick kept");
    assert.equal(kept[edit].runSource, EDITED);
    assert.equal(kept[edit - 1].runSource, SOURCE);
    assert.equal(kept.at(-1)?.run, b.run);
    s.close();
});

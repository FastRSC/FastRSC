import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {spentIn, type TickUse} from "../game/cpu.ts";
import {nodeWorldSource, worldTest} from "../game/nodeWorld.ts";
import {LabSession, oneFile} from "../game/session.ts";
import {compileModules} from "./modules.ts";
import {byFunction, byLine, callName, flame, flatten, readProfile, timeline} from "./profile.ts";

void test("a game call is named as its code names it, its arguments left out", () => {
    assert.equal(callName("bot.inventory"), "bot.inventory");
    assert.equal(callName("slot.def"), "slot.def");
    assert.equal(callName("bot.nearest(TREES, {within: 8})\n        .distance"), "bot.nearest().distance");
    assert.equal(callName("bot.walkTo(x, y)"), "bot.walkTo");
    assert.equal(callName("bot.inventory[0].amount"), "bot.inventory[].amount");
});

void worldTest("each tick's profile adds up to what it spent, by line, in time and as a flame graph", async () => {
    const source = readFileSync(new URL("../scripts/stallthief.ts", import.meta.url), "utf8");
    const {files, entry} = oneFile(source);
    const compiled = compileModules(files, entry);
    assert.ok(compiled.ok, "the script compiled");
    const program = compiled.program;
    const s = await LabSession.start(nodeWorldSource(), {seed: "8124017733", files, bots: [{name: "Thief", entry}]});
    try {
        const b = s.bot("Thief");
        assert.ok(b);
        let profiled = 0;
        for (let t = 0; t < 80; t++) {
            await s.step();
            const use: TickUse | undefined = b.uses.at(-1);
            const r = use === undefined ? null : b.ticks.at(use.tick);
            if (!use || !r?.profile) continue;
            profiled++;
            const nodes = readProfile(r.profile);
            assert.ok(nodes.length > 0, `tick ${String(use.tick)}: the profile has its nodes`);
            const root = nodes[0];
            assert.equal(root.kind, "call");
            assert.equal(root.fn, "onTick");
            const rows = byLine(nodes, program, use);
            assert.equal(
                rows.reduce((n, row) => n + row.units, 0),
                spentIn(use),
                `tick ${String(use.tick)}: the lines add up to what it spent`,
            );
            for (let i = 1; i < rows.length; i++) assert.ok(rows[i - 1].units >= rows[i].units, "biggest first");
            for (const row of rows.filter((x) => x.place)) {
                assert.ok(row.code.length > 0, "a line's code");
            }
            const frames = timeline(nodes, program);
            assert.ok(frames.every((f) => f.x >= 0 && f.x + f.w <= root.stop && f.depth >= 0));
            assert.equal(frames[0].total, root.stop - root.start);
            const f = flame(nodes, program);
            assert.equal(f.total, root.stop - root.start, "the flame graph is onTick's");
            for (const fr of flatten(f)) {
                const within = fr.children.reduce((n, c) => n + c.total, 0);
                assert.equal(fr.self, fr.total - within, `${fr.label}: its own is what its frames within leave`);
            }
            const fns = byFunction(nodes, program);
            assert.equal(fns.find((x) => x.name === "onTick")?.total, root.stop - root.start);
            assert.equal(
                fns.reduce((n, x) => n + x.self, 0),
                root.stop - root.start,
                "the functions' own add up to onTick's call",
            );
        }
        assert.ok(profiled > 5, `ticks profiled: ${String(profiled)}`);
    } finally {
        s.close();
    }
});

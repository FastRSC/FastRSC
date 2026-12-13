// A paused run's edits of the bot's character: each made at the tick boundary the run is paused at and shown at once,
// to the panel and to the bot's own client, with no tick taken; the script's first tick on resuming reads them.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {walkCommand} from "../../../world/play/walk.ts";
import {REALMS} from "../lang/api.ts";
import {compile} from "../lang/compiler.ts";
import type {Compiled} from "../lang/ir.ts";
import type {StaffEdit} from "../../../staff/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession} from "./session.ts";

const LIBRARY = ((r) => {
    if (!r.ok) throw new Error("the library does not compile");
    return r.program;
})(compile(readFileSync(new URL("../scripts/library.ts", import.meta.url), "utf8"), null)) satisfies Compiled;

/** Stands still, keeping what it reads of itself. */
const READER = `let x = 0;
let y = 0;
let attack = 0;
let coins = 0;
export function onTick(): Action {
    x = bot.x;
    y = bot.y;
    attack = bot.level("Attack");
    coins = bot.count(ItemId.COINS);
    return idle();
}
`;

const COINS = 10;
const ATTACK = 0;
const BLACK_KNIGHTS_FORTRESS = 0;

for (const realm of REALMS) {
    void worldTest(
        `a paused run's edits show at once, and the script reads them on resuming, on ${realm}`,
        async () => {
            const s = await LabSession.start(nodeWorldSource(realm), {seed: "11", source: READER}, LIBRARY);
            await s.step();
            await s.step();
            const c = s.bot.client;
            const v = c.view;
            const w = c.world;
            assert.ok(v && w, "logged in");
            const from = {x: v.self.x, y: v.self.y};
            assert.deepEqual({x: s.script.state.x, y: s.script.state.y}, from, "the script read where it stands");

            // A tile it could walk to, 5 to 8 tiles off.
            let to: {x: number; y: number} | null = null;
            for (let d = 5; d <= 8 && to === null; d++)
                for (const [dx, dy] of [
                    [d, 0],
                    [-d, 0],
                    [0, d],
                    [0, -d],
                ]) {
                    const t = {x: from.x + dx, y: from.y + dy};
                    if (walkCommand(w, {kind: "tile", x: t.x, z: t.y})) {
                        to = t;
                        break;
                    }
                }
            assert.ok(to, "a tile near to move to");

            const tick = s.tick;
            const clientTick = c.tick;
            const edits: StaffEdit[] = [
                {kind: "stat", skill: ATTACK, current: 37, max: 37},
                {kind: "location", x: to.x, y: to.y},
                {kind: "spawn", to: "inventory", item: COINS, noted: false, amount: 50},
                {kind: "quest", quest: BLACK_KNIGHTS_FORTRESS, stage: 1},
            ];
            // As the worker makes each while paused: the page's edit, made at once.
            for (const [i, edit] of edits.entries()) {
                assert.equal(s.input({k: "character", n: i + 1, edit}), null);
                await s.applyInputs();
            }
            assert.deepEqual(
                s.answers().map((a) => a.refused),
                edits.map(() => null),
                "each made",
            );
            assert.equal(s.tick, tick, "no world tick taken");
            assert.equal(c.tick, clientTick, "no client tick taken");
            assert.deepEqual(
                s.log.map((l) => l.tick),
                edits.map(() => tick),
                "each logged at the boundary",
            );

            // The panel: the world's character.
            const ch = await s.character();
            assert.ok(ch);
            assert.deepEqual({x: ch.x, y: ch.y}, to, "the world's tile");
            assert.deepEqual(ch.skills[ATTACK], {...ch.skills[ATTACK], current: 37, max: 37});
            assert.equal(ch.inventory.find((h) => h.item === COINS)?.amount, 50);
            assert.equal(ch.quests.find((q) => q.id === BLACK_KNIGHTS_FORTRESS)?.stage, 1);

            // The bot's client: its view, which the map draws and the script reads, and its client world, which it walks by.
            assert.deepEqual({x: v.self.x, y: v.self.y}, to, "the client's own tile");
            assert.deepEqual(
                {x: w.midRegionBaseX + w.playerLocalX, y: w.midRegionBaseZ + w.playerLocalZ},
                to,
                "the client world's tile",
            );
            assert.equal(v.client.stats?.current[ATTACK], 37, "the client's Attack");
            assert.equal(v.client.stats.base[ATTACK], 37, "the client's base Attack");
            assert.equal(c.held().inventory.find((h) => h.id === COINS)?.amount, 50, "the client's coins");
            assert.equal(
                v.client.quests?.find((q) => q.id === BLACK_KNIGHTS_FORTRESS)?.stage,
                1,
                "the client's quest stage",
            );
            assert.ok(
                s.bot.log.some((l) => l.server && l.text.includes("teleported")),
                "the teleport's line in the bot's log",
            );

            // Resumed: the script's first tick reads it all.
            await s.step();
            assert.equal(s.tick, tick + 1);
            assert.deepEqual(
                {x: s.script.state.x, y: s.script.state.y, attack: s.script.state.attack, coins: s.script.state.coins},
                {...to, attack: 37, coins: 50},
                "what the script read on its first tick",
            );
        },
    );
}

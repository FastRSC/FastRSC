// A paused run's edits of a bot's character, and an NPC spawned: each made at the tick boundary the run is paused at and
// shown at once, to the panel and to what the bot's engine has of the world, with no tick taken; the script's first tick
// on resuming reads them.
import assert from "node:assert/strict";
import {REALMS} from "../lang/api.ts";
import type {StaffEdit} from "../../../staff/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, oneFile} from "./session.ts";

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
            const s = await LabSession.start(nodeWorldSource(realm), {
                seed: "11",
                ...oneFile(READER),
                bots: [{name: "Reader", entry: "script.ts"}],
            });
            await s.step();
            await s.step();
            const b = s.bot("Reader");
            const r = b?.report;
            assert.ok(b && r?.inWorld, "logged in");
            const from = {x: r.at[0], y: r.at[1]};
            assert.deepEqual(
                {x: Number(b.state["script.ts#x"]), y: Number(b.state["script.ts#y"])},
                from,
                "the script read where it stands",
            );

            const to = {x: from.x + 3, y: from.y};
            const tick = s.tick;
            const edits: StaffEdit[] = [
                {kind: "stat", skill: ATTACK, current: 37, max: 37},
                {kind: "location", x: to.x, y: to.y},
                {kind: "spawn", to: "inventory", item: COINS, noted: false, amount: 50},
                {kind: "quest", quest: BLACK_KNIGHTS_FORTRESS, stage: 1},
            ];
            // As the worker makes each while paused: the page's edit, made at once.
            for (const [i, edit] of edits.entries()) {
                assert.equal(s.input({k: "character", name: "Reader", n: i + 1, edit}), null);
                await s.applyInputs();
            }
            assert.deepEqual(
                s.answers("Reader").map((a) => a.refused),
                edits.map(() => null),
                "each made",
            );
            assert.equal(s.tick, tick, "no world tick taken");

            // The panel: the world's character.
            const ch = await s.character("Reader");
            assert.ok(ch);
            assert.deepEqual({x: ch.x, y: ch.y}, to, "the world's tile");
            assert.deepEqual(ch.skills[ATTACK], {...ch.skills[ATTACK], current: 37, max: 37});
            assert.equal(ch.inventory.find((h) => h.item === COINS)?.amount, 50);
            assert.equal(ch.quests.find((q) => q.id === BLACK_KNIGHTS_FORTRESS)?.stage, 1);

            // The bot's engine: what the map draws and the script reads.
            const shown = b.report;
            assert.ok(shown);
            assert.deepEqual({x: shown.at[0], y: shown.at[1]}, to, "the engine's own tile");
            assert.deepEqual(shown.levels[ATTACK], [37, 37], "the engine's Attack");
            assert.equal(shown.inventory.find(([id]) => id === COINS)?.[1], 50, "the engine's coins");
            assert.ok(
                b.log.some((l) => l.server && l.text.includes("teleported")),
                "the teleport's line in the bot's log",
            );

            // Resumed: the script's first tick reads it all.
            await s.step();
            assert.equal(s.tick, tick + 1);
            assert.deepEqual(
                {
                    x: Number(b.state["script.ts#x"]),
                    y: Number(b.state["script.ts#y"]),
                    attack: Number(b.state["script.ts#attack"]),
                    coins: Number(b.state["script.ts#coins"]),
                },
                {...to, attack: 37, coins: 50},
                "what the script read on its first tick",
            );
            s.close();
        },
    );
}

/** A chicken (NpcDefs.json, id 3). */
const CHICKEN = 3;

void worldTest(
    "an NPC spawned while the run is paused is in the bot's view at once, and stays on the next tick",
    async () => {
        const s = await LabSession.start(nodeWorldSource("radium"), {
            seed: "12",
            ...oneFile(READER),
            bots: [{name: "Reader", entry: "script.ts"}],
        });
        await s.step();
        const b = s.bot("Reader");
        const r = b?.report;
        assert.ok(b && r?.inWorld, "logged in");
        const at = {x: r.at[0], y: r.at[1] + 2};
        const chickens = () => (b.report?.view?.npcs ?? []).filter(([, id]) => id === CHICKEN);
        const before = chickens().length;
        const tick = s.tick;
        assert.equal(s.input({k: "poke", name: "Reader", poke: {k: "spawnNpc", id: CHICKEN, ...at}}), null);
        await s.applyInputs();
        assert.equal(s.tick, tick, "no world tick taken");
        const spawned = chickens().filter(([, , x, y]) => x === at.x && y === at.y);
        assert.equal(spawned.length, 1, `the chicken in view: ${JSON.stringify(b.report?.view?.npcs)}`);
        assert.equal(chickens().length, before + 1);
        await s.step();
        assert.ok(
            chickens().some(([i]) => i === spawned[0][0]),
            `the same chicken a tick on: ${JSON.stringify(b.report?.view?.npcs)}`,
        );
        s.close();
    },
);

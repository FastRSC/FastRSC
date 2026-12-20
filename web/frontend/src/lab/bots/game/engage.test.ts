// A script's actions on things as the lab sends them through the walker's engage (lab.ts `commands`), on Radium, which
// does not batch: a willow clicked from afar is walked toward with the click riding the walk; clicked from beside it, a
// walk onto the bot's own tile goes ahead of the click; a jug on a Lumbridge table is taken from beside the table.
import assert from "node:assert/strict";
import {before} from "node:test";
import {itemId} from "../gamedata/index.ts";
import {defValue} from "../lang/value.ts";
import type {Ref} from "../world.ts";
import {clientView} from "./facts.ts";
import type {LabBot, Setup} from "./lab.ts";
import {bootLabWorld, NO_WORLD, worldTest} from "./nodeWorld.ts";
import {Stage} from "./stage.ts";
import type {Command} from "../../../world/stock/model.ts";

let stage: Stage;
before(async () => {
    if (!NO_WORLD) stage = await Stage.of(await bootLabWorld("radium"));
});
let bots = 0;

/** Seers' Village's willow west of the others, 2×2 from its anchor. */
const WILLOW = {x: 509, y: 439, id: 307};
/** A Lumbridge house's table, a jug spawned on it. */
const TABLE = {x: 133, y: 661};

async function staged(setup: Omit<Setup, "name">, body: (b: LabBot) => void): Promise<void> {
    await stage.act(async () => {
        bots++;
        const b = await stage.join({...setup, name: `Engage${String(bots)}`});
        try {
            body(b);
        } finally {
            stage.leave(b);
        }
    });
}

const view = (b: LabBot) => clientView(b.client, b.refs, b.followed);

/** What the bot sends this tick for `p`. */
function sent(b: LabBot, p: Parameters<LabBot["commands"]>[0]): Command[] {
    const out = b.commands(p, view(b).of);
    if (typeof out === "string") assert.fail(out);
    return out;
}

const willow = (b: LabBot) => view(b).me("sceneryAt", [WILLOW.x, WILLOW.y, defValue("scenery", WILLOW.id)]) as Ref;

void worldTest("a willow clicked from afar is walked toward, the click riding the walk", async () => {
    await staged({x: 505, y: 441}, (b) => {
        const out = sent(b, {k: "interact", ref: willow(b), op: 1});
        assert.deepEqual(
            out.map((c) => c.kind),
            ["walk_waypoints", "object_command1"],
        );
        const [walk, click] = out;
        assert.ok(walk.kind === "walk_waypoints" && (walk.x !== 505 || walk.z !== 441), "a step off the bot's tile");
        assert.deepEqual(click, {kind: "object_command1", x: WILLOW.x, z: WILLOW.y});
    });
});

void worldTest("a willow clicked from beside it is clicked behind a walk onto the bot's own tile", async () => {
    await staged({x: 508, y: 439}, (b) => {
        assert.deepEqual(sent(b, {k: "interact", ref: willow(b), op: 1}), [
            {kind: "walk_waypoints", x: 508, z: 439, steps: []},
            {kind: "object_command1", x: WILLOW.x, z: WILLOW.y},
        ]);
    });
});

void worldTest("a jug on a table is taken from beside the table, with no walk", async () => {
    await staged({x: TABLE.x, y: TABLE.y + 1}, (b) => {
        const jug = itemId("jug");
        const items = view(b).me("groundItems", []) as Ref[];
        const on = items.find((r) => {
            const of = (name: string) => view(b).of(r, name, null);
            return of("x") === TABLE.x && of("y") === TABLE.y && (of("def") as Ref).id === jug;
        });
        assert.ok(on, "the jug on the table");
        assert.ok((view(b).me("sceneryAt", [TABLE.x, TABLE.y]) as Ref).id >= 0, "the table under it");
        assert.deepEqual(sent(b, {k: "take", ref: on}), [{kind: "ground_take", x: TABLE.x, z: TABLE.y, id: jug}]);
    });
});

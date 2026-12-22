// The nearest lookups among Seers' Village's willows and Lumbridge's goblins, as a script asks them: the nearest is the
// one the fewest steps away, as a click on it walks, and of those as near, the one the bot last acted on; an NPC in a
// fight or not, as asked.
import assert from "node:assert/strict";
import type {Files} from "../lang/modules.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, type LabBot} from "./session.ts";

/** At `x, y`, woodcutting 99, a rune axe wielded, the Attack it takes. */
const chopper = (x: number, y: number) => `export const scriptConfig: ScriptConfig = {
    lab: {
        start: {x: ${String(x)}, y: ${String(y)}},
        stats: {Woodcut: 99, Attack: 40},
        inventory: [{item: ItemId.RUNE_AXE, amount: 1, worn: true}],
    },
};
`;

/** A fighter's levels, which the goblins leave be. */
const fighter = (x: number, y: number) => `export const scriptConfig: ScriptConfig = {
    lab: {start: {x: ${String(x)}, y: ${String(y)}}, stats: {Attack: 40, Defense: 40, Strength: 40, Hits: 40}},
};
const GOBLINS = [NpcId.GOBLIN_LVL7, NpcId.GOBLIN_LVL13];
`;

/** A run of `bots`, each its name and its script's text, seeded alike. */
async function run(bots: Record<string, string>): Promise<LabSession> {
    const files: Files = new Map(Object.entries(bots).map(([name, src]) => [`${name}.ts`, src]));
    return LabSession.start(nodeWorldSource(), {
        seed: "3",
        files,
        bots: Object.keys(bots).map((name) => ({name, entry: `${name}.ts`})),
    });
}

/** The variable `name` of `b`'s script, as its text. */
const v = (b: LabBot, name: string) => b.state[`${b.entry}#${name}`];
/** The tile two of `b`'s variables hold. */
const tile = (b: LabBot, x: string, y: string) => `${v(b, x)}, ${v(b, y)}`;

async function stepUntil(s: LabSession, until: () => boolean, max: number): Promise<boolean> {
    for (let i = 0; i < max && !until(); i++) await s.step();
    return until();
}
/** Whether `b`'s variable `name` was written past its start of -1. */
const set = (b: LabBot, name: string) => `${b.entry}#${name}` in b.state && v(b, name) !== "-1";

void worldTest("a tree three tiles off across Lumbridge's fence is farther than one three steps away", async () => {
    const s = await run({
        Near: `${chopper(124, 639)}
let across = -1;
let ax = -1;
let ay = -1;
let bx = -1;
let by = -1;
let nx = -1;
let ny = -1;
export function onTick(): Action {
    const a = bot.sceneryAt(122, 636);
    const b = bot.sceneryAt(127, 637);
    if (!a || !b) return idle();
    across = a.distance;
    ax = a.x;
    ay = a.y;
    bx = b.x;
    by = b.y;
    const n = bot.nearestScenery([a.def, b.def]);
    nx = n ? n.x : -2;
    ny = n ? n.y : -2;
    return idle();
}
`,
    });
    const b = s.bot("Near");
    assert.ok(b);
    assert.ok(await stepUntil(s, () => set(b, "nx"), 5), "asked");
    assert.equal(v(b, "across"), "3");
    assert.notEqual(tile(b, "ax", "ay"), tile(b, "bx", "by"), "two trees");
    assert.equal(tile(b, "nx", "ny"), tile(b, "bx", "by"), "the one three steps away");
    s.close();
});

void worldTest("a 2×2 willow beside the bot is nearer than one a step away whose corner is nearer", async () => {
    // West's east side is the bot's tile's west; South's corner is the bot's south-east neighbour, off its sides.
    const s = await run({
        Near: `${chopper(511, 440)}
let wx = -1;
let wy = -1;
let nx = -1;
let ny = -1;
export function onTick(): Action {
    const west = bot.sceneryAt(509, 439, SceneryId.TREE_WILLOW);
    const n = bot.nearestScenery(SceneryId.TREE_WILLOW);
    if (!west || !n) return idle();
    wx = west.x;
    wy = west.y;
    nx = n.x;
    ny = n.y;
    return idle();
}
`,
    });
    const b = s.bot("Near");
    assert.ok(b);
    assert.ok(await stepUntil(s, () => set(b, "nx"), 5), "asked");
    assert.equal(tile(b, "nx", "ny"), tile(b, "wx", "wy"));
    s.close();
});

void worldTest("of two willows beside the bot, the one it last chopped stays the nearest", async () => {
    // South's north side and North's south side, both a click away without a step: Near clicks North before it asks,
    // Asked, beside it, asks and clicks nothing. A question's own last answer comes before what the bot acted on.
    const s = await run({
        Near: `${chopper(513, 440)}
let ox = -1;
let oy = -1;
let nx = -1;
let ny = -1;
export function onTick(): Action {
    const north = bot.sceneryAt(513, 438, SceneryId.TREE_WILLOW);
    if (!north) return idle();
    if (ox < 0) {
        ox = north.x;
        oy = north.y;
        return bot.interact(north);
    }
    const n = bot.nearestScenery(SceneryId.TREE_WILLOW);
    nx = n ? n.x : -2;
    ny = n ? n.y : -2;
    return idle();
}
`,
        Asked: `${chopper(513, 440)}
let nx = -1;
let ny = -1;
export function onTick(): Action {
    const n = bot.nearestScenery(SceneryId.TREE_WILLOW);
    nx = n ? n.x : -2;
    ny = n ? n.y : -2;
    return idle();
}
`,
    });
    const b = s.bot("Near");
    const asked = s.bot("Asked");
    assert.ok(b && asked);
    assert.ok(await stepUntil(s, () => set(b, "nx") && set(asked, "nx"), 5), "asked");
    assert.notEqual(tile(asked, "nx", "ny"), tile(b, "ox", "oy"), "unasked, the other willow");
    assert.equal(tile(b, "nx", "ny"), tile(b, "ox", "oy"), "the one clicked is the nearest");
    s.close();
});

void worldTest("inCombat picks a goblin another player fights, or one no one does", async () => {
    // On open ground: (114, 634) is a tree's tile, which no bot stands on and no walk leaves.
    const s = await run({
        Nearfight: `${fighter(116, 634)}
let opp = -1;
let fought = -1;
let free = -1;
let mx = -1;
let my = -1;
export function onTick(): Action {
    mx = bot.x;
    my = bot.y;
    opp = bot.opponent ? bot.opponent.index : -1;
    const f = bot.nearestNpc(GOBLINS, {inCombat: true});
    const g = bot.nearestNpc(GOBLINS, {inCombat: false});
    fought = f ? f.index : -1;
    free = g ? g.index : -1;
    if (bot.inCombat) return idle();
    return g ? bot.attack(g) : idle();
}
`,
        Nearwatch: `${fighter(116, 636)}
let fought = -1;
let fx = -1;
let fy = -1;
let fc = false;
let free = -1;
let gc = true;
export function onTick(): Action {
    const f = bot.nearestNpc(GOBLINS, {inCombat: true});
    const g = bot.nearestNpc(GOBLINS, {inCombat: false});
    fought = f ? f.index : -1;
    fx = f ? f.x : -1;
    fy = f ? f.y : -1;
    fc = f ? f.inCombat : false;
    free = g ? g.index : -1;
    gc = g ? g.inCombat : true;
    return idle();
}
`,
    });
    const fighting = s.bot("Nearfight");
    const watcher = s.bot("Nearwatch");
    assert.ok(fighting && watcher);
    assert.ok(await stepUntil(s, () => Number(v(fighting, "opp")) >= 0, 40), "a fight starts");
    assert.ok(await stepUntil(s, () => Number(v(watcher, "fought")) >= 0, 3), "the watcher sees it");
    assert.ok(Number(v(watcher, "free")) >= 0, "a goblin of each");
    assert.equal(v(watcher, "fc"), "true");
    assert.equal(v(watcher, "gc"), "false");
    assert.equal(v(watcher, "fought"), v(fighting, "opp"), "the fighter's opponent");
    assert.equal(tile(watcher, "fx", "fy"), tile(fighting, "mx", "my"), "the one on the fighter's tile");
    // The fighter's own opponent is in a fight, its own.
    assert.equal(v(fighting, "fought"), v(fighting, "opp"));
    assert.notEqual(v(fighting, "free"), v(fighting, "opp"));
    s.close();
});

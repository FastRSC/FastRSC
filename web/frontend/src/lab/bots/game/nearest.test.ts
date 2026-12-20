// The nearest lookups among Seers' Village's willows and Lumbridge's goblins: the nearest is the one the fewest steps
// away, as a click on it walks, and of those as near, the one the bot last acted on; an NPC in a fight or not, as asked.
import assert from "node:assert/strict";
import {before, test} from "node:test";
import {itemId, named, SKILLS} from "../gamedata/index.ts";
import {compileModules} from "../lang/compiler.ts";
import {BUDGET} from "../lang/costs.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import {start} from "../lang/machine.ts";
import {defValue} from "../lang/value.ts";
import type {Ref} from "../world.ts";
import {KIMCHI_SCENERY_ROWS, SCENERY_ROWS} from "../gamedata/defs.ts";
import {clientView, routeViewOf, SCENERY_EXTENT} from "./facts.ts";
import type {LabBot, Script, Setup} from "./lab.ts";
import {bootLabWorld, NO_WORLD, worldTest} from "./nodeWorld.ts";
import {Stage} from "./stage.ts";

/** `src` compiled as a script alone. */
const alone = (src: string) => compileModules(new Map([["script.ts", src]]), "script.ts");

const WILLOW = 307;
/** Three of the willows, each 2×2 from its anchor. */
const WEST = {x: 509, y: 439};
const SOUTH = {x: 512, y: 441};
const NORTH = {x: 513, y: 438};

const CHOPPER = `export function onTick(): Action {
    const tree = bot.nearestScenery(SceneryId.TREE_WILLOW);
    return tree ? bot.interact(tree) : done();
}
`;

/** Walks onto the tile it stands on. */
const STOP = `export function onTick(): Action {
    return bot.walk(bot.x, bot.y);
}
`;

let stage: Stage;
before(async () => {
    if (!NO_WORLD) stage = await Stage.of(await bootLabWorld());
});
let bots = 0;

/** A fighter's levels, which the goblins leave be. */
const FIGHTER = Object.fromEntries(
    ["Attack", "Defense", "Strength", "Hits"].map((k) => [SKILLS.indexOf(k as never), 40]),
);
const GOBLINS = named("npc", "Goblin").map((id) => defValue("npc", id));

/** Attacks the nearest goblin no one is fighting, once. */
const ATTACKER = `export function onTick(): Action {
    if (bot.inCombat) return done();
    const goblin = bot.nearestNpc([NpcId.GOBLIN_LVL7, NpcId.GOBLIN_LVL13], {inCombat: false});
    return goblin ? bot.attack(goblin) : done();
}
`;

async function staged(setup: Omit<Setup, "name">, body: (b: LabBot) => Promise<void> | void): Promise<void> {
    await stage.act(async () => {
        bots++;
        const b = await stage.join({...setup, name: `Near${String(bots)}`});
        try {
            await body(b);
        } finally {
            stage.leave(b);
        }
    });
}

/** At `at`, woodcutting 99, a rune axe wielded. */
const chopper = (at: {x: number; y: number}): Omit<Setup, "name"> => ({
    ...at,
    levels: {[SKILLS.indexOf("Woodcut")]: 99},
    inventory: [{id: itemId("rune Axe"), amount: 1, w: true}],
});

function scriptOf(src: string, b: LabBot): Script {
    const r = alone(src);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    const program: Compiled = r.program;
    return {
        program,
        ...start(program, hostOf(clientView(b.client, b.refs, b.followed), b.client.realm)),
    };
}

const view = (b: LabBot) => clientView(b.client, b.refs, b.followed);
const nearestWillow = (b: LabBot) => view(b).me("nearestScenery", [defValue("scenery", WILLOW)]) as Ref;
const willowAt = (b: LabBot, at: {x: number; y: number}) =>
    view(b).me("sceneryAt", [at.x, at.y, defValue("scenery", WILLOW)]) as Ref;
const standing = (b: LabBot, at: {x: number; y: number}) => willowAt(b, at).id >= 0;
const where = (b: LabBot) => `${String(b.client.view?.self.x)}, ${String(b.client.view?.self.y)}`;

async function stepUntil(s: Script, b: LabBot, until: () => boolean, max: number): Promise<boolean> {
    for (let i = 0; i < max && !until(); i++) {
        b.step(s, (bytes) => stage.world.send(b.client.conn, bytes));
        await stage.next();
    }
    return until();
}

/** World ticks, nothing sent, until `until` holds, at most `max`; whether it came to hold. */
async function waitUntil(until: () => boolean, max: number): Promise<boolean> {
    for (let i = 0; i < max && !until(); i++) await stage.next();
    return until();
}

void worldTest("a tree three tiles off across Lumbridge's fence is farther than one three steps away", async () => {
    await staged(chopper({x: 124, y: 639}), (b) => {
        const v = view(b);
        const at = (x: number, y: number) => v.me("sceneryAt", [x, y]) as Ref;
        const across = at(122, 636);
        const trees = [v.of(across, "def", null), v.of(at(127, 637), "def", null)];
        assert.equal(v.of(across, "distance", null), 3);
        assert.deepEqual(v.me("nearestScenery", [trees]), at(127, 637));
    });
});

void worldTest(
    "a question asked again in the tick answers as it did, no search made; the next tick searches",
    async () => {
        await staged(chopper({x: 511, y: 440}), async (b) => {
            const asked = () => {
                const host = hostOf(view(b), b.client.realm);
                let charged = 0;
                host.meter?.({left: () => BUDGET, charge: (u) => (charged += u), fault: (m) => assert.fail(m)});
                const first = host.bot("nearestScenery", [defValue("scenery", WILLOW)]);
                const searched = charged;
                const again = host.bot("nearestScenery", [defValue("scenery", WILLOW)]);
                return {first, again, searched, more: charged - searched};
            };
            const now = asked();
            assert.ok(now.searched > 0, "the first searched");
            assert.equal(now.more, 0, "the second charged nothing");
            assert.deepEqual(now.again, now.first);
            await stage.next();
            assert.ok(asked().searched > 0, "searched again the next tick");
        });
    },
);

void worldTest("a 2×2 willow beside the bot is nearer than one a step away whose corner is nearer", async () => {
    // West's east side is the bot's tile's west; South's corner is the bot's south-east neighbour, off its sides.
    await staged(chopper({x: 511, y: 440}), (b) => {
        assert.deepEqual(nearestWillow(b), willowAt(b, WEST));
    });
});

void worldTest("of two willows beside the bot, the one it last chopped stays the nearest", async () => {
    // South's north side and North's south side, both a click away without a step.
    await staged(chopper({x: 513, y: 440}), async (b) => {
        const s = scriptOf(
            `export function onTick(): Action {
    return bot.interact(bot.sceneryAt(${String(NORTH.x)}, ${String(NORTH.y)}, SceneryId.TREE_WILLOW)!);
}
`,
            b,
        );
        await stepUntil(s, b, () => false, 1);
        assert.deepEqual(nearestWillow(b), willowAt(b, NORTH));
    });
});

/** Whether the bot stands on a tile along a side of the 2×2 willow at `w`, not off a corner of it. */
function beside(b: LabBot, w: {x: number; y: number}): boolean {
    const me = b.client.view?.self;
    if (!me) return false;
    const [dx, dy] = [
        me.x < w.x ? w.x - me.x : Math.max(0, me.x - w.x - 1),
        me.y < w.y ? w.y - me.y : Math.max(0, me.y - w.y - 1),
    ];
    return dx + dy === 1;
}

void worldTest("a chopper moved on to the next willow keeps it when the first grows back", async (t) => {
    // Beside South's west side, and off West's corner: West is chopped from a step away.
    await staged(chopper({x: 511, y: 442}), async (b) => {
        const s = scriptOf(CHOPPER, b);
        assert.deepEqual(nearestWillow(b), willowAt(b, SOUTH), "chops the willow beside it first");
        assert.ok(await stepUntil(s, b, () => !standing(b, SOUTH), 2000), "South falls");
        assert.ok(
            await stepUntil(s, b, () => b.client.view?.self.x !== 511 || b.client.view.self.y !== 442, 20),
            "moves on",
        );
        const moved = where(b);
        assert.deepEqual(nearestWillow(b), willowAt(b, WEST), `beside West at ${moved}`);
        // West left standing while South grows back: a walk onto its own tile ends the bot's batch.
        assert.ok(await stepUntil(scriptOf(STOP, b), b, () => b.run?.sent.length === 1, 1));
        assert.ok(await waitUntil(() => standing(b, SOUTH), 2000), "South grows back");
        assert.ok(standing(b, WEST), "West still stands as South grows back");
        t.diagnostic(`moved to ${moved}; South back at tick ${String(b.tick)}`);
        // The walk to West ends on the first tile the server chops it from, which may be off its corner (the hosted
        // walker's, as a hosted bot's): beside West the bot keeps it; off its corner and beside South, South is the
        // nearer again (the test above).
        if (beside(b, WEST) || !beside(b, SOUTH)) {
            assert.deepEqual(nearestWillow(b), willowAt(b, WEST), `keeps West, at ${where(b)}`);
            await stepUntil(s, b, () => false, 3);
            assert.ok(where(b) === moved || !standing(b, WEST), `stays beside West, at ${where(b)}`);
        } else {
            assert.deepEqual(nearestWillow(b), willowAt(b, SOUTH), `beside South, off West's corner at ${where(b)}`);
        }
    });
});

void worldTest("inCombat picks a goblin another player fights, or one no one does; neither, the nearer", async () => {
    await stage.act(async () => {
        // On open ground: (114, 634) is a tree's tile, which no bot stands on and no walk leaves.
        const fighter = await stage.join({name: "Nearfight", x: 116, y: 634, levels: FIGHTER});
        const watcher = await stage.join({name: "Nearwatch", x: 116, y: 636, levels: FIGHTER});
        try {
            assert.ok(
                await stepUntil(
                    scriptOf(ATTACKER, fighter),
                    fighter,
                    () => view(fighter).me("inCombat", null) === true,
                    40,
                ),
                "a fight starts",
            );
            const v = view(watcher);
            const near = (options: unknown[]) => v.me("nearestNpc", [GOBLINS, ...options]) as Ref;
            const fought = near([undefined, true]);
            const free = near([undefined, false]);
            assert.ok(fought.id >= 0 && free.id >= 0, "a goblin of each");
            assert.equal(v.of(fought, "inCombat", null), true);
            assert.equal(v.of(free, "inCombat", null), false);
            assert.deepEqual(v.of(fought, "x", null), view(fighter).me("x", null), "the one on the fighter's tile");
            const routes = watcher.followed.routes;
            if (typeof routes === "string") assert.fail(routes);
            const rv = routeViewOf(watcher.client, watcher.refs, watcher.followed);
            // The walker's steps to talk to the goblin, as the lookup searches.
            const steps = (r: Ref) => {
                const index = Number(watcher.refs.key(r.id)?.slice(1));
                const target = {kind: "npc", index} as const;
                const engage = {target, act: {kind: "melee"}, breaksOff: false} as const;
                return routes.walker.nearest(rv.seen(), rv.npcs, [engage], 48, -1).found?.steps ?? Infinity;
            };
            const either = near([]);
            const nearer = steps(fought) < steps(free) ? fought : steps(free) < steps(fought) ? free : either;
            assert.deepEqual(
                either,
                nearer,
                `${String(steps(fought))} steps to the fought one, ${String(steps(free))} to the free one`,
            );
            // The fighter's own opponent is in a fight, its own.
            const own = view(fighter);
            const opponent = own.me("opponent", null) as Ref;
            assert.ok(opponent.id >= 0, "the fighter has an opponent");
            assert.notDeepEqual(own.me("nearestNpc", [GOBLINS, undefined, false]), opponent);
            assert.deepEqual(own.me("nearestNpc", [GOBLINS, undefined, true]), opponent);
        } finally {
            stage.leave(fighter);
            stage.leave(watcher);
        }
    });
});

void test("no scenery's footprint spans more than SCENERY_EXTENT, which a nearest answer's key reads locs within", () => {
    const rows = [...SCENERY_ROWS, ...KIMCHI_SCENERY_ROWS.map(([, r]) => r)];
    assert.ok(rows.every(([, , , w, h]) => Math.max(w, h) <= SCENERY_EXTENT));
});

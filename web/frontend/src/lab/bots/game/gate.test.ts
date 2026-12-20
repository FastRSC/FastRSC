// The lab's skip (lab.ts `stepped`, the runtime's watch over the view's inputs): a tick the watch would skip, run all
// the same, decides as the run before it did.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {before} from "node:test";
import {SKILLS} from "../gamedata/index.ts";
import {compileModules} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import {start} from "../lang/machine.ts";
import type {TickResult} from "../lang/value.ts";
import {clientView} from "./facts.ts";
import type {LabBot, Script, Setup} from "./lab.ts";
import {bootLabWorld, NO_WORLD, worldTest} from "./nodeWorld.ts";
import {BANK, ready, WILLOWS} from "./ready.ts";
import {Stage} from "./stage.ts";

let stage: Stage;
before(async () => {
    if (!NO_WORLD) stage = await Stage.of(await bootLabWorld());
});
let bots = 0;

function script(src: string, b: LabBot): Script {
    const r = compileModules(new Map([["script.ts", src]]), "script.ts");
    if (!r.ok) assert.fail(r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`).join("\n"));
    return {program: r.program, ...start(r.program, hostOf(clientView(b.client, b.refs, b.followed), b.client.realm))};
}

const decided = (r: TickResult | null) =>
    r && {sent: r.sent.map((x) => x.packet), changed: r.changed, error: r.error?.message ?? null};

/**
 * `ticks` game ticks of `src` run every tick, the world disturbed by `disturb`. A tick run only because every tick
 * is, nothing its last run read from having changed, must send what that run sent and write nothing. How many such;
 * and how many ticks a route's stretch was `followed`, the navigator stepped all the same and walking on along it.
 */
async function everyTick(
    setup: Omit<Setup, "name">,
    src: string,
    ticks: number,
    disturb: (b: LabBot, tick: number) => void = () => undefined,
): Promise<{same: number; woken: Map<string, number>; followed: number}> {
    let same = 0;
    let followed = 0;
    const woken = new Map<string, number>();
    await stage.act(async () => {
        bots++;
        const b = await stage.join({...setup, name: `Gate${String(bots)}`});
        try {
            const s = script(src, b);
            b.always = true;
            // A tick its route's stretch is followed steps the navigator all the same: it must walk on along it.
            if (typeof b.followed.routes !== "string") b.followed.routes.check = true;
            for (let t = 0; t < ticks && b.stopped === null; t++) {
                disturb(b, t);
                const last = decided(b.run);
                b.step(s, (bytes) => stage.world.send(b.client.conn, bytes));
                const why = b.evals.at(-1)?.why ?? "";
                if (why === "every tick") {
                    assert.deepEqual(
                        decided(b.run),
                        last,
                        `tick ${String(t)}: skipped, it would have decided otherwise`,
                    );
                    same++;
                } else woken.set(why, (woken.get(why) ?? 0) + 1);
                await stage.next();
            }
            assert.equal(b.stopped, null);
            const routes = b.followed.routes;
            if (typeof routes !== "string") followed = routes.followedChecked;
        } finally {
            stage.leave(b);
        }
    });
    return {same, woken, followed};
}

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (name: string) => readFileSync(new URL(name, SCRIPTS), "utf8");

void worldTest("a woodcutter's tick that the watch would skip decides as its last run did", async () => {
    const {same, woken} = await everyTick(ready(WILLOWS), source("woodcutter.ts"), 700);
    assert.ok(same > 200, `${String(same)} skipped; woken by ${JSON.stringify([...woken])}`);
});

void worldTest("so does one that starts at the bank with logs to put in it, and one teleported about", async () => {
    const banking = await everyTick(ready(BANK, 20), source("woodcutter.ts"), 300);
    assert.ok(banking.same > 20, `${String(banking.same)} skipped; woken by ${JSON.stringify([...banking.woken])}`);
    const moved = await everyTick(ready(WILLOWS), source("woodcutter.ts"), 400, (b, t) => {
        if (t % 90 === 60)
            stage.orderTeleport(b, t % 180 === 60 ? BANK.x : WILLOWS.x, t % 180 === 60 ? BANK.y : WILLOWS.y);
    });
    assert.ok(moved.same > 50, `${String(moved.same)} skipped; woken by ${JSON.stringify([...moved.woken])}`);
});

/** There and back by `walkTo`, from the bank by the willows to east of Varrock's gate: some 70 tiles each way. */
const PACER = `import {walkTo} from "@fastrsc/library";

let back = false;

export function onTick(): Action {
    if (bot.x == 560 && bot.y == 470) back = true;
    if (bot.x == ${String(BANK.x)} && bot.y == ${String(BANK.y)}) back = false;
    return back ? walkTo(${String(BANK.x)}, ${String(BANK.y)}) : walkTo(560, 470);
}`;

void worldTest("a walk along a route is skipped while the bot follows the stretch it was answered", async () => {
    const {same, woken, followed} = await everyTick(ready(BANK, 0), PACER, 320);
    // A run a packet of the walk and a few at each door and end, of some 280 ticks walking.
    assert.ok(same > 240, `${String(same)} skipped; woken by ${JSON.stringify([...woken])}`);
    assert.ok(followed > 240, `${String(followed)} followed`);
    assert.ok((woken.get("route") ?? 0) > 6, `woken by ${JSON.stringify([...woken])}`);
});

void worldTest("and one whose bot is taken off its stretch, or stopped on it, runs then", async () => {
    const {same, woken} = await everyTick(ready(BANK, 0), PACER, 300, (b, t) => {
        const me = b.client.view?.self;
        if (!me) return;
        // Set down three tiles off where it walks, and back where it stands: off its stretch, and on it not walking.
        if (t % 40 === 15) stage.orderTeleport(b, me.x, me.y + 3);
        if (t % 40 === 30) stage.orderTeleport(b, me.x, me.y);
    });
    assert.ok(same > 100, `${String(same)} skipped; woken by ${JSON.stringify([...woken])}`);
    assert.ok((woken.get("route") ?? 0) > 14, `woken by ${JSON.stringify([...woken])}`);
});

void worldTest("a test of the bot's own facts wakes it only when what it comes to changes", async () => {
    // The library's toldToMove and lowHP: the tick each step is taken, and the levels, read as what the test comes to.
    const src = PACER.replace(
        "export function onTick(): Action {",
        `export function onTick(): Action {
    if (bot.idleLogoutAt !== undefined) return idle();
    if (bot.level("Hits") * 2 < bot.maxLevel("Hits") || !bot.combatLevel) return idle();`,
    );
    const {same, woken} = await everyTick(ready(BANK, 0), src, 320);
    assert.ok(same > 230, `${String(same)} skipped; woken by ${JSON.stringify([...woken])}`);
    // The levels once, as the client is first told them.
    for (const why of ["idle logout at", "moved at", "heard at", "combat level"])
        assert.equal(woken.get(why), undefined, `woken by ${JSON.stringify([...woken])}`);
    assert.ok((woken.get("level") ?? 0) <= 1, `woken by ${JSON.stringify([...woken])}`);
});

void worldTest("a wait on bot.now wakes on the tick it ends, the tick printed or not", async () => {
    const src = `let until = bot.now.after(40);

export function onTick(): Action {
    const line = \`at \${bot.now}\`;
    if (bot.now.isAfter(until)) until = bot.now.after(40);
    return line.length > 99 ? done() : idle();
}`;
    const {same, woken} = await everyTick(ready(BANK, 0), src, 320);
    // Each 41 ticks, and the tick after for the variable it wrote.
    const now = woken.get("now") ?? 0;
    assert.ok(now >= 7 && now <= 9, `woken by ${JSON.stringify([...woken])}`);
    assert.ok(same > 290, `${String(same)} skipped; woken by ${JSON.stringify([...woken])}`);
});

/** Reads of every kind the view answers from a part of what the client holds, a number compared and a number used. */
const LOOKER = `export function onTick(): Action {
    let n = 0;
    const tree = bot.nearestScenery([SceneryId.TREE_WILLOW]);
    if (tree) n += tree.x + tree.distance;
    const npc = bot.nearestNpc([NpcId.BANKER]);
    if (npc && !npc.inCombat && npc.distance < 4) n += npc.x;
    for (const p of bot.players()) n += p.combatLevel;
    for (const g of bot.groundItems()) n += g.distance;
    for (const s of bot.inventory) n += s.amount;
    if (bot.fatigue > 90 || bot.level("hits") < 5) n += 1;
    if (bot.reachable(bot.x + 1, bot.y) && !bot.blocked(bot.x, bot.y + 1)) n += 2;
    if (bot.heardAt("tired") !== undefined) n += 4;
    n += bot.count([ItemId.COINS]) + bot.freeSlots + bot.messages.length;
    return n % 2 === 0 ? bot.walk(bot.x, bot.y) : idle();
}`;

void worldTest("and a script that reads of all the view holds, its bot moved and given things", async () => {
    const {same, woken} = await everyTick(ready(WILLOWS), LOOKER, 400, (b, t) => {
        if (t % 50 === 20) stage.orderTeleport(b, WILLOWS.x + (t % 100 === 20 ? 3 : 0), WILLOWS.y);
        if (t % 70 === 30) stage.orderCoins(b, 5);
    });
    assert.ok(same > 20, `${String(same)} skipped; woken by ${JSON.stringify([...woken])}`);
    assert.ok(woken.size > 2, `woken by ${JSON.stringify([...woken])}`);
});

/**
 * A goblin fighter that buries its bones: `nearest*` over goblins that wander and fight, and over the bones they drop,
 * read each tick.
 */
const GOBLINER = `export function onTick(): Action {
    if (bot.inCombat) return idle();
    const bones = bot.nearestGroundItem([ItemId.BONES]);
    if (bones && bones.distance < 3) return bot.take(bones);
    const carried = bot.item(ItemId.BONES);
    if (carried) return bot.itemCommand(carried);
    const goblin = bot.nearestNpc([NpcId.GOBLIN_LVL7, NpcId.GOBLIN_LVL13], {inCombat: false});
    return goblin ? bot.attack(goblin) : idle();
}`;

void worldTest("a fighter among wandering goblins and their bones decides as its last run did", async () => {
    const levels = Object.fromEntries(
        ["Attack", "Defense", "Strength", "Hits"].map((k) => [SKILLS.indexOf(k as never), 40]),
    );
    const {same, woken} = await everyTick({x: 116, y: 634, levels}, GOBLINER, 400);
    assert.ok(same > 100, `${String(same)} skipped; woken by ${JSON.stringify([...woken])}`);
    assert.ok(woken.has("nearest npc") && woken.has("nearest ground item"), `woken by ${JSON.stringify([...woken])}`);
});

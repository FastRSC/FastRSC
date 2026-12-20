// The view's tables (viewTables.ts) in the real world: what they hold against each bot's client, the lookups that
// read them, and seenBy's groups against separate calls.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {itemId} from "../gamedata/index.ts";
import {compileModules} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import {start} from "../lang/machine.ts";
import {defValue} from "../lang/value.ts";
import type {Ref} from "../world.ts";
import {clientView} from "./facts.ts";
import type {LabBot, LabWorld, Script, Setup} from "./lab.ts";
import {bootLabWorld, worldTest} from "./nodeWorld.ts";
import {startOf} from "./start.ts";
import {checkTables} from "./viewTables.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);

/** `src` compiled to run as `b`'s script. */
function scriptFor(b: LabBot, src: string): Script {
    const p = compileModules(new Map([["script.ts", src]]), "script.ts");
    if (!p.ok) throw new Error(p.errors.map((e) => e.message).join("\n"));
    const host = hostOf(clientView(b.client, b.refs, b.followed), b.client.realm);
    return {program: p.program, ...start(p.program, host)};
}

/** Two bots where the woodcutter starts, each logged in, the first given `extra` besides. */
async function two(world: LabWorld, extra: Setup["inventory"] = []): Promise<LabBot[]> {
    const src = readFileSync(new URL("woodcutter.ts", SCRIPTS), "utf8");
    const p = compileModules(new Map([["script.ts", src]]), "script.ts");
    if (!p.ok) throw new Error(p.errors.map((e) => e.message).join("\n"));
    const setup = startOf(p.program.config, "radium").setup;
    const inventory = [...(setup.inventory ?? []), ...extra];
    const bots = [world.join({name: "Labtables", ...setup, inventory}), world.join({name: "Labfriend", ...setup})];
    for (let i = 0; i < 20 && bots.some((b) => b.client.view === null); i++) await world.tick();
    for (let i = 0; i < 3; i++) await world.tick();
    return bots;
}

void worldTest(
    "the view tables hold what each bot's client holds; lookups and seenBy's groups read them",
    async (t) => {
        const world = await bootLabWorld("radium");
        const [a, b] = await two(world);
        for (const x of [a, b]) {
            const v = x.client.view;
            assert.ok(v);
            const parted = checkTables(v, world.tables.get());
            const said = parted.map((p) => `${p.kind} ${p.side} ${p.inside ? "inside" : "outside"} ${p.thing}`);
            t.diagnostic(`${x.client.name}: ${parted.length === 0 ? "the tables agree" : said.join("; ")}`);
            assert.deepEqual(parted, [], `${x.client.name}'s client against the tables`);
        }
        const v = clientView(a.client, a.refs, a.followed);
        const me = (fact: string, args: unknown[]) => v.me(fact, args);
        const npcs = me("npcs", []) as Ref[];
        assert.ok(npcs.length > 1, "NPCs in view");
        const index = (r: Ref) => v.of(r, "index", null) as number;
        const indices = npcs.map(index);
        assert.deepEqual(me("npc", [indices[0]]), npcs[0], "bot.npc by its index");
        assert.deepEqual(me("npc", [65000]), {kind: "npc", id: -1}, "no NPC of that index in view");
        const n = npcs[0];
        const at = {x: v.of(n, "x", null) as number, y: v.of(n, "y", null) as number};
        assert.ok(
            (me("npcsAt", [at.x, at.y]) as Ref[]).some((r) => r.id === n.id),
            "npcsAt its tile",
        );
        const def = v.of(n, "def", null);
        assert.deepEqual(me("nearestNpc", [def, undefined, undefined, [indices[0]]]), n, "nearestNpc of its index");
        const other = b.client.name;
        const players = me("players", []) as Ref[];
        assert.deepEqual(me("player", [other]), players[0], "bot.player by name");
        assert.deepEqual(me("player", ["Nobody"]), {kind: "player", id: -1}, "no one of that name");
        // Groups as one call answer as the calls of each, OR-ed.
        const tiles: number[][] = [];
        for (let dy = -6; dy <= 6; dy += 2) for (let dx = -6; dx <= 6; dx += 2) tiles.push([at.x + dx, at.y + dy]);
        const groups = [
            [undefined, [npcs[0]], 3],
            [def, undefined, 8],
            [undefined, [npcs[1]], undefined],
        ];
        // The tiles' list stands where `seenBy(x, y)` has its x, its y left undefined.
        const each = groups.map((g) => me("seenBy", [tiles, undefined, ...g]) as boolean[]);
        const all = me("seenBy", [tiles, undefined, ...groups.flat()]) as boolean[];
        assert.deepEqual(
            all,
            tiles.map((_, i) => each.some((s) => s[i])),
        );
        assert.ok(all.some((s) => s) && all.some((s) => !s), "some tiles seen, some not");
    },
);

void worldTest("a bot does not see another's drop until the server shows it to all, 100 ticks on", async (t) => {
    const world = await bootLabWorld("radium");
    const sword = itemId("Bronze Short Sword");
    const [a, b] = await two(world, [{id: sword, amount: 1}]);
    const drop = scriptFor(
        a,
        `export function onTick(): Action {
    const s = bot.item(ItemId.BRONZE_SHORT_SWORD);
    return s ? bot.drop(s) : done();
}
`,
    );
    const onGround = (x: LabBot) => x.client.view?.items.some((g) => g.id === sword) ?? false;
    for (let i = 0; i < 20 && !onGround(a); i++) await world.step(new Map([[a, drop]]));
    assert.ok(onGround(a), "the sword on the ground, its owner's client sent it");
    const swords = (x: LabBot) =>
        (clientView(x.client, x.refs, x.followed).me("groundItems", [defValue("item", sword)]) as Ref[]).length;
    assert.equal(swords(a), 1, "its owner sees it");
    assert.equal(swords(b), 0, "the other does not");
    const vb = b.client.view;
    assert.ok(vb);
    const held = checkTables(vb, world.tables.get());
    assert.deepEqual(
        held.map((p) => `${p.kind} ${p.side}`),
        ["ground server"],
        "the tables hold it within the other's view; the server's test held it back",
    );
    let ticks = 0;
    while (!onGround(b) && ticks < 120) {
        await world.tick();
        ticks++;
        assert.equal(swords(b), onGround(b) ? 1 : 0, "the other sees it as its client is sent it");
    }
    t.diagnostic(`the other's client sent it ${String(ticks)} ticks on`);
    assert.ok(onGround(b), "shown to all");
    assert.equal(ticks, 101, "past the 100 ticks its owner alone sees it");
    assert.deepEqual(checkTables(vb, world.tables.get()), [], "then the tables and the client agree");
});

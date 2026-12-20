// What a bot wears, on a world whose inventory keeps it (Radium) and on one with an equipment tab (Kimchi): what the
// lab shows, what the script reads, and its commands to wear and take off.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {itemId} from "../gamedata/index.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {compileModules} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import {start} from "../lang/machine.ts";
import {clientView} from "./facts.ts";
import type {Packet} from "../world.ts";
import type {LabBot, LabWorld, Script, Setup} from "./lab.ts";
import {bootLabWorld, worldTest} from "./nodeWorld.ts";
import {startOf} from "./start.ts";
import {BANK} from "./ready.ts";

/** `src` compiled as a script alone. */
const alone = (src: string) => compileModules(new Map([["script.ts", src]]), "script.ts");

const SCRIPTS = new URL("../scripts/", import.meta.url);

function compiled(src: string): Compiled {
    const r = alone(src);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

function scriptFor(b: LabBot, src: string): Script {
    const program = compiled(src);
    const host = hostOf(clientView(b.client, b.refs, b.followed), b.client.realm);
    return {program, ...start(program, host)};
}

/** Wears the sword carried. */
const WEAR = `export function onTick(): Action {
    const sword = bot.item(ItemId.BRONZE_SHORT_SWORD);
    return sword && !bot.wearing(ItemId.BRONZE_SHORT_SWORD) ? bot.equip(sword) : done();
}
`;

/** Takes off what it wears. */
const REMOVE = `export function onTick(): Action {
    for (const w of bot.worn) return bot.unequip(w);
    return done();
}
`;

const SWORD = itemId("Bronze Short Sword");
const AXE = itemId("Iron Axe");

async function joined(world: LabWorld, setup: Setup): Promise<LabBot> {
    const b = world.join(setup);
    for (let i = 0; i < 20 && b.client.view === null; i++) await world.tick();
    assert.ok(b.client.view, "logged in");
    return b;
}

/** Runs `s` until `until` holds, at most `max` ticks; whether it came to. */
async function ran(world: LabWorld, b: LabBot, s: Script, until: () => boolean, max = 20): Promise<boolean> {
    for (let i = 0; i < max && !until(); i++) await world.step(new Map([[b, s]]));
    return until();
}

const read = (b: LabBot, name: string, args: unknown[] | null = null) =>
    clientView(b.client, b.refs, b.followed).me(name, args);

for (const realm of REALMS) {
    void worldTest(`a bot wears a sword and takes it off, on ${realm}`, async () => {
        const world = await bootLabWorld(realm);
        const tab = world.flags.equipmentTab;
        assert.equal(tab, realm === "kimchi", "the world's equipment tab");
        const b = await joined(world, {name: "Labworn", x: 505, y: 441, inventory: [{id: SWORD, amount: 1}]});
        const sword = [{def: "item", id: SWORD}];
        assert.equal(read(b, "wearing", [sword]), false);
        assert.equal(read(b, "freeSlots"), 29);
        assert.deepEqual(b.client.held().equipment, tab ? [] : null);

        assert.ok(
            await ran(world, b, scriptFor(b, WEAR), () => read(b, "wearing", [sword]) === true),
            "wearing the sword",
        );
        const held = b.client.held();
        if (tab) {
            assert.deepEqual(held.inventory, [], "out of the inventory");
            assert.deepEqual(
                held.equipment?.map((e) => e.id),
                [SWORD],
                "in the equipment tab",
            );
            assert.equal(read(b, "freeSlots"), 30);
        } else {
            assert.deepEqual(held.inventory, [{id: SWORD, amount: 1, wielded: true}], "worn in its slot");
            assert.equal(held.equipment, null);
            assert.equal(read(b, "freeSlots"), 29);
        }
        assert.equal((read(b, "worn") as unknown[]).length, 1);
        assert.equal(read(b, "count", [sword]), 1);

        assert.ok(
            await ran(world, b, scriptFor(b, REMOVE), () => read(b, "wearing", [sword]) === false),
            "took it off",
        );
        assert.deepEqual(b.client.held().inventory, [{id: SWORD, amount: 1, wielded: false}], "back in the inventory");
        assert.deepEqual(b.client.held().equipment, tab ? [] : null);
        assert.equal(read(b, "freeSlots"), 29);
    });
}

void worldTest("on Kimchi the woodcutter chops and banks with its axe in the equipment tab", async () => {
    const realm: Realm = "kimchi";
    const world = await bootLabWorld(realm);
    // A pack all but full of logs, so that it banks soon.
    const place = startOf(compiled(readFileSync(new URL("woodcutter.ts", SCRIPTS), "utf8")).config, realm).setup;
    const logs = Array.from({length: 26}, () => ({id: itemId("Willow Logs"), amount: 1}));
    const b = await joined(world, {name: "Labaxe", ...place, inventory: [{id: AXE, amount: 1, w: true}, ...logs]});
    assert.deepEqual(
        b.client.held().equipment?.map((e) => e.id),
        [AXE],
        "the axe in the equipment tab",
    );
    const s = scriptFor(b, readFileSync(new URL("woodcutter.ts", SCRIPTS), "utf8"));
    const sent: Packet[] = [];
    const banked = () => s.state["script.ts#trips"] === 1 && s.state["script.ts#banking"] === false;
    for (let i = 0; i < 600 && !banked(); i++) {
        await world.step(new Map([[b, s]]));
        for (const x of b.run?.sent ?? []) sent.push(x.packet);
    }
    assert.ok(banked(), `banked a pack: ${JSON.stringify(s.state["script.ts#trips"])} trips`);
    for (let i = 0; i < 300 && !b.log.some((l) => l.server && l.text.includes("You get some wood")); i++) {
        await world.step(new Map([[b, s]]));
        for (const x of b.run?.sent ?? []) sent.push(x.packet);
    }
    assert.ok(
        b.log.some((l) => l.server && l.text.includes("You get some wood")),
        "chopping again",
    );
    assert.deepEqual(
        b.client.held().equipment?.map((e) => e.id),
        [AXE],
        "the axe worn throughout",
    );
    const axeMoves = sent.filter(
        (p) =>
            p.k === "equip" ||
            p.k === "unequip" ||
            p.k === "remove" ||
            ((p.k === "withdraw" || p.k === "deposit" || p.k === "buy") && p.item === AXE),
    );
    assert.deepEqual(axeMoves, [], "no axe banked, bought or moved");
    assert.equal(b.stopped, null);
});

/** A script of `body` on Kimchi, with the library's `openBank`. */
const kimchi = (body: string) => `import {openBank} from "@fastrsc/library";
export const scriptConfig = {realms: ["kimchi"]};
export function onTick(): Action {
    ${body}
}
`;
const RING = 1314;

void worldTest(
    "on Kimchi an item in the equipment tab is checked, used on a wall, dropped, banked and worn from the bank",
    async () => {
        const world = await bootLabWorld("kimchi");
        const b = await joined(world, {
            name: "Labtab",
            ...BANK,
            inventory: [
                {id: RING, amount: 1, w: true},
                {id: SWORD, amount: 1, w: true},
            ],
        });
        const worn = () =>
            b.client
                .held()
                .equipment?.map((e) => e.id)
                .sort((p, q) => p - q);
        assert.deepEqual(
            worn(),
            [SWORD, RING].sort((p, q) => p - q),
            "both in the equipment tab",
        );
        const heard = (text: string) => () => b.log.some((l) => l.server && l.text.includes(text));
        const sent: Packet[] = [];
        const run = async (body: string, until: () => boolean, max = 40) => {
            const s = scriptFor(b, kimchi(body));
            for (let i = 0; i < max && !until(); i++) {
                await world.step(new Map([[b, s]]));
                for (const x of b.run?.sent ?? []) sent.push(x.packet);
            }
            return until();
        };
        const ring = `bot.item(ItemId.RING_OF_RECOIL, {worn: true})`;

        assert.ok(
            await run(
                `const r = ${ring}; return r ? bot.itemCommand(r, "Check") : done();`,
                heard("Your Ring of Recoil has"),
            ),
            "its Check answered",
        );
        assert.ok(sent.some((p) => p.k === "wornCommand"));

        const before = b.log.length;
        assert.ok(
            await run(
                `const r = ${ring}; const w = bot.walls().at(0); return r && w ? bot.use(r, w) : done();`,
                () => sent.some((p) => p.k === "useWorn") && b.log.slice(before).some((l) => l.server),
            ),
            "the wall's answer",
        );
        assert.deepEqual(
            worn(),
            [SWORD, RING].sort((p, q) => p - q),
            "still worn",
        );

        assert.ok(
            await run(
                `const s = bot.item(ItemId.BRONZE_SHORT_SWORD, {worn: true}); return s ? bot.drop(s) : done();`,
                () => !worn()?.includes(SWORD),
            ),
            "the sword dropped off the equipment tab",
        );
        assert.equal(read(b, "count", [[{def: "item", id: SWORD}]]), 0);
        assert.ok(
            b.client.view?.items.some((g) => g.id === SWORD),
            "the sword on the ground",
        );

        const inBank = (id: number) => b.client.view?.client.bank.items.find((i) => i.id === id)?.amount ?? 0;
        assert.ok(
            await run(
                `if (!bot.bankOpen) return openBank(); const r = ${ring}; return r ? bot.depositWorn(r) : done();`,
                () => inBank(RING) === 1,
                80,
            ),
            "the ring banked straight off the equipment tab",
        );
        assert.deepEqual(worn(), []);
        assert.ok(
            await run(
                `return bot.wearing(ItemId.RING_OF_RECOIL) ? done() : bot.equipFromBank(ItemId.RING_OF_RECOIL);`,
                () => worn()?.includes(RING) === true,
            ),
            "the ring worn from the bank",
        );
        assert.equal(inBank(RING), 0);
        assert.ok(
            await run(`return bot.worn.length > 0 ? bot.depositWorn() : done();`, () => inBank(RING) === 1),
            "all worn banked",
        );
        assert.deepEqual(worn(), []);
        assert.deepEqual(b.client.held().inventory, [], "nothing came into the inventory");
        assert.equal(b.stopped, null);
    },
);

/** A sword carried before one worn: the bank's deposit takes the last of an item's slots. */
const SWORDS = [
    {id: SWORD, amount: 1},
    {id: SWORD, amount: 1, w: true},
];

for (const realm of REALMS) {
    void worldTest(
        `bot.item finds and bot.count counts a worn or a carried one, and bankDeposit banks only the carried, on ${realm}`,
        async () => {
            const world = await bootLabWorld(realm);
            const b = await joined(world, {name: "Labpick", ...BANK, inventory: SWORDS});
            const sword = [{def: "item", id: SWORD}];
            const tab = world.flags.equipmentTab;
            assert.deepEqual(read(b, "item", [sword]), {kind: "slot", id: 0}, "any: the inventory's first");
            assert.deepEqual(read(b, "item", [sword, false]), {kind: "slot", id: 0}, "carried");
            assert.deepEqual(
                read(b, "item", [sword, true]),
                tab ? {kind: "worn", id: b.client.held().equipment?.[0]?.slot} : {kind: "slot", id: 1},
                "worn",
            );
            assert.equal(read(b, "count", [sword]), 2, "any");
            assert.equal(read(b, "count", [sword, false]), 1, "carried");
            assert.equal(read(b, "count", [sword, true]), 1, "worn");
            const s = scriptFor(
                b,
                `import {bankDeposit} from "@fastrsc/library";
export function onTick(): Action {
    return bankDeposit(ItemId.BRONZE_SHORT_SWORD);
}
`,
            );
            const inBank = () => b.client.view?.client.bank.items.find((i) => i.id === SWORD)?.amount ?? 0;
            assert.ok(await ran(world, b, s, () => inBank() === 1, 80), "one sword banked");
            assert.equal(read(b, "wearing", [sword]), true, "the worn one kept");
            assert.equal(read(b, "count", [sword]), 1);
            assert.equal(b.stopped, null);
        },
    );
}

void worldTest("on Radium the bank's deposit of an item worn last takes the worn one", async () => {
    const world = await bootLabWorld("radium");
    const b = await joined(world, {name: "Labbank", ...BANK, inventory: SWORDS});
    const sword = [{def: "item", id: SWORD}];
    const s = scriptFor(
        b,
        `import {openBank} from "@fastrsc/library";
export function onTick(): Action {
    if (!bot.bankOpen) return openBank();
    return bot.count(ItemId.BRONZE_SHORT_SWORD) == 2 ? bot.deposit(ItemId.BRONZE_SHORT_SWORD, 1) : done();
}
`,
    );
    assert.ok(await ran(world, b, s, () => read(b, "count", [sword]) === 1, 80), "one deposited");
    assert.equal(read(b, "wearing", [sword]), false, "the worn one went");
});

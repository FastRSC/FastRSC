// What a bot wears, on a world whose inventory keeps it (Radium) and on one with an equipment tab (Kimchi): what the
// engine reports and the world holds, what the script reads, and its commands to wear and take off.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {itemId} from "../gamedata/index.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import type {Packet} from "../world.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {BANK} from "./ready.ts";
import {LabSession, type LabBot} from "./session.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);

const SWORD = itemId("Bronze Short Sword");
const AXE = itemId("Iron Axe");
const RING = 1314;

/** What each script keeps of what the bot reads of the sword, every tick. */
const READ = `let wearing = false;
let free = 0;
let count = 0;
let carried = 0;
let wornCount = 0;
let worn = 0;
let item = "";
let wornItem = "";

function read(): void {
    wearing = bot.wearing(ItemId.BRONZE_SHORT_SWORD);
    free = bot.freeSlots;
    count = bot.count(ItemId.BRONZE_SHORT_SWORD);
    carried = bot.count(ItemId.BRONZE_SHORT_SWORD, {worn: false});
    wornCount = bot.count(ItemId.BRONZE_SHORT_SWORD, {worn: true});
    worn = bot.worn.length;
    item = bot.item(ItemId.BRONZE_SHORT_SWORD)?.worn ? "worn" : "carried";
    wornItem = bot.item(ItemId.BRONZE_SHORT_SWORD, {worn: true}) !== undefined ? "found" : "none";
}
`;

/**
 * A script of `body`, its imports `head`, the bot starting at `start` holding `inventory` (scriptConfig's items); for
 * Kimchi alone when `kimchi`.
 */
const script = (body: string, start: {x: number; y: number}, inventory = "", head = "", kimchi = false) => `${head}
${READ}
export function onTick(): Action {
    read();
    ${body}
}
export const scriptConfig = {${kimchi ? `realms: ["kimchi"], ` : ""}lab: {start: {x: ${String(start.x)}, y: ${String(start.y)}}, inventory: [${inventory}]}};
`;

const WEAR = `const sword = bot.item(ItemId.BRONZE_SHORT_SWORD);
    return sword && !bot.wearing(ItemId.BRONZE_SHORT_SWORD) ? bot.equip(sword) : done();`;
const REMOVE = `for (const w of bot.worn) return bot.unequip(w);
    return done();`;

/** A run of `realm` of the bot `name` running `src` as script.ts. */
async function started(realm: Realm, name: string, src: string): Promise<{s: LabSession; b: LabBot}> {
    const s = await LabSession.start(nodeWorldSource(realm), {
        seed: "1",
        files: new Map([["script.ts", src]]),
        bots: [{name, entry: "script.ts"}],
    });
    return {s, b: s.bot(name) ?? assert.fail("no bot")};
}

/**
 * The bot's script now `src`, run until `until` holds, `max` ticks at most; whether it came to. What it sent goes into
 * `sent`.
 */
async function ran(s: LabSession, src: string, until: () => boolean, max = 20, sent: Packet[] = []): Promise<boolean> {
    assert.equal(s.input({k: "edit", files: new Map([["script.ts", src]])}), null);
    for (let i = 0; i < max && !until(); i++) {
        await s.step();
        for (const b of s.bots) for (const x of b.run?.sent ?? []) sent.push(x.packet);
    }
    return until();
}

/** The ids the engine has the bot wearing in its equipment tab, in order. */
const tabbed = (b: LabBot) => (b.report?.worn ?? []).map(([, id]) => id).sort((p, q) => p - q);
/** The engine's inventory of the bot: id, amount and whether worn. */
const pack = (b: LabBot) =>
    (b.report?.inventory ?? []).map(([id, amount, bits]) => ({id, amount, worn: (bits & 1) !== 0}));

for (const realm of REALMS) {
    void worldTest(`a bot wears a sword and takes it off, on ${realm}`, async () => {
        const start = {x: 505, y: 441};
        const {s, b} = await started(
            realm,
            "Labworn",
            script("return idle();", start, "{item: ItemId.BRONZE_SHORT_SWORD, amount: 1}"),
        );
        const tab = s.world.flags.equipmentTab;
        assert.equal(tab, realm === "kimchi", "the world's equipment tab");
        await s.step();
        assert.equal(b.state["script.ts#wearing"], "false");
        assert.equal(b.state["script.ts#free"], "29");
        assert.deepEqual(tabbed(b), []);

        const wears = script(WEAR, start);
        assert.ok(await ran(s, wears, () => b.state["script.ts#wearing"] === "true"), "wearing the sword");
        if (tab) {
            assert.deepEqual(pack(b), [], "out of the inventory");
            assert.deepEqual(tabbed(b), [SWORD], "in the equipment tab");
            assert.equal(b.state["script.ts#free"], "30");
        } else {
            assert.deepEqual(pack(b), [{id: SWORD, amount: 1, worn: true}], "worn in its slot");
            assert.deepEqual(tabbed(b), []);
            assert.equal(b.state["script.ts#free"], "29");
        }
        assert.equal(b.state["script.ts#worn"], "1");
        assert.equal(b.state["script.ts#count"], "1");

        assert.ok(await ran(s, script(REMOVE, start), () => b.state["script.ts#wearing"] === "false"), "took it off");
        assert.deepEqual(pack(b), [{id: SWORD, amount: 1, worn: false}], "back in the inventory");
        assert.deepEqual(tabbed(b), []);
        assert.equal(b.state["script.ts#free"], "29");
        const ch = await s.character("Labworn");
        assert.deepEqual(
            ch?.inventory.map((h) => h.item),
            [SWORD],
            "the world's character carries it",
        );
        s.close();
    });
}

void worldTest("on Kimchi the woodcutter chops and banks with its axe in the equipment tab", async () => {
    // A pack all but full of logs, so that it banks soon.
    const woodcutter = readFileSync(new URL("woodcutter.ts", SCRIPTS), "utf8");
    const kimchiPack = `inventory: [
                {item: ItemId.IRON_AXE, amount: 1, worn: true},
                {item: ItemId.DRAGON_WOODCUTTING_AXE, amount: 1},
            ],`;
    assert.ok(woodcutter.includes(kimchiPack), "the woodcutter's Kimchi pack");
    const src = woodcutter.replace(
        kimchiPack,
        `inventory: [{item: ItemId.IRON_AXE, amount: 1, worn: true}, {item: ItemId.WILLOW_LOGS, amount: 26}],`,
    );
    const {s, b} = await started("kimchi", "Labaxe", src);
    assert.deepEqual(tabbed(b), [AXE], "the axe in the equipment tab");
    const sent: Packet[] = [];
    const step = async () => {
        await s.step();
        for (const x of b.run?.sent ?? []) sent.push(x.packet);
    };
    const banked = () => b.state["script.ts#trips"] === "1";
    for (let i = 0; i < 600 && !banked(); i++) await step();
    assert.ok(banked(), `banked a pack: ${b.state["script.ts#trips"] ?? "no"} trips`);
    const chopping = () => b.log.slice(-40).some((l) => l.server && l.text.includes("You get some wood"));
    const before = b.logged;
    for (
        let i = 0;
        i < 300 && !b.log.some((l) => l.n >= before && l.server && l.text.includes("You get some wood"));
        i++
    )
        await step();
    assert.ok(chopping(), "chopping again");
    assert.deepEqual(tabbed(b), [AXE], "the axe worn throughout");
    const axeMoves = sent.filter(
        (p) =>
            p.k === "equip" ||
            p.k === "unequip" ||
            p.k === "remove" ||
            ((p.k === "withdraw" || p.k === "deposit" || p.k === "buy") && p.item === AXE),
    );
    assert.deepEqual(axeMoves, [], "no axe banked, bought or moved");
    assert.equal(b.stopped, null);
    s.close();
});

void worldTest(
    "on Kimchi an item in the equipment tab is checked, used on a wall, dropped, banked and worn from the bank",
    async () => {
        const kimchi = (body: string) =>
            script(
                body,
                BANK,
                "{item: ItemId.RING_OF_RECOIL, amount: 1, worn: true}, {item: ItemId.BRONZE_SHORT_SWORD, amount: 1, worn: true}",
                `import {Bank} from "@fastrsc/library";`,
                true,
            );
        const {s, b} = await started("kimchi", "Labtab", kimchi("return idle();"));
        const both = [SWORD, RING].sort((p, q) => p - q);
        assert.deepEqual(tabbed(b), both, "both in the equipment tab");
        const heard = (text: string) => () => b.log.some((l) => l.server && l.text.includes(text));
        const sent: Packet[] = [];
        const run = (body: string, until: () => boolean, max = 40) => ran(s, kimchi(body), until, max, sent);
        const ring = `bot.item(ItemId.RING_OF_RECOIL, {worn: true})`;

        assert.ok(
            await run(
                `const r = ${ring}; return r ? bot.itemCommand(r, "Check") : done();`,
                heard("Your Ring of Recoil has"),
            ),
            "its Check answered",
        );
        assert.ok(sent.some((p) => p.k === "wornCommand"));

        const before = b.logged;
        assert.ok(
            await run(
                `const r = ${ring}; const w = bot.walls().at(0); return r && w ? bot.use(r, w) : done();`,
                () => sent.some((p) => p.k === "useWorn") && b.log.some((l) => l.n >= before && l.server),
            ),
            "the wall's answer",
        );
        assert.deepEqual(tabbed(b), both, "still worn");

        assert.ok(
            await run(
                `const s = bot.item(ItemId.BRONZE_SHORT_SWORD, {worn: true}); return s ? bot.drop(s) : done();`,
                () => !tabbed(b).includes(SWORD),
            ),
            "the sword dropped off the equipment tab",
        );
        await s.step();
        assert.equal(b.state["script.ts#count"], "0");
        assert.ok(
            b.report?.view?.ground.some(([, , id]) => id === SWORD),
            "the sword on the ground",
        );

        const inBank = async (id: number) =>
            (await s.character("Labtab"))?.bank.find((i) => i.item === id)?.amount ?? 0;
        assert.ok(
            await run(
                `if (!bot.bankOpen) return bot.openBank(Bank.SEERS_VILLAGE); const r = ${ring}; return r ? bot.depositWorn(r) : done();`,
                () => !tabbed(b).includes(RING),
                80,
            ),
            "the ring off the equipment tab",
        );
        assert.equal(await inBank(RING), 1, "the ring banked straight off the equipment tab");
        assert.deepEqual(tabbed(b), []);
        assert.ok(
            await run(
                `return bot.wearing(ItemId.RING_OF_RECOIL) ? done() : bot.equipFromBank(ItemId.RING_OF_RECOIL);`,
                () => tabbed(b).includes(RING),
            ),
            "the ring worn from the bank",
        );
        assert.equal(await inBank(RING), 0);
        assert.ok(
            await run(`return bot.worn.length > 0 ? bot.depositWorn() : done();`, () => tabbed(b).length === 0),
            "all worn banked",
        );
        assert.equal(await inBank(RING), 1);
        assert.deepEqual(pack(b), [], "nothing came into the inventory");
        assert.equal(b.stopped, null);
        s.close();
    },
);

/** A sword carried before one worn: the bank's deposit takes the last of an item's slots. */
const SWORDS = "{item: ItemId.BRONZE_SHORT_SWORD, amount: 1}, {item: ItemId.BRONZE_SHORT_SWORD, amount: 1, worn: true}";

for (const realm of REALMS) {
    void worldTest(
        `bot.item finds and bot.count counts a worn or a carried one, and a loadout of one worn banks only the carried, on ${realm}`,
        async () => {
            const head = `const one: Loadout = {items: [{item: ItemId.BRONZE_SHORT_SWORD, max: 1, equip: true}]};`;
            const {s, b} = await started(realm, "Labpick", script("return idle();", BANK, SWORDS, head));
            await s.step();
            assert.equal(b.state["script.ts#item"], "carried", "any: the inventory's first");
            assert.equal(b.state["script.ts#wornItem"], "found", "worn");
            assert.equal(b.state["script.ts#count"], "2", "any");
            assert.equal(b.state["script.ts#carried"], "1", "carried");
            assert.equal(b.state["script.ts#wornCount"], "1", "worn");
            assert.ok(
                await ran(
                    s,
                    script("return bot.ensureLoadout(one);", BANK, SWORDS, head),
                    () => b.state["script.ts#count"] === "1",
                    80,
                ),
                "one sword banked",
            );
            assert.equal(b.state["script.ts#wearing"], "true", "the worn one kept");
            assert.equal((await s.character("Labpick"))?.bank.find((i) => i.item === SWORD)?.amount, 1);
            assert.equal(b.stopped, null);
            s.close();
        },
    );
}

void worldTest("on Radium the bank's deposit of an item worn last takes the worn one", async () => {
    const {s, b} = await started("radium", "Labbank", script("return idle();", BANK, SWORDS));
    assert.ok(
        await ran(
            s,
            script(
                `if (!bot.bankOpen) {
        if (bot.menu.length > 0) return bot.answer("access my bank");
        const banker = bot.nearestNpc(NpcId.BANKER);
        return banker ? bot.talkTo(banker) : done();
    }
    return bot.count(ItemId.BRONZE_SHORT_SWORD) == 2 ? bot.deposit(ItemId.BRONZE_SHORT_SWORD, 1) : done();`,
                BANK,
                SWORDS,
            ),
            () => b.state["script.ts#count"] === "1",
            80,
        ),
        "one deposited",
    );
    assert.equal(b.state["script.ts#wearing"], "false", "the worn one went");
    s.close();
});

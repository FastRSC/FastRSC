// The templates that buy their tools, each run by a character with none and a few coins, in a real world of each realm:
// each names a shop that sells what it buys, and gets it there, earning the coins it lacks, opening the shop no more
// than to see its prices and to buy. A shop out of stock is waited at till it restocks; a shop that sells none of the
// items is waited at too, never left and opened again. buyOne logs what it waits for and what it bought, and leaves the
// bot's status to the script.
import assert from "node:assert/strict";
import {readdirSync, readFileSync} from "node:fs";
import {test} from "node:test";
import {lineText} from "../../../home/bots/notes.ts";
import {item} from "../gamedata/index.ts";
import {REALMS} from "../lang/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {type LabBot, LabSession, MAX_BOTS} from "./session.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (file: string) => readFileSync(new URL(file, SCRIPTS), "utf8");

/** The coins each character starts with. */
const COINS = 5;

interface Buyer {
    file: string;
    /** What it buys, any of them. */
    tools: string[];
    /** Ticks it is given to hold one. */
    within: number;
}

const AXES = ["Bronze Axe", "Iron Axe", "Steel Axe"];
const PICKAXES = ["Bronze Pickaxe", "Iron Pickaxe"];
const BUYERS: Buyer[] = [
    {file: "fisher.ts", tools: ["Net"], within: 300},
    {file: "fishcook.ts", tools: ["Net"], within: 800},
    {file: "miner.ts", tools: PICKAXES, within: 400},
    {file: "oreminer.ts", tools: PICKAXES, within: 400},
    {file: "woodcutter.ts", tools: AXES, within: 2000},
    {file: "powerchopper.ts", tools: AXES, within: 2000},
    {file: "harvest.ts", tools: ["Shears"], within: 300},
    {file: "processor.ts", tools: ["Chisel"], within: 300},
];

/** `src` with each of its scriptConfig's packs, the realms' own too, `COINS` coins alone. */
function fresh(src: string): string {
    let out = src;
    for (let at = out.indexOf("inventory: ["); at >= 0; at = out.indexOf("inventory: [", at + 1)) {
        let depth = 0;
        let end = at + "inventory: ".length;
        for (; end < out.length; end++) {
            if (out[end] === "[") depth++;
            if (out[end] === "]" && --depth === 0) break;
        }
        out = `${out.slice(0, at)}inventory: [{item: ItemId.COINS, amount: ${String(COINS)}}]${out.slice(end + 1)}`;
    }
    return out;
}

/** Whether it holds one of the items named, as the game names them but for their case ("bronze Axe"). */
const holds = (b: LabBot, names: readonly string[]) =>
    (b.report?.inventory ?? []).some(([id]) => names.some((n) => n.toLowerCase() === item(id).name.toLowerCase()));

/** What the test follows of a bot tick by tick: the shops it opened, and where it stood. */
class Watch {
    opens: number[] = [];
    at: [number, number][] = [];
    /** Each status the bot set, in turn. */
    statuses: string[] = [];
    private open = false;

    see(b: LabBot, tick: number): void {
        const open = b.report?.shop != null;
        if (open && !this.open) this.opens.push(tick);
        this.open = open;
        this.at.push(b.report?.at ?? [0, 0]);
        const status = b.status?.lines.map((l) => lineText(l, b.templates)).join("\n");
        if (status !== undefined && status !== this.statuses.at(-1)) this.statuses.push(status);
    }
}

/** The lines the bot's script logged, the newest last, an item by its name. */
const logged = (b: LabBot) =>
    b.notes.map((n) => lineText(n.line, b.templates, (kind, id) => (kind === "item" ? item(id).name : null)));

/** A status buyOne would set, were it to set one. */
const BUY_ONE_STATUS = /^(Bought|Earning|At|Stuck at) /;

const tail = (b: LabBot) =>
    b.log
        .slice(-10)
        .map((l) => `${String(l.tick)} ${l.text}`)
        .join("\n");

void test("every template that calls buyOne is one this test runs", () => {
    const buying = readdirSync(SCRIPTS)
        .filter((f) => f.endsWith(".ts") && f !== "library.ts" && !f.endsWith(".d.ts"))
        .filter((f) => source(f).includes("buyOne("))
        .sort();
    assert.deepEqual(buying, BUYERS.map((b) => b.file).sort());
});

for (const realm of REALMS) {
    void worldTest(
        `each template that buys its tools gets them from its shop with ${String(COINS)} coins, on ${realm}`,
        async (t) => {
            assert.ok(BUYERS.length <= MAX_BOTS);
            const files = new Map(BUYERS.map((j) => [j.file, fresh(source(j.file))]));
            const bots = BUYERS.map((j, i) => ({
                name: `Lab${String(i)}${j.file.replace(".ts", "").slice(0, 8)}`,
                entry: j.file,
            }));
            const s = await LabSession.start(nodeWorldSource(realm), {seed: "1", files, bots});
            const got = new Map<string, number>();
            /** Why each was stopped as it got its tool: null for running. */
            const stopped = new Map<string, string | null>();
            const watches = new Map(BUYERS.map((j) => [j.file, new Watch()]));
            const last = Math.max(...BUYERS.map((j) => j.within));
            for (let tick = 1; tick <= last && got.size < BUYERS.length; tick++) {
                await s.step();
                for (const [i, j] of BUYERS.entries()) {
                    if (got.has(j.file)) continue;
                    const b = s.bot(bots[i].name) ?? assert.fail(bots[i].name);
                    watches.get(j.file)?.see(b, tick);
                    if (holds(b, j.tools)) {
                        got.set(j.file, tick);
                        stopped.set(j.file, b.stopped);
                    }
                }
            }
            for (const [i, j] of BUYERS.entries()) {
                const b = s.bot(bots[i].name) ?? assert.fail(bots[i].name);
                const opens = watches.get(j.file)?.opens ?? [];
                await t.test(`${j.file} on ${realm}`, () => {
                    const at = got.get(j.file);
                    assert.ok(at !== undefined && at <= j.within, `no tool in ${String(j.within)} ticks:\n${tail(b)}`);
                    // Once to see its prices, when it does not know them and has too few coins, once to buy.
                    assert.ok(opens.length <= 2, `opened its shop at ticks ${opens.join(", ")}`);
                    assert.equal(stopped.get(j.file), null);
                    const statuses = watches.get(j.file)?.statuses ?? [];
                    assert.deepEqual(
                        statuses.filter((x) => BUY_ONE_STATUS.test(x)),
                        [],
                        "the status left to the script",
                    );
                    t.diagnostic(`${j.file}: ${String(at)} ticks, the shop opened at ${opens.join(", ")}`);
                });
            }
            s.close();
        },
    );
}

/** Ticks the hoarder buys up Gerrant's nets for: past the fisher's coming, so that it finds none. */
const HOARD = 200;

/**
 * Stands at Gerrant's with the shop open, buying every net it has, for `HOARD` ticks: the fisher waiting there buys one
 * as it restocks when its turn comes first, else the next.
 */
const HOARDER = `export const scriptConfig: ScriptConfig = {
    lab: {start: {x: 278, y: 648}, inventory: [{item: ItemId.COINS, amount: 1000}]},
};
let ticks = 0;
export function onTick(): Action {
    ticks += 1;
    if (ticks > ${String(HOARD)}) return idle();
    if (!bot.shopOpen) return bot.openShop(NpcId.GERRANT) ?? idle();
    const stock = bot.shopStock(ItemId.NET);
    return stock > 0 ? bot.buy(ItemId.NET, stock) : idle();
}
`;

/** Chebyshev distance. */
const far = (a: [number, number], b: [number, number]) => Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]));

for (const realm of REALMS) {
    void worldTest(`a fisher at a shop out of nets waits there and buys the next it stocks, on ${realm}`, async () => {
        const files = new Map([
            ["fisher.ts", fresh(source("fisher.ts"))],
            ["hoarder.ts", HOARDER],
        ]);
        const s = await LabSession.start(nodeWorldSource(realm), {
            seed: "2",
            files,
            bots: [
                {name: "Labhoarder", entry: "hoarder.ts"},
                {name: "Labfisher", entry: "fisher.ts"},
            ],
        });
        const b = s.bot("Labfisher") ?? assert.fail("the fisher");
        const watch = new Watch();
        let got = -1;
        /** The shop had no nets when the fisher first saw it open. */
        let empty: boolean | null = null;
        for (let tick = 1; tick <= HOARD + 200 && got < 0; tick++) {
            await s.step();
            watch.see(b, tick);
            if (watch.opens.length === 1 && empty === null)
                empty = (b.report?.shop?.items.find(([id]) => item(id).name === "Net")?.[1] ?? -1) === 0;
            if (holds(b, ["Net"])) got = tick;
        }
        assert.ok(got > 0, `no net:\n${tail(b)}`);
        assert.equal(empty, true, "the shop out of nets when the fisher came");
        assert.equal(watch.opens.length, 1, `opened the shop once: at ${watch.opens.join(", ")}`);
        const opened = watch.opens[0];
        assert.ok(opened < HOARD - 50, `at the shop while it was out of nets: opened at ${String(opened)}`);
        assert.ok(got > opened + 5, `waited for a net: opened at ${String(opened)}, bought at ${String(got)}`);
        const there = watch.at[opened - 1];
        const strayed = Math.max(...watch.at.slice(opened - 1).map((p) => far(p, there)));
        assert.ok(strayed <= 1, `stayed at the shop: strayed ${String(strayed)} tiles`);
        const log = logged(b);
        assert.ok(
            log.includes("At Gerrant's fishing gear, waiting for it to be in stock"),
            `logged why it waited: ${log.join(" | ")}`,
        );
        assert.ok(
            log.every((l, i) => l !== log[i - 1]),
            `a wait logged as it begins, not each tick: ${log.join(" | ")}`,
        );
        assert.equal(log.at(-1), "Bought Net at Gerrant's fishing gear", `logged the buy: ${log.join(" | ")}`);
        assert.deepEqual(watch.statuses, [], "the fisher sets no status, nor does buyOne for it");
        s.close();
    });
}

/**
 * A script that names a shop that sells none of what it buys, then walks away when buyOne is done, as fisher.ts walks to
 * its spot: it opens the shop once and waits there, saying so, where a walk away would close the shop and the next tick
 * open it again.
 */
const WRONG_SHOP = `import {Camp, buyOne} from "@fastrsc/library";
export const scriptConfig: ScriptConfig = {
    lab: {start: {x: 132, y: 646}, inventory: [{item: ItemId.COINS, amount: 5}]},
};
const lumbridge = {
    name: "Lumbridge's general store",
    keepers: [NpcId.SHOPKEEPER_LUMBRIDGE, NpcId.SHOP_ASSISTANT_LUMBRIDGE],
    x: 134,
    y: 643,
    camp: Camp.LUMBRIDGE_GOBLINS,
};
export function onTick(): Action {
    return buyOne(ItemId.NET, lumbridge) ?? bot.walkTo(132, 652);
}
`;

for (const realm of REALMS) {
    void worldTest(`buyOne at a shop that sells none of its items waits there, on ${realm}`, async () => {
        const s = await LabSession.start(nodeWorldSource(realm), {
            seed: "1",
            files: new Map([["script.ts", WRONG_SHOP]]),
            bots: [{name: "Labwrong", entry: "script.ts"}],
        });
        const b = s.bot("Labwrong") ?? assert.fail("the bot");
        const watch = new Watch();
        for (let tick = 1; tick <= 150; tick++) {
            await s.step();
            watch.see(b, tick);
        }
        assert.equal(watch.opens.length, 1, `opened the shop once: at ${watch.opens.join(", ")}`);
        const there = watch.at[watch.opens[0] - 1];
        const strayed = Math.max(...watch.at.slice(watch.opens[0] - 1).map((p) => far(p, there)));
        assert.equal(strayed, 0, "stood at the shop");
        assert.deepEqual(logged(b), ["Stuck at Lumbridge's general store: it sells none of them"], "logged once");
        assert.deepEqual(watch.statuses, [], "no status");
        assert.equal(b.stopped, null);
        s.close();
    });
}

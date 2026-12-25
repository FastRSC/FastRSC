// Every shop and every bank of the world, opened by a bot by every way its realm offers, on both realms: the keepers and
// bankers are the world's content's (Sandbox.labOpeners), so a new one is a new case, and one the baked menu answers
// (gamedata/openers.json, defs.ts's MENU_OPENERS) lack fails, naming it. A keeper is opened by `bot.openShop` (its
// Trade command where its realm gives one, else a talk and its menu answered), and on Kimchi by a talk too, the menu
// answered by `bot.openShop`; the shop is open, and the keeper's `shopPrice` and the shop's stock of each of its items
// are its definition's. A banker is opened by `bot.openBank` from where it stands (its Bank command on Kimchi, else a
// talk), and on Kimchi by a talk too; each bank of the library its realm has, chests and all, by `bot.openBank` from its
// stop tile, and one Kimchi alone has does not compile on Radium. Each case starts on the NPC's spawn (the bank's stop),
// every combat skill at 99; what fails is listed, with why.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {item} from "../gamedata/index.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {shopPrice} from "../../../world/stock/shop.ts";
import type {Openers, PlacedNpc, ShopDef} from "./lab.ts";
import {compileModules} from "../lang/modules.ts";
import {type Case, caseName, runCases, STRONG, startOf, variable, worldOpeners} from "./openers.ts";
import {worldTest} from "./nodeWorld.ts";

interface Baked {
    id: number;
    kind: "shop" | "bank";
    answers: string[];
    quests: boolean;
    cache?: Record<string, number>;
    opens: boolean;
}
const BAKED = JSON.parse(readFileSync(new URL("../gamedata/openers.json", import.meta.url), "utf8")) as Record<
    Realm,
    Baked[]
>;

/**
 * The NPCs a shop's plugin takes the talk of that no talk opens the shop of, for a character of any quest stage, by
 * realm and NPC id, and why, as their plugins say: the scan writes them `opens: false`, and the test holds the list to
 * it.
 */
const SHOPLESS: Record<number, string> = {
    717: "the moving Shantay Pass guard sends the player to Shantay (ShantayPassNpcs.java:142)",
    719: "the standing Shantay Pass guard's menu leads to the desert gate (ShantayPassNpcs.java:67)",
    771: "the Dwarf commander's talk is Dwarf Cannon's; the shop is the engineer's (DwarfCannon.java:258, :185)",
};
const LOCKED: Record<Realm, Record<number, string>> = {radium: SHOPLESS, kimchi: SHOPLESS};

/** That the cases failing, by key, with what each did, are `known`'s: none. */
function failing(wrong: Map<string, string>, known: Record<string, string>): void {
    assert.deepEqual([...wrong.keys()].sort(), Object.keys(known).sort(), [...wrong.values()].join("\n"));
}

/**
 * The library's banks (scripts/library.ts `Bank`, read as text: the library runs in a bot): by name, its stop tile, its
 * areas, and whether Kimchi alone has it (`KimchiBanks`).
 */
interface LibraryBank {
    x: number;
    y: number;
    areas: {x0: number; y0: number; x1: number; y1: number}[];
    kimchi: boolean;
}
const LIBRARY = readFileSync(new URL("../scripts/library.ts", import.meta.url), "utf8");
const block = (head: string) => {
    const from = LIBRARY.slice(LIBRARY.indexOf(head));
    return from.slice(0, from.indexOf("\n}"));
};
const Bank: Record<string, LibraryBank> = (() => {
    const kimchi = new Set(
        [...block("export interface KimchiBanks {").matchAll(/readonly ([A-Z_]+):/g)].map((m) => m[1]),
    );
    const out: Record<string, LibraryBank> = {};
    for (const m of block("export const Bank: Banks = {").matchAll(/\n {4}([A-Z_]+): \{\n((?: {8}.*\n)*) {4}\}/g)) {
        const n = (f: string) => Number(new RegExp(`\\b${f}: (\\d+)`).exec(m[2])?.[1] ?? Number.NaN);
        const areas = [...m[2].matchAll(/\{x0: (\d+), y0: (\d+), x1: (\d+), y1: (\d+)\}/g)].map((a) => ({
            x0: Number(a[1]),
            y0: Number(a[2]),
            x1: Number(a[3]),
            y1: Number(a[4]),
        }));
        out[m[1]] = {x: n("x"), y: n("y"), areas, kimchi: kimchi.has(m[1])};
    }
    if (Object.keys(out).length === 0 || Object.values(out).some((b) => b.areas.length === 0))
        throw new Error("no banks, or a bank of no area, read of library.ts");
    return out;
})();

/** Ticks a run of cases is given: the walk up to the keeper, its lines, and its menus. */
const TICKS = 200;

const baked = (realm: Realm, kind: "shop" | "bank", id: number) =>
    BAKED[realm].find((b) => b.kind === kind && b.id === id);

/** Each realm's openers, read once. */
const OPENERS = new Map<Realm, Promise<Openers>>();
const openers = (realm: Realm) => {
    let o = OPENERS.get(realm);
    if (!o) OPENERS.set(realm, (o = worldOpeners(realm)));
    return o;
};

const where = (n: PlacedNpc) => `NPC ${String(n.id)} #${String(n.index)} at (${String(n.sx)}, ${String(n.sy)})`;

/** A keeper's case: opened by `bot.openShop`, after a talk of its own when `talk`; its items' prices and stock read. */
function shopScript(n: PlacedNpc, items: readonly number[], talk: boolean, b: Baked): string {
    const cache = b.cache === undefined ? "" : `, cache: ${JSON.stringify(b.cache)}`;
    return `const INDEX = ${String(n.index)};
const ITEMS = [${items.join(", ")}];
let talked = ${talk ? "false" : "true"};
let finished = "no";
let prices = "";
let stocks = "";
let ticks = 0;
export function onTick(): Action {
    ticks++;
    if (finished === "yes") return idle();
    const n = bot.npc(INDEX);
    if (bot.shopOpen) {
        for (const id of ITEMS) {
            const d = ItemDef.byId(id);
            prices = \`\${prices} \${n === undefined || d === undefined ? "-" : n.shopPrice(d)}\`;
            stocks = \`\${stocks} \${d === undefined ? "-" : bot.shopStock(d)}\`;
        }
        finished = "yes";
        return idle();
    }
    if (n === undefined) return idle();
    if (!talked) {
        talked = true;
        return bot.talkTo(n);
    }
    return bot.openShop(n.def) ?? idle();
}
export const scriptConfig = {lab: {start: ${startOf(n)}, ${STRONG}${b.quests ? ', quests: "done"' : ""}${cache}}};
`;
}

/**
 * A bank's case: opened by `bot.openBank(bank)` from `start`, after a talk to the banker at `index` first when given; a
 * script of Kimchi alone where `kimchi`.
 */
function bankScript(start: string, bank: string, talkTo: number | null, kimchi = false): string {
    return `import {Bank} from "@fastrsc/library";
let talked = ${talkTo === null ? "true" : "false"};
let finished = "no";
let ticks = 0;
export function onTick(): Action {
    ticks++;
    if (finished === "yes") return idle();
    if (bot.bankOpen) {
        finished = "yes";
        return idle();
    }
    if (!talked) {
        const n = bot.npc(${String(talkTo ?? -1)});
        if (n === undefined) return idle();
        talked = true;
        return bot.talkTo(n);
    }
    return bot.openBank(${bank}) ?? idle();
}
export const scriptConfig = {${kimchi ? 'realms: ["kimchi"], ' : ""}lab: {start: ${start}, ${STRONG}}};
`;
}

/** What the keeper's `shopPrice` of each item is, at the shop's usual stock, and that stock: its definition's. */
function expected(realm: Realm, s: ShopDef): {prices: string; stocks: string} {
    const prices = s.items.map(([id, base]) =>
        shopPrice(item(id, realm).value, base, s.buy, true, 1, base, s.sensitivity),
    );
    return {
        prices: prices.map((p) => ` ${String(p)}`).join(""),
        stocks: s.items.map(([, b]) => ` ${String(b)}`).join(""),
    };
}

/** The bank of the library a banker standing at `n` opens, by name: the one an area of which it stands in. */
function bankAt(n: PlacedNpc): string | null {
    const inside = (b: LibraryBank) => b.areas.some((a) => a.x0 <= n.x && n.x <= a.x1 && a.y0 <= n.y && n.y <= a.y1);
    return Object.entries(Bank).find(([, b]) => inside(b))?.[0] ?? null;
}

for (const realm of REALMS) {
    void worldTest(`every keeper and banker of ${realm}'s content has its menu answers baked`, async () => {
        const o = await openers(realm);
        const missing = [
            ...o.shops.filter((n) => baked(realm, "shop", n.id) === undefined).map((n) => `the shop of ${where(n)}`),
            ...o.bankers
                .filter((n) => n.inBank && baked(realm, "bank", n.id) === undefined)
                .map((n) => `the bank of ${where(n)}`),
        ];
        assert.deepEqual(missing, [], "run gamedata/openerScan.ts, then gamedata/make.ts");
        const locked = Object.fromEntries(
            BAKED[realm].filter((b) => !b.opens).map((b) => [b.id, LOCKED[realm][b.id] ?? "no reason listed"]),
        );
        assert.deepEqual(locked, LOCKED[realm], "the keepers no talk opens, and why");
    });

    const ways = realm === "kimchi" ? (["bot.openShop", "a talk"] as const) : (["bot.openShop"] as const);
    for (const way of ways) {
        void worldTest(`every shop of ${realm} opens by ${way}, its prices and stock its definition's`, async () => {
            const o = await openers(realm);
            const keepers = o.shops.filter((n) => baked(realm, "shop", n.id)?.opens === true);
            const cases: Case[] = keepers.map((n, k) => {
                const items = [...new Set(n.shops.flatMap((s) => s.items.map(([id]) => id)))];
                const b = baked(realm, "shop", n.id) ?? assert.fail(`no baked row for ${where(n)}`);
                return {name: caseName(k), src: shopScript(n, items, way === "a talk", b)};
            });
            const bots = await runCases(realm, cases, TICKS);
            const wrong = new Map<string, string>();
            keepers.forEach((n, k) => {
                const bot = bots[k];
                if (variable(bot, "finished") !== "yes") {
                    wrong.set(
                        String(n.id),
                        `${where(n)}: not open in ${String(TICKS)} ticks: ${bot.log.map((l) => l.text).join(" / ")}`,
                    );
                    return;
                }
                const items = [...new Set(n.shops.flatMap((s) => s.items.map(([id]) => id)))];
                const prices = (variable(bot, "prices") ?? "").split(" ").slice(1);
                const stocks = (variable(bot, "stocks") ?? "").split(" ").slice(1);
                const seen = (s: ShopDef) => ({
                    prices: s.items.map(([id]) => ` ${prices[items.indexOf(id)] ?? "?"}`).join(""),
                    stocks: s.items.map(([id]) => ` ${stocks[items.indexOf(id)] ?? "?"}`).join(""),
                });
                if (!n.shops.some((s) => JSON.stringify(seen(s)) === JSON.stringify(expected(realm, s)))) {
                    const s = n.shops[0];
                    wrong.set(
                        `${String(n.id)} prices`,
                        `${where(n)} (${n.plugin}): prices${seen(s).prices}, stock${seen(s).stocks}; its definition's${expected(realm, s).prices}, ${expected(realm, s).stocks}`,
                    );
                }
            });
            failing(wrong, {});
        });
    }

    const bankWays = realm === "kimchi" ? (["bot.openBank", "a talk"] as const) : (["bot.openBank"] as const);
    for (const way of bankWays) {
        void worldTest(`every banker of ${realm} opens the bank by ${way}`, async () => {
            const o = await openers(realm);
            const bankers = o.bankers.filter((n) => n.inBank);
            const cases: Case[] = bankers.map((n, k) => ({
                name: caseName(k),
                src: bankScript(startOf(n), `Bank.${bankAt(n) ?? "NONE"}`, way === "a talk" ? n.index : null),
            }));
            const bots = await runCases(realm, cases, TICKS);
            const wrong = new Map<string, string>();
            bankers.forEach((n, k) => {
                if (bankAt(n) === null || variable(bots[k], "finished") !== "yes")
                    wrong.set(bankAt(n) ?? where(n), `${where(n)}: ${bankAt(n) ?? "in no bank of the library"}`);
            });
            failing(wrong, {});
        });
    }

    void worldTest(`every bank of the library on ${realm}, chests and all, opens by bot.openBank`, async () => {
        const kimchi = realm === "kimchi";
        const banks = Object.entries(Bank).filter(([, b]) => kimchi || !b.kimchi);
        const cases: Case[] = banks.map(([name, b], k) => ({
            name: caseName(k),
            src: bankScript(`{x: ${String(b.x)}, y: ${String(b.y)}}`, `Bank.${name}`, null, b.kimchi),
        }));
        const bots = await runCases(realm, cases, TICKS);
        const wrong = new Map<string, string>();
        banks.forEach(([name], k) => {
            if (variable(bots[k], "finished") !== "yes")
                wrong.set(name, `${name}: ${bots[k].log.map((l) => l.text).join(" / ")}`);
        });
        failing(wrong, {});
    });
}

void worldTest(
    "a script naming a bank of the library Kimchi alone has does not compile where it runs on Radium",
    () => {
        const kimchi = Object.entries(Bank).filter(([, b]) => b.kimchi);
        assert.ok(kimchi.length > 0, "the library's KimchiBanks");
        for (const [name, b] of kimchi) {
            const src = bankScript(`{x: ${String(b.x)}, y: ${String(b.y)}}`, `Bank.${name}`, null);
            const r = compileModules(new Map([["bank.ts", src]]), "bank.ts");
            assert.deepEqual(r.ok ? [] : r.errors.map((e) => e.message), [
                `${name} is Kimchi only; this runs on Radium.`,
            ]);
        }
        return Promise.resolve();
    },
);

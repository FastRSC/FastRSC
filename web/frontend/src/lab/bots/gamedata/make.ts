// Writes the game's data the bot language reads: gamedata/defs.ts, the tables, and the scripts' types of them: a file a
// kind of def in scripts/defs/, both realms' defs, built in as the API is (scripts/bot.d.ts). Run it again when the
// defs change:
//
//   node web/frontend/src/lab/bots/gamedata/make.ts <upstream checkout>
//
// The items, NPCs, scenery and walls are each realm's as the server loads them (realms.json, which BotDefsTest keeps);
// the rest is upstream's defs: PrayerDef.xml, SpellDef.xml and extras/. The constants are content-api's. The quests are
// the server's quest list, their stages what quests.ts says of those the server's quest code sets (questScan.ts). The
// menu answers that open each NPC's shop or bank are openers.json's, which openerScan.ts writes.

import {readFileSync, writeFileSync} from "node:fs";
import {LEGENDS_QUEST, questDeclarations, questList, stageTableFaults} from "./questScan.ts";

const upstream = process.argv[2];
if (!upstream) throw new Error("usage: make.ts <upstream checkout>");
const defs = `${upstream}/server/conf/server/defs/`;
const read = (name: string) => readFileSync(`${defs}${name}`, "utf8");

/** Each `<tag>…</tag>` block's text, in order. */
const blocks = (xml: string, tag: string) =>
    [...xml.matchAll(new RegExp(`<${tag}>([\\s\\S]*?)</${tag}>`, "g"))].map((m) => m[1]);
const field = (xml: string, tag: string) => {
    const m = new RegExp(`<${tag}>([^<]*)</${tag}>`).exec(xml);
    if (!m) throw new Error(`no <${tag}> in ${xml.slice(0, 80)}`);
    return m[1];
};
const num = (xml: string, tag: string) => Number(field(xml, tag));
/** The `<entry><int>key</int>…</entry>` of an extras map, as key and the rest. */
const entries = (xml: string): [number, string][] =>
    blocks(xml, "entry").map((e) => {
        const m = /^\s*<int>(-?\d+)<\/int>([\s\S]*)$/.exec(e);
        if (!m) throw new Error(`an entry without a key: ${e.slice(0, 80)}`);
        return [Number(m[1]), m[2]];
    });

/** One kind's defs as each realm's conf loads them (BotDefsTest writes realms.json): Radium's, then Kimchi's rows that
 * differ, and Kimchi's custom defs past the stock ones. */
interface Layers<Row> {
    radium: Row[];
    kimchi: [number, Row][];
}
type ItemRow = [string, string[], boolean, boolean, boolean, number, number, number];
type NpcRow = [string, string, string, number, number, number, number, number, boolean];
type SceneryRow = [string, string, string, number, number, number, string];
type WallRow = [string, string, string, string];
const realms = JSON.parse(readFileSync(new URL("./realms.json", import.meta.url), "utf8")) as {
    items: Layers<ItemRow>;
    npcs: Layers<NpcRow>;
    scenery: Layers<SceneryRow>;
    walls: Layers<WallRow>;
};
/** Radium's rows, then Kimchi's past them; and Kimchi's rows of the stock ids it changes. */
function layers<Row>(l: Layers<Row>): {rows: Row[]; kimchi: [number, Row][]} {
    const rows = [...l.radium];
    const kimchi: [number, Row][] = [];
    for (const [id, row] of l.kimchi) {
        if (id < l.radium.length) kimchi.push([id, row]);
        else if (id === rows.length) rows.push(row);
        else throw new Error(`Kimchi's def ${id} past ${rows.length}`);
    }
    return {rows, kimchi};
}
const items = layers(realms.items);
const npcs = layers(realms.npcs);
const scenery = layers(realms.scenery);
const walls = layers(realms.walls);
const STOCK = {
    items: realms.items.radium.length,
    npcs: realms.npcs.radium.length,
    scenery: realms.scenery.radium.length,
    walls: realms.walls.radium.length,
};

const heals = new Map(
    entries(read("extras/ItemEdibleHeals.xml")).map(([id, rest]) => [
        id,
        Number(/<int>(-?\d+)<\/int>/.exec(rest)?.[1]),
    ]),
);

const prayers = blocks(read("PrayerDef.xml"), "PrayerDef");
const spells = blocks(read("SpellDef.xml"), "SpellDef");

/** Per scenery id, what its first and second commands gather: the level they need and the items they give. */
const gather = new Map<number, ([number, number[]] | null)[]>();
const gathers = (id: number, op: number, level: number, gives: number[]) => {
    const g = gather.get(id) ?? [null, null];
    g[op] = [level, gives];
    gather.set(id, g);
};
for (const [id, rest] of entries(read("extras/ObjectWoodcutting.xml")))
    gathers(id, 0, num(rest, "requiredLevel"), [num(rest, "logId")]);
for (const [id, rest] of entries(read("extras/ObjectMining.xml")))
    gathers(id, 0, num(rest, "requiredLvl"), [num(rest, "oreId")]);
// A spot's defs are its commands', in order; the level is its easiest fish's (ObjectFishingDef.getReqLevel).
for (const [id, rest] of entries(read("extras/ObjectFishing.xml"))) {
    blocks(rest, "ObjectFishingDef").forEach((d, op) => {
        const fish = blocks(d, "ObjectFishDef");
        gathers(
            id,
            op,
            Math.min(...fish.map((f) => num(f, "requiredLevel"))),
            fish.map((f) => num(f, "fishId")),
        );
    });
}
const sceneryId = (name: string) => {
    const i = scenery.rows.findIndex((s) => s[0] === name);
    if (i < 0) throw new Error(`no scenery ${name}`);
    return i;
};
// The stalls, as Thieving.java:831-847 has them: the level, and the loot. Their command is the second, "steal from".
const STALLS: [string, number, number[]][] = [
    ["Tea stall", 5, [739]],
    ["Bakers Stall", 5, [330]],
    ["Silk Stall", 20, [200]],
    ["Fur Stall", 35, [541]],
    ["Silver Stall", 50, [383]],
    ["Spices Stall", 65, [707]],
    ["gems Stall", 75, [160, 159, 158, 157]],
];
for (const [name, level, loot] of STALLS) gathers(sceneryId(name), 1, level, loot);
// Flax is picked by either command, at any level (Pick.java:16-17, :31).
for (const op of [0, 1]) gathers(sceneryId("flax"), op, 1, [675]);

const cooking = entries(read("extras/ItemCookingDef.xml")).map(([raw, rest]) => [
    raw,
    num(rest, "cookedId"),
    num(rest, "burnedId"),
    num(rest, "requiredLvl"),
]);

/** A constants enum of the server's code (content-api's generated constants), as name and id, past its comments. */
function constants(name: string): [string, number][] {
    const java = readFileSync(
        new URL(
            `../../../../../../content-api/src/generated/java/fastrsc/content/api/constants/${name}.java`,
            import.meta.url,
        ),
        "utf8",
    )
        .replace(/\/\*[\s\S]*?\*\//g, "")
        .replace(/\/\/.*$/gm, "");
    return [...java.matchAll(/^\s*([A-Z][A-Z0-9_]*)\((-?\d+)\)/gm)]
        .map((m): [string, number] => [m[1], Number(m[2])])
        .filter(([, id]) => id >= 0);
}
/** A prayer's or spell's constant: its name in capitals. */
const constantOf = (name: string) =>
    name
        .toUpperCase()
        .replace(/[^A-Z0-9]+/g, "_")
        .replace(/^_|_$/g, "");
const named = (names: string[]): [string, number][] => names.map((n, id) => [constantOf(n), id]);

const itemRow = (i: ItemRow) => {
    const [name, commands, stackable, members, wearable, price, level, skill] = i;
    return [name, commands, stackable, members, wearable, price, level, skill];
};
const healing = (id: number, row: ItemRow) => [...itemRow(row), heals.get(id) ?? 0];
const prayerNames = prayers.map((p) => field(p, "name"));
const spellNames = spells.map((s) => field(s, "name"));
/** A kind's rows, Kimchi's changes, where Kimchi's own start, and its constants by name. */
interface Table {
    rows: unknown[][];
    kimchi: [number, unknown[]][];
    stock: number;
    constants: [string, number][];
}
const kinds: Record<"item" | "npc" | "scenery" | "wall", Table> = {
    item: {rows: items.rows, kimchi: items.kimchi, stock: STOCK.items, constants: constants("ItemId")},
    npc: {rows: npcs.rows, kimchi: npcs.kimchi, stock: STOCK.npcs, constants: constants("NpcId")},
    scenery: {rows: scenery.rows, kimchi: scenery.kimchi, stock: STOCK.scenery, constants: constants("SceneryId")},
    wall: {rows: walls.rows, kimchi: walls.kimchi, stock: STOCK.walls, constants: constants("BoundaryId")},
};
for (const [kind, k] of Object.entries(kinds)) {
    const seen = new Set<string>();
    k.constants = k.constants.filter(([name, id]) => {
        if (seen.has(name)) throw new Error(`${kind} constant ${name} twice`);
        seen.add(name);
        return id < k.rows.length;
    });
}

/** Per realm, what opens an NPC's shop or bank (openerScan.ts): the menu answers, those that open one alone. */
interface Opener {
    id: number;
    kind: "shop" | "bank";
    answers: string[];
    quests: boolean;
    opens: boolean;
}
const openers = JSON.parse(readFileSync(new URL("./openers.json", import.meta.url), "utf8")) as Record<
    "radium" | "kimchi",
    Opener[]
>;
const openerRows = (os: Opener[]) => os.filter((o) => o.opens).map((o) => [o.id, o.kind, o.answers]);

const json = (v: unknown) => JSON.stringify(v);
const rows = (name: string, type: string, rs: unknown[]) =>
    `export const ${name}: readonly ${type}[] = [\n${rs.map((r) => `    ${json(r)},`).join("\n")}\n];\n`;
const ITEM = "[string, readonly string[], boolean, boolean, boolean, number, number, number, number]";
const NPC = "[string, string, string, number, number, number, number, number, boolean]";
const SCENERY = "[string, string, string, number, number, number, string]";
const WALL = "[string, string, string, string]";
const OPENER = '[number, "shop" | "bank", readonly string[]]';

const out = [
    "// The game's defs as each realm's conf loads them (realms.json) and upstream's extras: generated by gamedata/make.ts.",
    "",
    "/** The stock game's defs of each kind: ids from these on are Kimchi's custom defs, which Radium has none of. */",
    `export const STOCK = ${json(STOCK)};`,
    "",
    "/** By id, Radium's then Kimchi's: name, commands, stackable, members, wearable, base price, wield level, wield skill (its id), heals. */",
    rows(
        "ITEM_ROWS",
        ITEM,
        items.rows.map((r, id) => healing(id, r)),
    ),
    "/** The stock items Kimchi's conf changes, by id, as Kimchi has them. */",
    rows(
        "KIMCHI_ITEM_ROWS",
        `[number, ${ITEM}]`,
        items.kimchi.map(([id, r]) => [id, healing(id, r)]),
    ),
    "/** By id: name, its two commands, attack, strength, defense, hits, combat level, attackable. */",
    rows("NPC_ROWS", NPC, npcs.rows),
    "/** The stock NPCs Kimchi's conf changes. */",
    rows("KIMCHI_NPC_ROWS", `[number, ${NPC}]`, npcs.kimchi),
    "/** By id: name, its two commands, width, height, type (1 blocks its tiles), description. */",
    rows("SCENERY_ROWS", SCENERY, scenery.rows),
    "/** The stock scenery Kimchi's conf changes. */",
    rows("KIMCHI_SCENERY_ROWS", `[number, ${SCENERY}]`, scenery.kimchi),
    "/** By id: name, its two commands, description. */",
    rows("WALL_ROWS", WALL, walls.rows),
    "/** The stock walls Kimchi's conf changes. */",
    rows("KIMCHI_WALL_ROWS", `[number, ${WALL}]`, walls.kimchi),
    "/** The constants a script names defs by, the server code's names (content-api's constants): name, id. */",
    rows("ITEM_CONSTANTS", "[string, number]", kinds.item.constants),
    rows("NPC_CONSTANTS", "[string, number]", kinds.npc.constants),
    rows("SCENERY_CONSTANTS", "[string, number]", kinds.scenery.constants),
    rows("WALL_CONSTANTS", "[string, number]", kinds.wall.constants),
    rows("PRAYER_CONSTANTS", "[string, number]", named(prayerNames)),
    rows("SPELL_CONSTANTS", "[string, number]", named(spellNames)),
    "/** Radium's NPCs that a talk opens a shop or the bank of: id, which, the menu answers that open it in the order its menus ask them (openers.json). */",
    rows("MENU_OPENERS", OPENER, openerRows(openers.radium)),
    "/** Kimchi's, as MENU_OPENERS. */",
    rows("KIMCHI_MENU_OPENERS", OPENER, openerRows(openers.kimchi)),
    "/** By scenery id, what each of its two commands gathers: the level it needs and the items it gives. */",
    `export const GATHER: Readonly<Record<number, readonly ([number, readonly number[]] | null)[]>> = {\n${[...gather]
        .sort(([a], [b]) => a - b)
        .map(([id, g]) => `    ${id}: ${json(g)},`)
        .join("\n")}\n};\n`,
    "/** By raw item id: cooked id, burnt id, level. */",
    rows("COOKING_ROWS", "[number, number, number, number]", cooking),
    "/** By id: name, level. */",
    rows(
        "PRAYER_ROWS",
        "[string, number]",
        prayers.map((p) => [field(p, "name"), num(p, "reqLevel")]),
    ),
    "/** Every quest, in the quest list's order: id, name, quest points, Kimchi only (a custom quest, which Radium has not). */",
    rows(
        "QUEST_ROWS",
        "[number, string, number, boolean]",
        questList().map((q) => [q.id, q.name, q.questPoints, q.id > LEGENDS_QUEST]),
    ),
    "/** By id: name, level, type (0 teleport, 2 at a mob, 3 at an item, 5 at scenery, 6 on oneself), runes, members. */",
    rows(
        "SPELL_ROWS",
        "[string, number, number, readonly (readonly [number, number])[], boolean]",
        spells.map((s) => [
            field(s, "name"),
            num(s, "reqLevel"),
            num(s, "type"),
            blocks(s, "entry").map((e) => [...e.matchAll(/<int>(\d+)<\/int>/g)].map((m) => Number(m[1]))),
            field(s, "members") === "true",
        ]),
    ),
].join("\n");
writeFileSync(new URL("./defs.ts", import.meta.url), out);

// The scripts' types: each def's constant typed with its values, as the bot reads them (defFact), and the names
// `byName` takes; global, as the API is. A kind's stock defs, which both realms have, are a file in scripts/defs/; the
// defs only Kimchi has, and their names, are a file in scripts/defs/kimchi/ that adds to its interfaces. Where Kimchi's
// conf changes a stock def, a value is either realm's: one property has one type, whichever files declare it.
const {defFact} = await import("../lang/defFacts.ts");
const {defValue} = await import("../lang/value.ts");
const {ANSWER_ITEM, STEP} = await import("../lang/costs.ts");

type Kind = keyof typeof kinds | "prayer" | "spell";
type Realm = "radium" | "kimchi";
/** The fields a kind's def declares (scripts/bot.d.ts), in its order; defTypes.test.ts checks them against it. */
const FIELDS: Record<Kind, readonly string[]> = {
    item: [
        "id",
        "name",
        "commands",
        "stackable",
        "members",
        "value",
        "heals",
        "wearable",
        "wieldLevel",
        "wieldSkill",
        "kind",
    ],
    npc: ["id", "name", "commands", "combatLevel", "maxHit", "attack", "strength", "defense", "hits", "kind"],
    scenery: ["id", "name", "commands", "width", "height", "level", "gives", "level2", "gives2", "kind"],
    wall: ["id", "name", "commands", "kind"],
    prayer: ["id", "name", "level", "kind"],
    spell: ["id", "name", "level", "kind"],
};
const CONSTS = {
    item: "ItemId",
    npc: "NpcId",
    scenery: "SceneryId",
    wall: "WallId",
    prayer: "PrayerId",
    spell: "SpellId",
};
const NAMES = {
    item: "ItemName",
    npc: "NpcName",
    scenery: "SceneryName",
    wall: "WallName",
    prayer: "PrayerName",
    spell: "SpellName",
};
const FILES = {item: "items", npc: "npcs", scenery: "scenery", wall: "walls", prayer: "prayers", spell: "spells"};
const PLURAL = {item: "items", npc: "NPCs", scenery: "scenery", wall: "walls", prayer: "prayers", spell: "spells"};
const DOCS = {
    item: "An item, as the game names it.",
    npc: "An NPC, as the game names it.",
    scenery: "Scenery, as the game names it.",
    wall: "A wall, a door or a window, as the game names it.",
    prayer: "A prayer, as the prayer menu names it.",
    spell: "A spell, as the spell book names it.",
};
/** Every kind's constants, name and id. */
const CONSTANTS: Record<Kind, [string, number][]> = {
    item: kinds.item.constants,
    npc: kinds.npc.constants,
    scenery: kinds.scenery.constants,
    wall: kinds.wall.constants,
    prayer: named(prayerNames),
    spell: named(spellNames),
};
/** An item's constant, by id: what a scenery's `gives` names it by. */
const itemConstant = new Map<number, string>();
for (const [n, id] of CONSTANTS.item) if (!itemConstant.has(id)) itemConstant.set(id, n);

const facts = (kind: Kind, id: number, realm: Realm) =>
    FIELDS[kind].map((f) => defFact(defValue(kind, id), f, realm) as unknown);
/** A fact as a literal type: NaN, which has none, as number; a list as a tuple; an item as its constant's type. */
function literal(v: unknown): string {
    if (typeof v === "number") return Number.isNaN(v) ? "number" : String(v);
    if (typeof v === "string" || typeof v === "boolean") return json(v);
    if (Array.isArray(v)) return `[${v.map(literal).join(", ")}]`;
    const d = v as {def: string; id: number};
    const n = itemConstant.get(d.id);
    if (d.def !== "item" || n === undefined) throw new Error(`no constant for the ${d.def} ${d.id}`);
    return `ItemIds[${json(n)}]`;
}
/**
 * A def's type's fields: its values, either realm's where they differ, then its kind's brand; one object type, which is
 * its kind's def with its commands. An intersection with the def's interface would say the same, but costs the checker each
 * property it reads.
 */
function typeOf(kind: Kind, id: number): string[] {
    const kimchi = facts(kind, id, "kimchi");
    const radium = id < stockOf(kind) ? facts(kind, id, "radium") : kimchi;
    const values = FIELDS[kind].map((f, i) => {
        const [r, k] = [literal(radium[i]), literal(kimchi[i])];
        return `${f}: ${r === k ? r : `${r} | ${k}`}`;
    });
    return [...values, `[defKind]: ${json(kind)}`];
}
/** The names, sorted, as an interface's keys: `byName` takes its keys, and a realm's file adds to them. */
const keys = (name: string, names: string[]) => [
    `interface ${name}s {`,
    ...[...new Set(names)]
        .filter((n) => n.trim() !== "")
        .sort()
        .map((n) => `    readonly ${json(n)}: true;`),
    "}",
];
/** How a def only Kimchi has says so. */
const KIMCHI_ONLY = "    /** Kimchi only: on Radium, using it stops the bot. */";
/** A def's constant, its type's fields on one line, or one a line where that is wider than the scripts' 80 columns. */
const constant = (kind: Kind, name: string, id: number) => {
    const fields = typeOf(kind, id);
    const line = `    readonly ${name}: {${fields.join("; ")}};`;
    return [
        ...(id >= stockOf(kind) ? [KIMCHI_ONLY] : []),
        ...(line.length <= 80 ? [line] : [`    readonly ${name}: {`, ...fields.flatMap(fieldLines), "    };"]),
    ];
};
/** A def's field on a line of its own, or a list one item a line where that is wider than 80 columns. */
const fieldLines = (f: string) => {
    const m = /^(\w+): \[(.*)\]$/.exec(f);
    if (`        ${f};`.length <= 80 || !m) return [`        ${f};`];
    return [`        ${m[1]}: [`, ...m[2].split(", ").map((x) => `            ${x},`), "        ];"];
};
const ALL: readonly Kind[] = ["item", "npc", "scenery", "wall", "prayer", "spell"];
const stockOf = (kind: Kind) => (kind === "prayer" || kind === "spell" ? Infinity : kinds[kind].stock);
const namesOf = (kind: Kind, ids: number[]) => ids.map((id) => defFact(defValue(kind, id), "name", "kimchi") as string);
/** What reading a kind's defs costs, as the interpreter charges it (bot.d.ts's def types say each field's). */
const costLines = (kind: Kind) => {
    const lists = FIELDS[kind].filter((f) => f === "commands" || f.startsWith("gives"));
    return lists.length === 0
        ? [`// @cost ${String(STEP)} CPU to name a def or read one of its fields.`]
        : [
              `// @cost ${String(STEP)} CPU to name a def or read one of its fields; a list field`,
              `// (${lists.map((f) => `\`${f}\``).join(", ")}) +${String(ANSWER_ITEM)} CPU per item.`,
          ];
};
const range = (from: number, to: number) => Array.from({length: to - from}, (_, i) => from + i);
const countOf = (kind: Kind) =>
    kind === "prayer" ? prayerNames.length : kind === "spell" ? spellNames.length : kinds[kind].rows.length;

for (const kind of ALL) {
    const stock = Math.min(stockOf(kind), countOf(kind));
    const shared = namesOf(kind, range(0, stock));
    const out = [
        `// The ${PLURAL[kind]} both realms have, with their values: generated by gamedata/make.ts.`,
        "// A value Kimchi's conf changes is either realm's.",
        ...(stock < countOf(kind) ? [`// Kimchi's own are in @fastrsc/kimchi's defs/${FILES[kind]}.d.ts.`] : []),
        ...costLines(kind),
        "",
        `/** ${DOCS[kind]} */`,
        // `& string` changes no value, but TypeScript shows a bare `keyof` alias as `keyof ...` in hovers and errors.
        `type ${NAMES[kind]} = keyof ${NAMES[kind]}s & string;`,
        "",
        `/** The names of the ${PLURAL[kind]}. */`,
        ...keys(NAMES[kind], shared),
        "",
        `/** The ${PLURAL[kind]} by the server's names for them. */`,
        `declare const ${CONSTS[kind]}: ${CONSTS[kind]}s;`,
        "",
        `interface ${CONSTS[kind]}s {`,
        ...CONSTANTS[kind].filter(([, id]) => id < stock).flatMap(([n, id]) => constant(kind, n, id)),
        "}",
        "",
    ];
    writeFileSync(new URL(`../scripts/defs/${FILES[kind]}.d.ts`, import.meta.url), out.join("\n"));
    if (stock === countOf(kind)) continue;
    const known = new Set(shared);
    const kimchi = [
        `// The ${PLURAL[kind]} only Kimchi has, added to those both realms have`,
        `// (@fastrsc/radium's defs/${FILES[kind]}.d.ts): generated by gamedata/make.ts.`,
        ...costLines(kind),
        "",
        ...keys(
            NAMES[kind],
            namesOf(kind, range(stock, countOf(kind))).filter((n) => !known.has(n)),
        ),
        "",
        `interface ${CONSTS[kind]}s {`,
        ...CONSTANTS[kind].filter(([, id]) => id >= stock).flatMap(([n, id]) => constant(kind, n, id)),
        "}",
        "",
    ];
    writeFileSync(new URL(`../scripts/defs/kimchi/${FILES[kind]}.d.ts`, import.meta.url), kimchi.join("\n"));
}
const faults = stageTableFaults();
if (faults.length > 0) throw new Error(`gamedata/quests.ts is not the server's stages:\n${faults.join("\n")}`);
const quests = questDeclarations();
writeFileSync(new URL("../scripts/defs/quests.d.ts", import.meta.url), quests.radium);
writeFileSync(new URL("../scripts/defs/kimchi/quests.d.ts", import.meta.url), quests.kimchi);
console.log(
    `${items.rows.length} items, ${npcs.rows.length} NPCs, ${scenery.rows.length} scenery, ${walls.rows.length} walls`,
);

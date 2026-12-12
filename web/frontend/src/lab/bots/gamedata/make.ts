// Writes the game's data the bot language reads from upstream's defs: gamedata/defs.ts, the tables, and
// scripts/names.d.ts, the names a script may write. Run it again when upstream's defs change:
//
//   node web/frontend/src/lab/bots/gamedata/make.ts <upstream checkout>
//
// Only the stock game's: ItemDefs.json, NpcDefs.json, GameObjectDef.xml, DoorDef.xml, PrayerDef.xml, SpellDef.xml and
// extras/, not the custom defs beside them.

import {readFileSync, writeFileSync} from "node:fs";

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

interface ItemJson {
    id: number;
    name: string;
    command: string;
    isMembersOnly: number;
    isStackable: number;
    isWearable: number;
    basePrice: number;
    requiredLevel: number;
    requiredSkillID: number;
}
interface NpcJson {
    id: number;
    name: string;
    command: string;
    command2: string;
    attack: number;
    strength: number;
    defense: number;
    hits: number;
    combatlvl: number;
    attackable: number;
}

const items = (JSON.parse(read("ItemDefs.json")) as {item: ItemJson[]}).item;
const npcs = (JSON.parse(read("NpcDefs.json")) as {npcs: NpcJson[]}).npcs;
for (const [i, x] of [...items.entries(), ...npcs.entries()]) if (x.id !== i) throw new Error(`id ${x.id} at ${i}`);

const heals = new Map(
    entries(read("extras/ItemEdibleHeals.xml")).map(([id, rest]) => [
        id,
        Number(/<int>(-?\d+)<\/int>/.exec(rest)?.[1]),
    ]),
);

const scenery = blocks(read("GameObjectDef.xml"), "GameObjectDef");
const walls = blocks(read("DoorDef.xml"), "DoorDef");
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
    const i = scenery.findIndex((s) => field(s, "name") === name);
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

// Every rock the game has is a "Rock", what it holds told by its id alone: the language names one by its ore, "Iron
// rocks", and one mined empty "Rocks".
const sceneryName = (id: number) => {
    const name = field(scenery[id], "name");
    if (name !== "Rock") return name;
    const ore = gather.get(id)?.[0]?.[1][0];
    if (ore === undefined) return "Rocks";
    const metal = items[ore].name.replace(/ ore$/, "");
    return `${metal.charAt(0).toUpperCase()}${metal.slice(1)} rocks`;
};

const cooking = entries(read("extras/ItemCookingDef.xml")).map(([raw, rest]) => [
    raw,
    num(rest, "cookedId"),
    num(rest, "burnedId"),
    num(rest, "requiredLvl"),
]);

const json = (v: unknown) => JSON.stringify(v);
const rows = (name: string, type: string, rs: unknown[]) =>
    `export const ${name}: readonly ${type}[] = [\n${rs.map((r) => `    ${json(r)},`).join("\n")}\n];\n`;

const out = [
    "// Upstream's defs (server/conf/server/defs), as gamedata/make.ts reads them: generated, run make.ts again to change.",
    "",
    "/** By id: name, command, stackable, members, wearable, base price, wield level, wield skill (its id), heals. */",
    rows(
        "ITEM_ROWS",
        "[string, string, boolean, boolean, boolean, number, number, number, number]",
        items.map((i) => [
            i.name,
            i.command,
            i.isStackable === 1,
            i.isMembersOnly === 1,
            i.isWearable === 1,
            i.basePrice,
            i.requiredLevel,
            i.requiredSkillID,
            heals.get(i.id) ?? 0,
        ]),
    ),
    "/** By id: name, its two commands, attack, strength, defense, hits, combat level, attackable. */",
    rows(
        "NPC_ROWS",
        "[string, string, string, number, number, number, number, number, boolean]",
        npcs.map((n) => [
            n.name,
            n.command,
            n.command2,
            n.attack,
            n.strength,
            n.defense,
            n.hits,
            n.combatlvl,
            n.attackable === 1,
        ]),
    ),
    "/** By id: name, its two commands, width, height, type (1 blocks its tiles), description. */",
    rows(
        "SCENERY_ROWS",
        "[string, string, string, number, number, number, string]",
        scenery.map((s, id) => [
            sceneryName(id),
            field(s, "command1"),
            field(s, "command2"),
            num(s, "width"),
            num(s, "height"),
            num(s, "type"),
            field(s, "description"),
        ]),
    ),
    "/** By id: name, its two commands, description. */",
    rows(
        "WALL_ROWS",
        "[string, string, string, string]",
        walls.map((w) => [field(w, "name"), field(w, "command1"), field(w, "command2"), field(w, "description")]),
    ),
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

/** A union of names, sorted, as prettier writes one. */
const union = (doc: string, name: string, names: string[]) =>
    `/** ${doc} */\nexport type ${name} =\n${[...new Set(names)]
        .filter((n) => n.trim() !== "")
        .sort()
        .map((n) => `    | ${json(n)}`)
        .join("\n")};\n`;
const names = [
    "// The names of the game's things, as upstream's defs name them: generated by gamedata/make.ts.",
    "",
    union(
        "An item, as the game names it.",
        "ItemName",
        items.map((i) => i.name),
    ),
    union(
        "An NPC, as the game names it.",
        "NpcName",
        npcs.map((n) => n.name),
    ),
    union(
        "Scenery, as the game names it; rocks by their ore.",
        "SceneryName",
        scenery.map((_, id) => sceneryName(id)),
    ),
    union(
        "A wall, a door or a window, as the game names it.",
        "WallName",
        walls.map((w) => field(w, "name")),
    ),
    union(
        "A prayer, as the prayer menu names it.",
        "PrayerName",
        prayers.map((p) => field(p, "name")),
    ),
    union(
        "A spell, as the spell book names it.",
        "SpellName",
        spells.map((s) => field(s, "name")),
    ),
].join("\n");
writeFileSync(new URL("../scripts/names.d.ts", import.meta.url), names);
console.log(`${items.length} items, ${npcs.length} NPCs, ${scenery.length} scenery, ${walls.length} walls`);

// A small area of the game, served as the RSC server serves it, for trying the bot language without a server: the bot
// sends the client's packets and sees what the client sees. Trees and rocks deplete and respawn; chopping, mining,
// fishing, picking, cooking, spinning, shearing and cutting are batches the progress bar shows, and a walk ends a batch;
// the banker and the shopkeepers talk before their windows open; goblins drop bones and coins; a baker and a guard
// watch the bakers stall; a man has a pocket to pick; two other players chop the trees, and a mugger attacks. The
// script runs only when something it read changed or a variable it keeps did, else its last run's commands are sent
// again, as running it would send them; `always` runs it every tick.

import {
    changedFact,
    compare,
    get,
    watch,
    VIEW,
    type ClientView,
    type Fact,
    type Packet,
    type Reads,
    type Ref,
} from "./world.ts";
import {
    cooking,
    item as itemData,
    itemNamed,
    npc as npcData,
    prayerNamed,
    scenery as sceneryData,
    SKILLS,
    spellNamed,
    wall as wallData,
    type ItemData,
} from "./gamedata/index.ts";
import {COMBAT_STYLES, hostOf} from "./lang/host.ts";
import type {Compiled} from "./lang/ir.ts";
import {tick, type Host, type State, type TickResult} from "./lang/run.ts";

export const W = 40;
export const H = 24;
export const TICK_MS = 640;
export const INV_SIZE = 30;
const WILD_ROWS = 3;
/** The progress bar goes 3 ticks after its batch ends. */
const BAR_TAIL = 3;

export const Tile = {Grass: 0, Water: 1, Bridge: 2, Bank: 3, Wild: 4, Shop: 5, Floor: 6} as const;
export type Tile = (typeof Tile)[keyof typeof Tile];

/** The map's labels: the lab's, for the person watching; a bot sees none of them. */
export interface Spot {
    name: string;
    x: number;
    y: number;
    r: number;
}

export const SPOTS: Spot[] = [
    {name: "Bank", x: 3, y: 9, r: 2},
    {name: "Lumbridge", x: 4, y: 15, r: 1},
    {name: "Bob's Axes", x: 7, y: 4, r: 1},
    {name: "General store", x: 25, y: 5, r: 1},
    {name: "Willows", x: 19, y: 7, r: 3},
    {name: "Oaks", x: 15, y: 4, r: 2},
    {name: "Mine", x: 22, y: 14, r: 2},
    {name: "Goblins", x: 14, y: 14, r: 2},
    {name: "Wilderness", x: 20, y: 1, r: 1},
    {name: "Fishing", x: 9, y: 14, r: 2},
    {name: "Kitchen", x: 15, y: 20, r: 1},
    {name: "Market", x: 33, y: 7, r: 3},
    {name: "Sheep", x: 33, y: 15, r: 2},
    {name: "Flax", x: 33, y: 21, r: 1},
];

const LUMBRIDGE = {x: 4, y: 15};
export const BRIDGE = {x: 10, y: 9};

/** The items the lab knows, by the game's names, and their ids (ItemDefs.json): what it draws, and what it deals in. */
export const ITEMS: Record<string, {id: number}> = Object.fromEntries(
    [
        "Coins",
        "Logs",
        "Oak Logs",
        "Willow Logs",
        "copper ore",
        "iron ore",
        "tin ore",
        "coal",
        "uncut sapphire",
        "uncut emerald",
        "uncut ruby",
        "uncut diamond",
        "sapphire",
        "emerald",
        "ruby",
        "diamond",
        "chisel",
        "Bones",
        "Trout",
        "Lobster",
        "Shark",
        "bronze Axe",
        "Iron Axe",
        "Steel Axe",
        "Mithril Axe",
        "Adamantite Axe",
        "rune Axe",
        "Bronze Pickaxe",
        "Iron Pickaxe",
        "Net",
        "Fishing Rod",
        "Fishing Bait",
        "Harpoon",
        "Lobster Pot",
        "Raw Shrimp",
        "Shrimp",
        "Raw Anchovies",
        "Anchovies",
        "Raw Sardine",
        "Sardine",
        "Raw Herring",
        "Herring",
        "Raw Tuna",
        "Tuna",
        "Raw Swordfish",
        "Swordfish",
        "Raw Lobster",
        "Burnt fish",
        "Burnt Swordfish",
        "Burnt Lobster",
        "Cake",
        "shears",
        "wool",
        "Ball of wool",
        "flax",
        "bow string",
        "banana",
        "Air-Rune",
        "Mind-Rune",
        "Water-Rune",
        "Earth-Rune",
        "Fire-Rune",
        "Nature-Rune",
        "Law-Rune",
    ].map((name) => [name, {id: itemNamed(name)?.id ?? -1}]),
);

const itemOf = (name: string): ItemData | null => itemNamed(name);

/** The scenery the lab places, by its own label: its id (GameObjectDef.xml), and so its name and commands. */
export const SCENERY_IDS: Record<string, number> = {
    Tree: 1,
    "Oak Tree": 306,
    "Willow Tree": 307,
    Treestump: 4,
    "Copper rock": 100,
    "Iron rock": 102,
    "Tin rock": 104,
    "Coal rock": 110,
    "Empty rock": 98,
    "Net spot": 193,
    "Harpoon spot": 194,
    Range: 11,
    "Spinning wheel": 121,
    Crate: 290,
    Flax: 313,
    "Bakers Stall": 322,
    "Empty stall": 341,
};
const ID = SCENERY_IDS;

/** The walls the lab places, by the game's names, and their ids (DoorDef.xml). */
export const WALL_IDS: Record<string, number> = {Wall: 0, Doorframe: 1, Door: 2, Fence: 4};

/** Best last: a better axe chops more often. */
const AXES = ["bronze Axe", "Iron Axe", "Steel Axe", "Mithril Axe", "Adamantite Axe", "rune Axe"];
const PICKAXES = ["Bronze Pickaxe", "Iron Pickaxe"];

/** A tree or rock: how often it is tried, how likely a try succeeds and depletes it, and what it is depleted. */
interface Growth {
    every: number;
    chance: number;
    depletes: number;
    depleted: number;
}

const GROWTH: Record<number, Growth> = {
    [ID.Tree]: {every: 4, chance: 0.3, depletes: 1, depleted: ID.Treestump},
    [ID["Oak Tree"]]: {every: 4, chance: 0.2, depletes: 1 / 8, depleted: ID.Treestump},
    [ID["Willow Tree"]]: {every: 4, chance: 0.25, depletes: 1 / 8, depleted: ID.Treestump},
    [ID["Copper rock"]]: {every: 3, chance: 0.35, depletes: 1, depleted: ID["Empty rock"]},
    [ID["Iron rock"]]: {every: 3, chance: 0.2, depletes: 1, depleted: ID["Empty rock"]},
    [ID["Tin rock"]]: {every: 3, chance: 0.35, depletes: 1, depleted: ID["Empty rock"]},
    [ID["Coal rock"]]: {every: 3, chance: 0.15, depletes: 1, depleted: ID["Empty rock"]},
};

/**
 * A fishing spot's commands: the tackle each needs (and its bait), and the level each fish needs, as
 * extras/ObjectFishing.xml has them.
 */
const TACKLE: Record<
    number,
    [{tool: string; bait?: string; verb: string}, {tool: string; bait?: string; verb: string}]
> = {
    [ID["Net spot"]]: [
        {tool: "Net", verb: "net"},
        {tool: "Fishing Rod", bait: "Fishing Bait", verb: "bait"},
    ],
    [ID["Harpoon spot"]]: [
        {tool: "Harpoon", verb: "harpoon"},
        {tool: "Lobster Pot", verb: "catch"},
    ],
};
const FISH_LEVELS: Record<string, number> = {
    "Raw Shrimp": 1,
    "Raw Anchovies": 15,
    "Raw Sardine": 5,
    "Raw Herring": 10,
    "Raw Tuna": 35,
    "Raw Swordfish": 50,
    "Raw Lobster": 40,
};

/** What a chisel makes of an uncut gem, and the Crafting level it needs (extras/ItemGemDef.xml). */
const GEMS: Record<string, [string, number]> = {
    "uncut sapphire": ["sapphire", 20],
    "uncut emerald": ["emerald", 27],
    "uncut ruby": ["ruby", 34],
    "uncut diamond": ["diamond", 43],
};

export interface Scenery {
    id: number;
    /** Its game id now, and standing. */
    kind: number;
    base: number;
    x: number;
    y: number;
    respawnAt: number;
}

/** A wall on a tile's edge: `dir` 0 on its north edge, 1 on its west edge. */
export interface Wall {
    id: number;
    kind: number;
    x: number;
    y: number;
    dir: 0 | 1;
}

interface Other {
    id: number;
    name: string;
    x: number;
    y: number;
    /** The tree it chops. */
    chopping: number | null;
    leaveAt: number;
}

export interface Npc {
    id: number;
    /** Its game id (NpcDefs.json). */
    def: number;
    name: string;
    x: number;
    y: number;
    homeX: number;
    homeY: number;
    /** How far from home it wanders. */
    roam: number;
    hp: number;
    maxHp: number;
    respawnAt: number;
    /** It stands still: a banker, a shopkeeper, the baker. */
    fixed: boolean;
}

interface Pile {
    id: number;
    x: number;
    y: number;
    item: string;
    n: number;
    until: number;
}

export interface Slot {
    item: string;
    amount: number;
    worn: boolean;
}

/** A shop: who keeps it, the option that opens it, and its stock, priced at its buy modifier of each base price. */
export interface Shop {
    name: string;
    owner: string;
    greeting: string;
    options: string[];
    stock: Record<string, {n: number; price: number}>;
}

interface LogLine {
    tick: number;
    /** Its place among every line logged. */
    n: number;
    text: string;
    /** A server message the client shows; else the lab's own note. */
    server: boolean;
}

type BatchKind = "chop" | "mine" | "fish" | "pick" | "cook" | "spin" | "shear" | "cut";

export interface Sim {
    tick: number;
    seed: number;
    tiles: Tile[];
    walls: Wall[];
    blocked: boolean;
    me: {x: number; y: number; hp: number; maxHp: number; inv: Slot[]};
    levels: Record<string, number>;
    fatigue: number;
    bank: Record<string, number>;
    /** The bank as the client last saw it open, in this session or one before; null when it never was. */
    bankSeen: Record<string, number> | null;
    scenery: Scenery[];
    others: Other[];
    npcs: Npc[];
    ground: Pile[];
    nextPile: number;
    shops: Shop[];
    /** The walk the bot sent: where to, and the tiles left. */
    walk: {x: number; y: number; path: {x: number; y: number}[]} | null;
    /** What the bot clicked, done when it gets there: a command, or an item used on it. */
    pending: {k: "interact" | "talkTo" | "attack" | "take" | "use"; ref: Ref; op: 1 | 2; slot: number} | null;
    /**
     * A batched action: what it is, on what (scenery or NPC, by index), with which item and command, the next
     * attempt's tick, the attempts done and in all; `stopping` after a walk.
     */
    batch: {
        k: BatchKind;
        on: number;
        op: 1 | 2;
        item: string;
        nextAt: number;
        done: number;
        total: number;
        stopping: boolean;
    } | null;
    /** The tick the progress bar goes, once its batch ended. */
    barUntil: number;
    /** A theft under way: from the stall, or the NPC's pocket, settled on `at`. */
    theft: {stall: number; npc: number; at: number} | null;
    /** An NPC's talk: its menu opens on `menuAt`. */
    talk: {npc: number; menuAt: number} | null;
    menu: {npc: number; options: string[]} | null;
    /** The window opening on `at`, or open. */
    window: {k: "bank" | "shop"; npc: number; at: number} | null;
    /** The fight the bot is in, and its opponent's swings; `theirs` when the NPC started it. */
    combat: {npc: Npc; rounds: number; theirs: boolean} | null;
    combatStyle: number;
    /** The prayers on, and the drain toward the next point. */
    prayers: string[];
    drain: number;
    deaths: number;
    stopped: string | null;
    outOfStock: boolean;
    /** Coins after a death. */
    respawnCoins: number;
    log: LogLine[];
    logged: number;
    /** The log's lines that came since the tick before this one, by `n`. */
    heard: {from: number; to: number};
    /** What the script's latest run read. */
    reads: Reads | null;
    /** Run every tick, not only when something read changed: for checking the two agree. */
    always: boolean;
    /** Recent ticks: what changed to evaluate again, or null when nothing did and the tick was skipped. */
    evals: {tick: number; why: string | null}[];
    /** The latest click the bot made on the world: on a tile to walk there, or on something to act on it. */
    click: {x: number; y: number; kind: "walk" | "act"; seq: number} | null;
    /** The warnings when the script last ran, by place and reason, so each is logged once. */
    warnings: string[];
    /** A bot script's latest tick, and the script it ran. */
    run: TickResult | null;
    runFor: Script | null;
}

/** A bot script, compiled, with its state: its top-level variables, which it changes as it runs. */
export interface Script {
    program: Compiled;
    library: Compiled;
    state: State;
    consts: State;
}

const spot = (name: string) => SPOTS.find((s) => s.name === name) ?? {name, x: 0, y: 0, r: 0};

function makeTiles(): Tile[] {
    const t: Tile[] = [];
    const shops = ["Bob's Axes", "General store"].map(spot);
    for (let y = 0; y < H; y++) {
        for (let x = 0; x < W; x++) {
            let k: Tile = Tile.Grass;
            if (y < WILD_ROWS) k = Tile.Wild;
            if (x === 10 || x === 11) k = y === BRIDGE.y ? Tile.Bridge : Tile.Water;
            if (x >= 1 && x <= 5 && y >= 7 && y <= 11) k = Tile.Bank;
            if (shops.some((sp) => dist(x, y, sp.x, sp.y) <= sp.r)) k = Tile.Shop;
            if (x >= 13 && x <= 17 && y >= 19 && y <= 21) k = Tile.Floor;
            t.push(k);
        }
    }
    return t;
}

/** The walls of a building over the tiles from (x0, y0) to (x1, y1), and its ways in: walls of another kind. */
function building(x0: number, y0: number, x1: number, y1: number, kind: number, ways: Omit<Wall, "id">[]) {
    const out: Omit<Wall, "id">[] = [];
    for (let x = x0; x <= x1; x++) out.push({kind, x, y: y0, dir: 0}, {kind, x, y: y1 + 1, dir: 0});
    for (let y = y0; y <= y1; y++) out.push({kind, x: x0, y, dir: 1}, {kind, x: x1 + 1, y, dir: 1});
    return out.map((w) => ways.find((d) => d.x === w.x && d.y === w.y && d.dir === w.dir) ?? w);
}

function makeWalls(): Wall[] {
    const {Wall: WALL, Doorframe, Door, Fence} = WALL_IDS;
    const ws = [
        ...building(1, 7, 5, 11, WALL, [{kind: Doorframe, x: 6, y: 9, dir: 1}]),
        ...building(6, 3, 8, 5, WALL, [{kind: Doorframe, x: 7, y: 6, dir: 0}]),
        ...building(24, 4, 26, 6, WALL, [{kind: Doorframe, x: 25, y: 7, dir: 0}]),
        ...building(13, 19, 17, 21, WALL, [{kind: Door, x: 15, y: 19, dir: 0}]),
        // The pen's way in has no fence.
        ...building(30, 13, 36, 17, Fence, []).filter((w) => !(w.dir === 1 && w.x === 30 && w.y === 15)),
    ];
    return ws.map((w, id) => ({...w, id}));
}

const SHOPS: Shop[] = [
    {
        name: "Bob's Axes",
        owner: "Bob",
        greeting: "Hello. How can I help you?",
        options: ["Give me a quest!", "Have you anything to sell?"],
        // BobsAxes.java:21: a buy modifier of 100.
        stock: stock(100, {"Bronze Pickaxe": 5, "bronze Axe": 10, "Iron Axe": 5, "Steel Axe": 3, "Iron Pickaxe": 2}),
    },
    {
        name: "General store",
        owner: "Shopkeeper",
        greeting: "Can I help you at all?",
        options: ["Yes please. What are you selling?", "No thanks"],
        stock: stock(130, {"bronze Axe": 2, "Bronze Pickaxe": 2, shears: 2, chisel: 2, Net: 3, "Fishing Bait": 200}),
    },
];

/** A shop's stock, each priced at its usual stock as Shop.java:223 prices it: the buy modifier of the base price. */
function stock(buyModifier: number, n: Record<string, number>): Shop["stock"] {
    return Object.fromEntries(
        Object.entries(n).map(([item, k]) => [
            item,
            {n: k, price: Math.floor((buyModifier * (itemOf(item)?.value ?? 0)) / 100)},
        ]),
    );
}

const BANK_OPTION = "I'd like to access my bank account please";

/** The NPCs' game ids (NpcDefs.json). */
const NPC_IDS = {
    Banker: 95,
    Bob: 1,
    Shopkeeper: 55,
    mugger: 21,
    Goblin: 62,
    Baker: 325,
    Guard: 321,
    Man: 11,
    Sheep: 2,
} as const;

export function newSim(seed = 1): Sim {
    let id = 0;
    const scenery = (label: string, x: number, y: number): Scenery => ({
        id: id++,
        kind: ID[label],
        base: ID[label],
        x,
        y,
        respawnAt: 0,
    });
    let npcId = 0;
    const npc = (key: keyof typeof NPC_IDS, x: number, y: number, fixed = false, roam = 3): Npc => {
        const d = npcData(NPC_IDS[key]);
        return {
            id: npcId++,
            def: d.id,
            name: d.name,
            x,
            y,
            homeX: x,
            homeY: y,
            roam,
            hp: d.hits,
            maxHp: d.hits,
            respawnAt: 0,
            fixed,
        };
    };
    const bank = {Lobster: 4, Trout: 20, "Iron Axe": 1};
    return {
        tick: 0,
        seed,
        tiles: makeTiles(),
        walls: makeWalls(),
        blocked: false,
        me: {
            x: 3,
            y: 9,
            hp: 30,
            maxHp: 30,
            inv: [
                {item: "bronze Axe", amount: 1, worn: false},
                {item: "Bronze Pickaxe", amount: 1, worn: false},
                ...Array.from({length: 3}, () => ({item: "Trout", amount: 1, worn: false})),
            ],
        },
        levels: {
            Attack: 30,
            Defense: 30,
            Strength: 30,
            Hits: 30,
            Ranged: 1,
            Prayer: 20,
            Magic: 25,
            Cooking: 30,
            Woodcut: 30,
            Fletching: 1,
            Fishing: 30,
            Firemaking: 1,
            Crafting: 25,
            Smithing: 1,
            Mining: 30,
            Herblaw: 1,
            Agility: 1,
            Thieving: 10,
        },
        fatigue: 0,
        bank,
        bankSeen: {...bank},
        scenery: [
            scenery("Willow Tree", 17, 5),
            scenery("Willow Tree", 20, 5),
            scenery("Willow Tree", 22, 7),
            scenery("Willow Tree", 18, 8),
            scenery("Willow Tree", 21, 9),
            scenery("Willow Tree", 16, 10),
            scenery("Oak Tree", 14, 3),
            scenery("Oak Tree", 13, 5),
            scenery("Iron rock", 21, 13),
            scenery("Iron rock", 23, 13),
            scenery("Iron rock", 22, 15),
            scenery("Copper rock", 24, 15),
            scenery("Copper rock", 20, 15),
            scenery("Tin rock", 20, 13),
            scenery("Tin rock", 25, 13),
            scenery("Coal rock", 23, 16),
            scenery("Net spot", 10, 13),
            scenery("Net spot", 10, 16),
            scenery("Harpoon spot", 11, 5),
            scenery("Harpoon spot", 11, 15),
            scenery("Range", 13, 19),
            scenery("Spinning wheel", 17, 19),
            scenery("Bakers Stall", 32, 6),
            scenery("Crate", 30, 7),
            scenery("Crate", 35, 9),
            ...[31, 33, 35].flatMap((x) => [scenery("Flax", x, 20), scenery("Flax", x + 1, 21)]),
        ],
        others: [
            {id: 0, name: "Woody12", x: 24, y: 10, chopping: null, leaveAt: 0},
            {id: 1, name: "Zezima", x: 17, y: 12, chopping: null, leaveAt: 0},
        ],
        npcs: [
            npc("Banker", 1, 9, true),
            npc("Bob", 7, 3, true),
            npc("Shopkeeper", 25, 4, true),
            npc("mugger", 25, 11),
            npc("Goblin", 13, 13),
            npc("Goblin", 15, 15),
            npc("Goblin", 13, 16),
            npc("Baker", 34, 6, true),
            npc("Guard", 33, 10, false, 2),
            npc("Man", 28, 12, false, 2),
            npc("Sheep", 32, 14, false, 2),
            npc("Sheep", 34, 16, false, 2),
            npc("Sheep", 35, 14, false, 2),
        ],
        ground: [],
        nextPile: 0,
        shops: SHOPS.map((sh) => ({...sh, stock: structuredClone(sh.stock)})),
        walk: null,
        pending: null,
        batch: null,
        barUntil: 0,
        theft: null,
        talk: null,
        menu: null,
        window: null,
        combat: null,
        combatStyle: 0,
        prayers: [],
        drain: 0,
        deaths: 0,
        stopped: null,
        outOfStock: false,
        respawnCoins: 0,
        log: [],
        logged: 0,
        heard: {from: 0, to: 0},
        reads: null,
        always: false,
        evals: [],
        click: null,
        warnings: [],
        run: null,
        runFor: null,
    };
}

/** mulberry32 over the sim's seed. */
function rand(s: Sim): number {
    let t = (s.seed = (s.seed + 0x6d2b79f5) | 0);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const randInt = (s: Sim, lo: number, hi: number) => lo + Math.floor(rand(s) * (hi - lo + 1));

function log(s: Sim, text: string, server: boolean) {
    s.log.push({tick: s.tick, n: s.logged++, text, server});
    if (s.log.length > 2000) s.log.splice(0, s.log.length - 2000);
}
/** A server message: the client shows it, and a script reads it. */
const message = (s: Sim, text: string) => log(s, text, true);
/** The lab's own note, which the bot does not see. */
const note = (s: Sim, text: string) => log(s, text, false);

const dist = (ax: number, ay: number, bx: number, by: number) => Math.max(Math.abs(ax - bx), Math.abs(ay - by));
const alive = (n: Npc) => n.hp > 0;
const tileAt = (s: Sim, x: number, y: number) => s.tiles[y * W + x];
const defOf = (sc: Scenery) => sceneryData(sc.kind);

/** The tiles a scenery stands on: its standing self's, depleted too. */
function covers(sc: Scenery, x: number, y: number): boolean {
    const d = sceneryData(sc.base);
    return x >= sc.x && x < sc.x + d.width && y >= sc.y && y < sc.y + d.height;
}

/** Something stands on the tile that nothing walks onto: water, or scenery that blocks. */
function fullyBlocked(s: Sim, x: number, y: number): boolean {
    if (x < 0 || y < 0 || x >= W || y >= H) return true;
    if (tileAt(s, x, y) === Tile.Water) return true;
    return s.scenery.some((r) => defOf(r).blocks && covers(r, x, y));
}

function solid(s: Sim, x: number, y: number): boolean {
    if (x < 0 || y < 0 || x >= W || y >= H) return true;
    if (tileAt(s, x, y) === Tile.Bridge && s.blocked) return true;
    return fullyBlocked(s, x, y) || s.npcs.some((n) => n.fixed && n.x === x && n.y === y);
}

/** A wall that stops a walk: one standing, a door shut. */
const walling = (w: Wall) => w.kind !== WALL_IDS.Doorframe;
const wallAt = (s: Sim, x: number, y: number, dir: 0 | 1) =>
    s.walls.some((w) => w.x === x && w.y === y && w.dir === dir && walling(w));

/** No wall stands between two tiles side by side, or on either way round a corner between two diagonal ones. */
function edgeFree(s: Sim, ax: number, ay: number, bx: number, by: number): boolean {
    const dx = bx - ax;
    const dy = by - ay;
    const straight = (x0: number, y0: number, x1: number, y1: number) => {
        if (x1 > x0) return !wallAt(s, x1, y1, 1);
        if (x1 < x0) return !wallAt(s, x0, y0, 1);
        if (y1 > y0) return !wallAt(s, x1, y1, 0);
        return !wallAt(s, x0, y0, 0);
    };
    if (!dx || !dy) return straight(ax, ay, bx, by);
    return straight(ax, ay, bx, ay) && straight(bx, ay, bx, by) && straight(ax, ay, ax, by) && straight(ax, by, bx, by);
}

/** The shortest 8-way walk from (x, y) to a tile `goal` accepts, without cutting corners; null when there is none. */
function findPath(
    s: Sim,
    x: number,
    y: number,
    goal: (x: number, y: number) => boolean,
): {x: number; y: number}[] | null {
    if (goal(x, y)) return [];
    const prev = new Int32Array(W * H).fill(-1);
    const start = y * W + x;
    prev[start] = start;
    const queue = [start];
    let found = -1;
    for (let qi = 0; qi < queue.length && found < 0; qi++) {
        const c = queue[qi];
        const cx = c % W;
        const cy = (c - cx) / W;
        for (let dy = -1; dy <= 1 && found < 0; dy++) {
            for (let dx = -1; dx <= 1; dx++) {
                if (!dx && !dy) continue;
                const nx = cx + dx;
                const ny = cy + dy;
                if (solid(s, nx, ny)) continue;
                if (dx && dy && (solid(s, cx + dx, cy) || solid(s, cx, cy + dy))) continue;
                if (!edgeFree(s, cx, cy, nx, ny)) continue;
                const n = ny * W + nx;
                if (prev[n] !== -1) continue;
                prev[n] = c;
                if (goal(nx, ny)) {
                    found = n;
                    break;
                }
                queue.push(n);
            }
        }
    }
    if (found < 0) return null;
    const path: {x: number; y: number}[] = [];
    for (let c = found; c !== start; c = prev[c] ?? start) path.push({x: c % W, y: Math.floor(c / W)});
    return path.reverse();
}

/** The tiles beside a thing, not across a wall from it: a scenery's every tile, or one tile. */
function nextTo(s: Sim, t: {x: number; y: number}, sc?: Scenery) {
    return (x: number, y: number) => {
        if (sc) {
            if (covers(sc, x, y)) return false;
            const d = sceneryData(sc.base);
            for (let tx = sc.x; tx < sc.x + d.width; tx++) {
                for (let ty = sc.y; ty < sc.y + d.height; ty++) {
                    if (dist(x, y, tx, ty) === 1 && edgeFree(s, x, y, tx, ty)) return true;
                }
            }
            return false;
        }
        return dist(x, y, t.x, t.y) === 1 && edgeFree(s, x, y, t.x, t.y);
    };
}
const onTile = (t: {x: number; y: number}) => (x: number, y: number) => x === t.x && y === t.y;
/** The two tiles a wall is on the edge of. */
const byWall = (w: Wall) => (x: number, y: number) =>
    (x === w.x && y === w.y) || (w.dir === 0 ? x === w.x && y === w.y - 1 : x === w.x - 1 && y === w.y);

/**
 * The game's sight from one tile to another, as a stall's owner and guards see a thief: a step at a time, y first,
 * stopped by a tile something blocks (its traversal mask's 64), never by a wall; and seen after 11 steps. A target
 * east of the watcher is reached; one west of it never quite is, so is seen after the 11 steps unless a blocked tile
 * comes first. Thieving.java:520-550, there `canBeSeen`.
 */
export function canBeSeen(s: Sim, fromX: number, fromY: number, toX: number, toY: number): boolean {
    let fx = fromX;
    let fy = fromY;
    for (let count = 0; count <= 10; count++) {
        if (fy < toY) fy++;
        if (fy > toY) fy--;
        if (fx >= toX) fx--;
        if (fx <= toX) fx++;
        if (fullyBlocked(s, fx, fy)) return false;
        if (fx === toX && fy === toY) return true;
    }
    return true;
}

// The inventory.

const used = (s: Sim) => s.me.inv.length;
const coins = (s: Sim) => s.me.inv.find((i) => i.item === "Coins")?.amount ?? 0;

/** Puts `n` of the item in the inventory, as far as it has room; how many went in. */
function give(s: Sim, item: string, n: number): number {
    const inv = s.me.inv;
    if (itemOf(item)?.stackable) {
        const slot = inv.find((i) => i.item === item);
        if (slot) slot.amount += n;
        else if (inv.length < INV_SIZE) inv.push({item, amount: n, worn: false});
        else return 0;
        return n;
    }
    const k = Math.min(n, INV_SIZE - inv.length);
    for (let i = 0; i < k; i++) inv.push({item, amount: 1, worn: false});
    return k;
}

/** Takes `n` of the item out of the inventory, not worn ones; how many came out. */
function takeOut(s: Sim, item: string, n: number): number {
    const inv = s.me.inv;
    let out = 0;
    for (let i = inv.length - 1; i >= 0 && out < n; i--) {
        const slot = inv[i];
        if (slot.item !== item || slot.worn) continue;
        const k = Math.min(slot.amount, n - out);
        slot.amount -= k;
        out += k;
        if (slot.amount === 0) inv.splice(i, 1);
    }
    return out;
}

const holds = (s: Sim, items: readonly string[]) => s.me.inv.some((i) => items.includes(i.item));
const held = (s: Sim, item: string) =>
    s.me.inv.filter((i) => i.item === item && !i.worn).reduce((n, i) => n + i.amount, 0);

// The packets, as the server handles them.

const ref = <K extends Ref["kind"]>(kind: K, id: number) => ({kind, id});

function clickAt(s: Sim, x: number, y: number, kind: "walk" | "act") {
    s.click = {x, y, kind, seq: (s.click?.seq ?? 0) + 1};
}

/**
 * Busy: a batch runs, a theft is under way, an NPC is talking, or its window is opening. The server drops a busy
 * player's commands.
 */
const busy = (s: Sim) =>
    s.batch != null || s.theft != null || s.talk != null || (s.window != null && s.window.at > s.tick);

/** Closes what a walk or a new click closes: the option menu and the bank or shop. */
function closeAll(s: Sim) {
    s.menu = null;
    s.window = null;
}

function walkTo(s: Sim, goal: (x: number, y: number) => boolean, x: number, y: number): boolean {
    const path = findPath(s, s.me.x, s.me.y, goal);
    if (!path) return false;
    s.walk = path.length ? {x, y, path} : null;
    return true;
}

/** Where something is, when it is there to be clicked. */
function locate(s: Sim, r: Ref): {x: number; y: number} | null {
    switch (r.kind) {
        case "scenery":
            return s.scenery[r.id] ?? null;
        case "wall":
            return s.walls[r.id] ?? null;
        case "npc": {
            const n = r.id >= 0 ? s.npcs.at(r.id) : undefined;
            return n !== undefined && alive(n) ? n : null;
        }
        case "player":
            return s.others[r.id] ?? null;
        case "ground":
            return s.ground.find((g) => g.id === r.id) ?? null;
        default:
            return null;
    }
}

/** The tiles a click on `r` is done from. */
function goalOf(s: Sim, r: Ref, at: {x: number; y: number}) {
    if (r.kind === "ground") return onTile(at);
    if (r.kind === "wall") return byWall(s.walls[r.id]);
    return nextTo(s, at, r.kind === "scenery" ? s.scenery[r.id] : undefined);
}

/** A packet arrives: the server handles it at once; what it starts goes on in the ticks after. */
export function receive(s: Sim, p: Packet) {
    const me = s.me;
    switch (p.k) {
        case "walk":
            clickAt(s, p.x, p.y, "walk");
            if (s.batch) {
                // A walk while busy ends the batch after its attempt, and is dropped.
                s.batch.stopping = true;
                return;
            }
            if (busy(s)) return;
            closeAll(s);
            s.pending = null;
            // A fight is left once the opponent has swung 3 times (WalkRequest.java:38, :87).
            if (s.combat && s.combat.rounds < 3) {
                message(s, "You can't retreat during the first 3 rounds of combat");
                return;
            }
            if (s.combat) {
                note(s, `Ran from ${s.combat.npc.name}`);
                s.combat = null;
            }
            if (!walkTo(s, onTile(p), p.x, p.y)) note(s, `No path to (${p.x}, ${p.y})`);
            return;
        case "interact":
        case "talkTo":
        case "attack":
        case "take":
        case "use": {
            const target = p.k === "use" ? p.on : p.ref;
            if (p.k === "use" && target.kind === "slot") {
                if (!busy(s)) applyToItem(s, p.slot, target.id);
                return;
            }
            const at = locate(s, target);
            if (!at) return;
            clickAt(s, at.x, at.y, "act");
            if (busy(s)) return;
            if (s.combat) {
                message(s, "You can't do that whilst you are fighting");
                return;
            }
            closeAll(s);
            if (!walkTo(s, goalOf(s, target, at), at.x, at.y)) {
                s.pending = null;
                message(s, "I can't reach that!");
                return;
            }
            s.pending = {
                k: p.k,
                ref: target,
                op: p.k === "interact" ? p.op : 1,
                slot: p.k === "use" ? p.slot : -1,
            };
            arrive(s);
            return;
        }
        case "itemCommand": {
            const slot = me.inv.at(p.slot);
            if (!slot || busy(s)) return;
            const def = itemOf(slot.item);
            if (def?.command === "Eat") {
                takeOut(s, slot.item, 1);
                me.hp = Math.min(me.maxHp, me.hp + def.heals);
                message(s, `You eat the ${slot.item}`);
            } else if (def?.command === "Bury") {
                takeOut(s, slot.item, 1);
                message(s, "You bury the bones");
            }
            return;
        }
        case "equip": {
            const slot = me.inv.at(p.slot);
            if (!slot || slot.worn || !itemOf(slot.item)?.wearable) return;
            for (const i of me.inv) if (AXES.includes(i.item)) i.worn = false;
            slot.worn = true;
            return;
        }
        case "unequip": {
            const slot = me.inv.at(p.slot);
            if (slot) slot.worn = false;
            return;
        }
        case "drop": {
            const slot = me.inv.at(p.slot);
            if (!slot || busy(s)) return;
            me.inv.splice(p.slot, 1);
            s.ground.push({id: s.nextPile++, x: me.x, y: me.y, item: slot.item, n: slot.amount, until: s.tick + 200});
            return;
        }
        case "answer": {
            const m = s.menu;
            if (!m) return;
            s.menu = null;
            const npc = s.npcs[m.npc];
            const said = m.options[p.option];
            if (!said) return;
            message(s, said);
            if (said === BANK_OPTION) {
                message(s, "Certainly, sir");
                s.window = {k: "bank", npc: npc.id, at: s.tick + 2};
            } else if (said.includes("sell")) {
                s.window = {k: "shop", npc: npc.id, at: s.tick + 1};
            }
            return;
        }
        case "withdraw": {
            if (s.window?.k !== "bank" || s.window.at > s.tick) return;
            const n = Math.min(p.amount, s.bank[p.item] ?? 0);
            const got = give(s, p.item, n);
            if (got < n) message(s, "You don't have room to hold everything!");
            const left = (s.bank[p.item] ?? 0) - got;
            s.bank = Object.fromEntries(Object.entries({...s.bank, [p.item]: left}).filter(([, n]) => n > 0));
            s.bankSeen = {...s.bank};
            return;
        }
        case "deposit": {
            if (s.window?.k !== "bank" || s.window.at > s.tick) return;
            const n = takeOut(s, p.item, p.amount);
            if (n > 0) s.bank[p.item] = (s.bank[p.item] ?? 0) + n;
            s.bankSeen = {...s.bank};
            return;
        }
        case "closeBank":
        case "closeShop":
            s.window = null;
            return;
        case "buy": {
            const sh = openShop(s);
            const offer = sh && get(sh.stock, p.item);
            if (!sh || !offer) return;
            if (offer.n <= 0 || s.outOfStock) {
                message(s, "The shop has run out of stock");
                return;
            }
            if (coins(s) < offer.price) {
                message(s, "You don't have enough coins");
                return;
            }
            if (used(s) >= INV_SIZE && !itemOf(p.item)?.stackable) {
                message(s, "You can't hold the objects you are trying to buy!");
                return;
            }
            takeOut(s, "Coins", offer.price);
            give(s, p.item, 1);
            offer.n--;
            return;
        }
        case "sell": {
            const sh = openShop(s);
            const offer = sh && get(sh.stock, p.item);
            if (!sh || !offer || takeOut(s, p.item, 1) === 0) return;
            give(s, "Coins", Math.floor(offer.price * 0.4));
            offer.n++;
            return;
        }
        case "cast":
            if (!busy(s)) cast(s, p.spell, p.on);
            return;
        case "prayer":
            pray(s, p.prayer, p.on);
            return;
        case "combatStyle":
            s.combatStyle = p.style;
            return;
        case "logout":
            s.stopped = "Logged out";
            note(s, "Logged out");
            return;
        case "idle":
            return;
        case "stop":
            s.stopped = p.why;
            note(s, `Stopped: ${p.why}`);
            return;
    }
}

const openShop = (s: Sim): Shop | null => {
    const w = s.window;
    if (w?.k !== "shop" || w.at > s.tick) return null;
    const owner = s.npcs[w.npc].name;
    return s.shops.find((sh) => sh.owner === owner) ?? null;
};

/** The bot has reached what it clicked: the command runs. */
function arrive(s: Sim) {
    const p = s.pending;
    if (!p || s.walk) return;
    const at = locate(s, p.ref);
    s.pending = null;
    if (!at) return;
    const me = s.me;
    if (!goalOf(s, p.ref, at)(me.x, me.y)) return;
    switch (p.k) {
        case "interact":
            if (p.ref.kind === "scenery") interactWith(s, s.scenery[p.ref.id], p.op);
            else if (p.ref.kind === "wall") wallCommand(s, s.walls[p.ref.id], p.op);
            else if (p.ref.kind === "npc") npcCommand(s, s.npcs[p.ref.id], p.op);
            return;
        case "use":
            applyTo(s, p.slot, p.ref);
            return;
        case "talkTo": {
            const n = s.npcs[p.ref.id];
            if (n.name === "Banker") message(s, "Good day, how may I help you?");
            else {
                const sh = s.shops.find((x) => x.owner === n.name);
                if (!sh) {
                    message(s, `The ${n.name.toLowerCase()} does not want to talk`);
                    return;
                }
                message(s, sh.greeting);
            }
            s.talk = {npc: n.id, menuAt: s.tick + 1};
            return;
        }
        case "attack": {
            const n = s.npcs[p.ref.id];
            if (n.fixed || !npcData(n.def).attackable) return;
            s.combat = {npc: n, rounds: 0, theirs: false};
            return;
        }
        case "take": {
            const pile = s.ground.find((g) => g.id === p.ref.id);
            if (!pile) return;
            if (give(s, pile.item, pile.n) === 0) return;
            s.ground = s.ground.filter((g) => g !== pile);
        }
    }
}

function startBatch(s: Sim, k: BatchKind, on: number, op: 1 | 2, item: string, every: number, total: number) {
    s.batch = {k, on, op, item, nextAt: s.tick + every, done: 0, total, stopping: false};
}

/** Ticks between a batch's attempts. */
const EVERY: Record<BatchKind, number> = {chop: 4, mine: 3, fish: 5, pick: 2, cook: 3, spin: 2, shear: 3, cut: 2};

function interactWith(s: Sim, sc: Scenery, op: 1 | 2) {
    const def = defOf(sc);
    const command = (op === 1 ? def.command1 : def.command2).toLowerCase();
    const gathered = def.gathers[op - 1];
    if (command === "examine") {
        message(s, def.description);
        return;
    }
    if (command === "prospect") {
        const ore = def.gathers[0]?.gives[0];
        message(s, ore ? `This rock contains ${ore}` : "There is currently no ore available in this rock");
        return;
    }
    if (command === "chop" || command === "mine") {
        const chop = command === "chop";
        if (!gathered) {
            if (!chop) message(s, "There is currently no ore available in this rock");
            return;
        }
        if (chop && s.levels.Woodcut < gathered.level) {
            message(s, `You need a woodcutting level of ${gathered.level} to axe this tree`);
            return;
        }
        if (!holds(s, chop ? AXES : PICKAXES)) {
            message(s, chop ? "You need an axe to chop this tree down" : "You need a pickaxe to mine this rock");
            return;
        }
        if (used(s) >= INV_SIZE) {
            message(s, `Your inventory is too full to hold any more ${chop ? "wood" : "ore"}`);
            return;
        }
        message(s, chop ? "You swing your axe at the tree..." : "You swing your pick at the rock...");
        startBatch(s, chop ? "chop" : "mine", sc.id, 1, "", EVERY[command], INV_SIZE - used(s));
        return;
    }
    const tackle = get(TACKLE, String(sc.kind));
    if (tackle && gathered) {
        const t = tackle[op - 1];
        const fish = (what: string) => (t.verb === "catch" ? "lobsters" : what);
        if (s.levels.Fishing < gathered.level) {
            message(s, `You need at least level ${gathered.level} fishing to ${t.verb} ${fish("these fish")}`);
            return;
        }
        if (held(s, t.tool) === 0) {
            const verb = t.bait ? "bait" : "catch";
            message(s, `You need a ${t.tool.toLowerCase()} to ${verb} ${fish("these fish")}`);
            return;
        }
        if (t.bait && held(s, t.bait) === 0) {
            message(s, "You don't have any fishing bait left");
            return;
        }
        const what = t.tool === "Net" ? "some fish" : t.tool === "Lobster Pot" ? "a lobster" : "a fish";
        message(s, `You attempt to catch ${what}`);
        startBatch(s, "fish", sc.id, op, "", EVERY.fish, INV_SIZE - used(s));
        return;
    }
    if (sc.base === ID.Flax && gathered) {
        startBatch(s, "pick", sc.id, op, "", 1, INV_SIZE - used(s));
        return;
    }
    if (command === "steal from" && gathered) {
        const name = def.name.toLowerCase();
        message(s, `You attempt to steal some cake from the ${name}`);
        s.theft = {stall: sc.id, npc: -1, at: s.tick + 3};
        return;
    }
    if (command !== "walkto") message(s, "Nothing interesting happens");
}

/** A door opens, a doorframe's door shuts (DoorAction.java:264-268, :1476-1478). */
function wallCommand(s: Sim, w: Wall, op: 1 | 2) {
    const d = wallData(w.kind);
    const command = (op === 1 ? d.command1 : d.command2).toLowerCase();
    if (command === "open" && w.kind === WALL_IDS.Door) {
        w.kind = WALL_IDS.Doorframe;
        message(s, "The door swings open");
    } else if (command === "close" && w.kind === WALL_IDS.Doorframe) {
        w.kind = WALL_IDS.Door;
        message(s, "The door creaks shut");
    } else if (command === "examine") {
        message(s, d.description);
    }
}

/** An NPC's own command: a man's pocket picked. Others' the server leaves alone, as it does a banker's "Bank". */
function npcCommand(s: Sim, n: Npc, op: 1 | 2) {
    const d = npcData(n.def);
    const command = (op === 1 ? d.command1 : d.command2).toLowerCase();
    if (command !== "pickpocket" || n.name !== "Man") return;
    message(s, "You attempt to pick the man's pocket");
    s.theft = {stall: -1, npc: n.id, at: s.tick + 1};
}

/** A theft settles: the stall's watchers catch a thief they see; a pocket is picked or not. */
function settleTheft(s: Sim) {
    const t = s.theft;
    if (!t || s.tick < t.at) return;
    s.theft = null;
    if (t.npc >= 0) {
        const n = s.npcs[t.npc];
        // The game's legacy gathering roll at level 1, approximated.
        if (rand(s) < Math.min(0.9, 0.5 + s.levels.Thieving / 100)) {
            message(s, "You pick the man's pocket");
            give(s, "Coins", 3);
        } else {
            message(s, "You fail to pick the man's pocket");
            message(s, "Oi what do you think you're doing");
            if (alive(n) && !s.combat) s.combat = {npc: n, rounds: 0, theirs: true};
        }
        return;
    }
    const stall = s.scenery[t.stall];
    const loot = defOf(stall).gathers[1];
    if (!loot) return;
    if (s.levels.Thieving < loot.level) {
        message(s, "You are not a high enough level to steal the cakes");
        return;
    }
    // The owner within 7, a guard within 4, each not busy, the last of them found; seen, the theft fails
    // (Thieving.java:75-102, Functions.java:609-649).
    const watcher = (id: number, radius: number) =>
        s.npcs
            .filter((n) => n.def === id && alive(n) && dist(n.x, n.y, s.me.x, s.me.y) < radius && s.combat?.npc !== n)
            .at(-1);
    const owner = watcher(NPC_IDS.Baker, 8);
    if (owner && canBeSeen(s, owner.x, owner.y, s.me.x, s.me.y)) {
        message(s, "Hey thats mine");
        return;
    }
    const guard = watcher(NPC_IDS.Guard, 5);
    if (guard && canBeSeen(s, guard.x, guard.y, s.me.x, s.me.y)) {
        message(s, "Hey! Get your hands off there!");
        s.combat ??= {npc: guard, rounds: 0, theirs: true};
        return;
    }
    if (give(s, loot.gives[0], 1) === 0) return;
    message(s, `You steal a ${loot.gives[0].toLowerCase()}`);
    // The stall is empty for its 5 seconds.
    stall.kind = ID["Empty stall"];
    stall.respawnAt = s.tick + 8;
}

/** An item used on an item held: a chisel cuts a gem. */
function applyToItem(s: Sim, a: number, b: number) {
    const x = s.me.inv.at(a);
    const y = s.me.inv.at(b);
    if (!x || !y || a === b) return;
    const gem = x.item === "chisel" ? y.item : y.item === "chisel" ? x.item : "";
    const cut = get(GEMS, gem);
    if (!cut) {
        message(s, "Nothing interesting happens");
        return;
    }
    if (s.levels.Crafting < cut[1]) {
        const what = gem.includes("ruby") ? "rubies" : `${gem.replace("uncut ", "")}s`;
        message(s, `you need a crafting level of ${cut[1]} to cut ${what}`);
        return;
    }
    startBatch(s, "cut", -1, 1, gem, 1, held(s, gem));
}

/** An item used on what the bot walked to: raw food on a range, wool or flax on a wheel, shears on a sheep. */
function applyTo(s: Sim, slot: number, r: Ref) {
    const it = s.me.inv.at(slot);
    if (!it) return;
    if (r.kind === "scenery") {
        const sc = s.scenery[r.id];
        if (sc.kind === ID.Range) {
            const c = cooking(it.item);
            if (!c) {
                message(s, "Nothing interesting happens");
                return;
            }
            if (s.levels.Cooking < c.level) {
                message(s, `You need a cooking level of ${c.level} to cook ${it.item.toLowerCase()}`);
                return;
            }
            message(s, `You cook the ${it.item.toLowerCase().replace(/^raw /, "")} on the stove`);
            startBatch(s, "cook", sc.id, 1, it.item, EVERY.cook, held(s, it.item));
            return;
        }
        if (sc.kind === ID["Spinning wheel"] && (it.item === "wool" || it.item === "flax")) {
            if (it.item === "flax" && s.levels.Crafting < 10) {
                message(s, "You need to have a crafting of level 10 or higher to make a bow string");
                return;
            }
            startBatch(s, "spin", sc.id, 1, it.item, 1, held(s, it.item));
            return;
        }
    }
    if (r.kind === "npc" && s.npcs[r.id].name === "Sheep" && it.item === "shears") {
        startBatch(s, "shear", r.id, 1, it.item, 1, INV_SIZE - used(s));
        return;
    }
    message(s, "Nothing interesting happens");
}

/** A spell cast: the level and the runes it needs, then what it does. */
function cast(s: Sim, name: string, on: Ref | null) {
    const sp = spellNamed(name);
    if (!sp) return;
    if (s.levels.Magic < sp.level) {
        message(s, "Your magic ability is not high enough for this spell.");
        return;
    }
    if (sp.runes.some((r) => held(s, r.item) < r.n)) {
        message(s, "You don't have all the reagents you need for this spell");
        return;
    }
    const spend = () => {
        for (const r of sp.runes) takeOut(s, r.item, r.n);
    };
    const target = on ? locate(s, on) : null;
    if (on?.kind === "npc" && sp.type === 2 && target) {
        const n = s.npcs[on.id];
        if (!npcData(n.def).attackable || dist(n.x, n.y, s.me.x, s.me.y) > 5) {
            message(s, "I can't attack that");
            return;
        }
        spend();
        const power = Number(/strength (\d+)/.exec(sp.name === "" ? "" : spellDescription(sp.name))?.[1] ?? 1);
        n.hp -= randInt(s, 0, power);
        if (n.hp <= 0) defeated(s, n);
        else s.combat ??= {npc: n, rounds: 0, theirs: true};
        return;
    }
    if (on?.kind === "slot" && sp.type === 3) {
        const it = s.me.inv.at(on.id);
        const alchemy = name === "Low level alchemy" ? 0.4 : name === "High level alchemy" ? 0.6 : 0;
        if (!it || !alchemy || it.item === "Coins") {
            message(s, "Nothing interesting happens");
            return;
        }
        spend();
        const value = Math.floor((itemOf(it.item)?.value ?? 0) * alchemy);
        takeOut(s, it.item, 1);
        give(s, "Coins", value);
        message(s, "Alchemy spell successful");
        return;
    }
    if (on?.kind === "ground" && name === "Telekinetic grab" && target) {
        const pile = s.ground.find((g) => g.id === on.id);
        if (!pile || give(s, pile.item, pile.n) === 0) return;
        spend();
        s.ground = s.ground.filter((g) => g !== pile);
        return;
    }
    if (on == null && name === "Bones to bananas") {
        const n = held(s, "Bones");
        spend();
        takeOut(s, "Bones", n);
        give(s, "banana", n);
        return;
    }
    if (on == null && name === "Lumbridge teleport") {
        spend();
        s.me.x = LUMBRIDGE.x;
        s.me.y = LUMBRIDGE.y;
        s.walk = null;
        closeAll(s);
        return;
    }
    message(s, "Nothing interesting happens");
}

/** The power of a strike or bolt, as its description has it: "A strength 1 missile attack". */
const SPELL_POWER: Record<string, string> = {
    "Wind strike": "A strength 1 missile attack",
    "Water strike": "A strength 2 missile attack",
    "Earth strike": "A strength 3 missile attack",
    "Fire strike": "A strength 4 missile attack",
};
const spellDescription = (name: string) => get(SPELL_POWER, name) ?? "";

/** A prayer on or off: the level it needs, and points to spend (PrayerHandler.java:103-111). */
function pray(s: Sim, name: string, on: boolean) {
    const p = prayerNamed(name);
    if (!p) return;
    if (!on) {
        s.prayers = s.prayers.filter((x) => x !== name);
        return;
    }
    if (s.levels.Prayer < p.level) {
        message(s, "Your prayer ability is not high enough to use this prayer");
        return;
    }
    if (s.levels.Prayer <= 0) {
        message(s, "You have run out of prayer points. Return to a church to recharge");
        return;
    }
    if (!s.prayers.includes(name)) s.prayers = [...s.prayers, name];
}

/** A batch's attempt, when it is due. */
function attempt(s: Sim) {
    const b = s.batch;
    if (!b || s.tick < b.nextAt) return;
    const end = () => {
        s.batch = null;
        s.barUntil = s.tick + BAR_TAIL;
    };
    const sc = b.on >= 0 && b.k !== "shear" ? s.scenery[b.on] : null;
    const npc = b.k === "shear" ? s.npcs[b.on] : null;
    const me = s.me;
    const beside = sc ? nextTo(s, sc, sc)(me.x, me.y) : npc ? dist(npc.x, npc.y, me.x, me.y) <= 1 : true;
    if (!beside) {
        end();
        return;
    }
    b.done++;
    let more = true;
    switch (b.k) {
        case "chop":
        case "mine": {
            if (!sc) break;
            const def = defOf(sc);
            const gathered = def.gathers[0];
            const g = get(GROWTH, String(sc.kind));
            if (!gathered || !g) {
                more = false;
                break;
            }
            const chop = b.k === "chop";
            const tools = chop ? AXES : PICKAXES;
            const tier = Math.max(0, ...me.inv.map((i) => tools.indexOf(i.item)));
            const level = chop ? s.levels.Woodcut : s.levels.Mining;
            if (level >= gathered.level && rand(s) < g.chance * (1 + 0.25 * tier)) {
                // A gem instead of ore, 1 in 200 (Mining.java:240-244).
                if (!chop && rand(s) < 1 / 200) {
                    const gem = ["uncut sapphire", "uncut emerald", "uncut ruby", "uncut diamond"][randInt(s, 0, 3)];
                    give(s, gem, 1);
                    message(s, `You just found a${gem.replace("uncut", "")}!`);
                    break;
                }
                give(s, gathered.gives[0], 1);
                message(s, chop ? "You get some wood" : `You manage to obtain some ${gathered.gives[0]}`);
                s.fatigue = Math.min(100, s.fatigue + 0.25);
                if (rand(s) < g.depletes) deplete(s, sc);
            } else {
                message(s, chop ? "You slip and fail to hit the tree" : "You only succeed in scratching the rock");
            }
            more = defOf(sc).gathers[0] != null;
            break;
        }
        case "fish": {
            if (!sc) break;
            const t = get(TACKLE, String(sc.kind))?.[b.op - 1];
            const gathered = defOf(sc).gathers[b.op - 1];
            if (!t || !gathered) break;
            if (t.bait && held(s, t.bait) === 0) {
                message(s, "You don't have any fishing bait left");
                more = false;
                break;
            }
            const can = gathered.gives.filter((f) => (get(FISH_LEVELS, f) ?? 99) <= s.levels.Fishing);
            if (can.length && rand(s) < 0.4) {
                const fish = can[randInt(s, 0, can.length - 1)];
                if (t.bait) takeOut(s, t.bait, 1);
                give(s, fish, 1);
                const said: Record<string, string> = {
                    "Raw Shrimp": "You catch some shrimps",
                    "Raw Anchovies": "You catch some anchovies",
                };
                message(s, get(said, fish) ?? `You catch a ${fish.toLowerCase().replace("raw ", "")}`);
                s.fatigue = Math.min(100, s.fatigue + 0.25);
            } else {
                message(s, "You fail to catch anything");
            }
            break;
        }
        case "pick":
            give(s, "flax", 1);
            message(s, "You uproot a flax plant");
            break;
        case "cook": {
            const c = cooking(b.item);
            if (!c || takeOut(s, b.item, 1) === 0) {
                more = false;
                break;
            }
            const burn = Math.max(0, 0.5 - (s.levels.Cooking - c.level) * 0.03);
            const food = c.cooked.toLowerCase();
            if (rand(s) < burn) {
                give(s, c.burnt, 1);
                message(s, `You accidentally burn the ${food}`);
            } else {
                give(s, c.cooked, 1);
                message(s, `The ${food} is now nicely cooked`);
            }
            more = held(s, b.item) > 0;
            break;
        }
        case "spin": {
            if (takeOut(s, b.item, 1) === 0) {
                more = false;
                break;
            }
            const wool = b.item === "wool";
            give(s, wool ? "Ball of wool" : "bow string", 1);
            message(
                s,
                wool ? "You spin the sheeps wool into a nice ball of wool" : "You make the flax into a bow string",
            );
            more = held(s, b.item) > 0;
            break;
        }
        case "shear":
            message(s, "You attempt to shear the sheep");
            if (randInt(s, 0, 4) !== 0) {
                give(s, "wool", 1);
                message(s, "You get some wool");
            } else {
                message(s, "The sheep manages to get away from you!");
                more = false;
            }
            break;
        case "cut": {
            const cut = get(GEMS, b.item);
            if (!cut || takeOut(s, b.item, 1) === 0) {
                more = false;
                break;
            }
            give(s, cut[0], 1);
            message(s, `You cut the ${cut[0].charAt(0).toUpperCase()}${cut[0].slice(1)}`);
            more = held(s, b.item) > 0;
            break;
        }
    }
    if (!more || b.stopping || b.done >= b.total || used(s) >= INV_SIZE) end();
    else b.nextAt = s.tick + EVERY[b.k];
}

function deplete(s: Sim, sc: Scenery) {
    const g = get(GROWTH, String(sc.kind));
    if (!g) return;
    const mine = defOf(sc).command1 === "Mine";
    sc.kind = g.depleted;
    sc.respawnAt = s.tick + (mine ? randInt(s, 15, 30) : randInt(s, 30, 60));
}

// The world's own part of a tick.

const chopping = (sc: Scenery) => defOf(sc).command1 === "Chop" && defOf(sc).gathers[0] != null;

function others(s: Sim) {
    for (const o of s.others) {
        const t = o.chopping == null ? null : s.scenery[o.chopping];
        if (t && (!chopping(t) || s.tick >= o.leaveAt)) o.chopping = null;
        if (o.chopping == null) {
            if (rand(s) < 0.04) {
                const trees = s.scenery.filter(chopping);
                const pick = trees.at(randInt(s, 0, trees.length - 1));
                if (pick) {
                    o.chopping = pick.id;
                    o.leaveAt = s.tick + randInt(s, 20, 50);
                }
            } else if (rand(s) < 0.2) {
                const nx = o.x + randInt(s, -1, 1);
                const ny = o.y + randInt(s, -1, 1);
                if (!solid(s, nx, ny) && nx > 11 && ny >= WILD_ROWS && edgeFree(s, o.x, o.y, nx, ny)) {
                    o.x = nx;
                    o.y = ny;
                }
            }
            continue;
        }
        const r = s.scenery[o.chopping];
        if (!nextTo(s, r, r)(o.x, o.y)) {
            const next = findPathFrom(s, o, nextTo(s, r, r))?.[0];
            if (next) {
                o.x = next.x;
                o.y = next.y;
            }
        } else if (s.tick % 4 === 0 && rand(s) < 0.15 * (get(GROWTH, String(r.kind))?.depletes ?? 0)) {
            deplete(s, r);
        }
    }
}

const findPathFrom = (s: Sim, o: {x: number; y: number}, goal: (x: number, y: number) => boolean) =>
    findPath(s, o.x, o.y, goal);

/** The NPC is killed: it drops what it drops, and comes back later. */
function defeated(s: Sim, n: Npc) {
    message(s, `You have defeated the ${n.name.toLowerCase()}!`);
    if (s.combat?.npc === n) s.combat = null;
    const goblin = n.name === "Goblin";
    n.respawnAt = s.tick + (goblin ? 25 : 40);
    if (goblin) {
        s.ground.push({id: s.nextPile++, x: n.x, y: n.y, item: "Bones", n: 1, until: s.tick + 200});
        s.ground.push({id: s.nextPile++, x: n.x, y: n.y, item: "Coins", n: randInt(s, 4, 12), until: s.tick + 200});
    }
}

function fight(s: Sim) {
    const c = s.combat;
    if (!c) return;
    const me = s.me;
    const n = c.npc;
    c.rounds++;
    const max = Math.max(1, npcData(n.def).maxHit);
    if (rand(s) < (max <= 1 ? 0.25 : 0.5)) me.hp = Math.max(0, me.hp - randInt(s, 1, max));
    if (rand(s) < 0.6) n.hp -= randInt(s, 1, 3);
    if (n.hp <= 0) defeated(s, n);
    else if (me.hp <= 0) die(s);
}

/** Can a walker step from where it stands to (nx, ny), staying within `roam` of home. */
function wanders(s: Sim, n: Npc, nx: number, ny: number) {
    const me = s.me;
    return (
        !solid(s, nx, ny) &&
        edgeFree(s, n.x, n.y, nx, ny) &&
        dist(nx, ny, n.homeX, n.homeY) <= n.roam &&
        (nx !== me.x || ny !== me.y)
    );
}

function npcs(s: Sim) {
    const me = s.me;
    fight(s);
    for (const n of s.npcs) {
        if (n.fixed) continue;
        if (!alive(n)) {
            if (s.tick >= n.respawnAt) {
                n.hp = n.maxHp;
                n.x = n.homeX;
                n.y = n.homeY;
            }
            continue;
        }
        if (s.combat?.npc === n) continue;
        if (n.name === "mugger" && !s.combat && dist(n.x, n.y, me.x, me.y) <= 5 && rand(s) < 0.004) {
            attack(s);
            continue;
        }
        if (rand(s) < 0.3) {
            const nx = n.x + randInt(s, -1, 1);
            const ny = n.y + randInt(s, -1, 1);
            if (wanders(s, n, nx, ny)) {
                n.x = nx;
                n.y = ny;
            }
        }
    }
    s.ground = s.ground.filter((g) => g.until > s.tick);
}

function respawn(s: Sim) {
    for (const sc of s.scenery) {
        if (sc.kind !== sc.base && s.tick >= sc.respawnAt) sc.kind = sc.base;
    }
}

/** Prayers drain a point at a time, each by its rate; out of points, they all go off. */
function drainPrayer(s: Sim) {
    if (!s.prayers.length) return;
    s.drain += s.prayers.length;
    if (s.drain < 20) return;
    s.drain = 0;
    s.levels.Prayer = Math.max(0, s.levels.Prayer - 1);
    if (s.levels.Prayer === 0) {
        s.prayers = [];
        message(s, "You have run out of prayer points. Return to a church to recharge");
    }
}

/** The bot's own part: a step of its walk, what it reaches, its batch, its theft, the NPC's talk. */
function own(s: Sim) {
    const w = s.walk;
    if (w && !s.combat) {
        const next = w.path.at(0);
        if (next && !solid(s, next.x, next.y) && edgeFree(s, s.me.x, s.me.y, next.x, next.y)) {
            s.me.x = next.x;
            s.me.y = next.y;
            w.path = w.path.slice(1);
        } else {
            // The way is shut: walk again from here.
            s.walk = walkTo(s, onTile(w), w.x, w.y) ? s.walk : null;
        }
        if (s.walk?.path.length === 0) s.walk = null;
    }
    if (!s.walk) arrive(s);
    attempt(s);
    settleTheft(s);
    if (s.talk && s.tick >= s.talk.menuAt) {
        const n = s.npcs[s.talk.npc];
        const sh = s.shops.find((x) => x.owner === n.name);
        s.menu = {npc: n.id, options: n.name === "Banker" ? [BANK_OPTION, "What is this place?"] : (sh?.options ?? [])};
        s.talk = null;
    }
}

/** The mugger steps next to the bot and attacks it. */
export function attack(s: Sim) {
    const n = s.npcs.find((x) => x.name === "mugger");
    if (s.combat || !n) return;
    if (n.hp <= 0) n.hp = n.maxHp;
    for (const [dx, dy] of [
        [1, 0],
        [-1, 0],
        [0, 1],
        [0, -1],
    ] as const) {
        if (!solid(s, s.me.x + dx, s.me.y + dy)) {
            n.x = s.me.x + dx;
            n.y = s.me.y + dy;
            break;
        }
    }
    s.combat = {npc: n, rounds: 0, theirs: true};
    s.batch = null;
    s.theft = null;
    s.walk = null;
    note(s, `${n.name} attacks`);
}

/** The bot dies: inventory lost, the bank kept, back at Lumbridge with the configured coins. */
export function die(s: Sim) {
    const me = s.me;
    me.inv = [];
    if (s.respawnCoins > 0) give(s, "Coins", s.respawnCoins);
    me.hp = me.maxHp;
    me.x = LUMBRIDGE.x;
    me.y = LUMBRIDGE.y;
    s.combat = null;
    s.walk = null;
    s.pending = null;
    s.batch = null;
    s.theft = null;
    s.talk = null;
    s.prayers = [];
    closeAll(s);
    s.deaths++;
    message(s, "Oh dear you are dead...");
}

/** The bot is moved to a random open tile away from where it is. */
export function teleport(s: Sim) {
    const me = s.me;
    for (let i = 0; i < 200; i++) {
        const x = randInt(s, 0, W - 1);
        const y = randInt(s, WILD_ROWS, H - 1);
        if (solid(s, x, y) || dist(x, y, me.x, me.y) < 8) continue;
        me.x = x;
        me.y = y;
        s.combat = null;
        s.walk = null;
        s.batch = null;
        s.theft = null;
        closeAll(s);
        note(s, `Teleported to (${x}, ${y})`);
        return;
    }
}

/** Another player fells the tree the bot chops, or the nearest standing one. */
export function fell(s: Sim) {
    const me = s.me;
    const busyOn = s.batch?.k === "chop" ? s.scenery[s.batch.on] : null;
    const t =
        busyOn ??
        s.scenery
            .filter(chopping)
            .sort((a, b) => dist(a.x, a.y, me.x, me.y) - dist(b.x, b.y, me.x, me.y))
            .at(0);
    if (!t) return;
    deplete(s, t);
    note(s, `${s.others[0].name} felled a ${defOf(t).name.toLowerCase()}`);
}

/** Another player shuts every open door. */
export function shutDoors(s: Sim) {
    for (const w of s.walls) if (w.kind === WALL_IDS.Doorframe && w.id >= 0 && isKitchenDoor(w)) w.kind = WALL_IDS.Door;
    note(s, "The kitchen door is shut");
}
const isKitchenDoor = (w: Wall) => w.x === 15 && w.y === 19 && w.dir === 0;

/** Lets a stopped bot go on. */
export function resume(s: Sim) {
    s.stopped = null;
}

export function setBlocked(s: Sim, blocked: boolean) {
    s.blocked = blocked;
    note(s, blocked ? "The bridge is blocked" : "The bridge is clear");
}

export function setOutOfStock(s: Sim, out: boolean) {
    s.outOfStock = out;
    note(s, out ? "The shops are out of stock" : "The shops are restocked");
}

/** The world's part of a tick: the tick counts, everyone moves, things respawn, HP regenerates. */
function advance(s: Sim) {
    s.tick++;
    others(s);
    npcs(s);
    respawn(s);
    own(s);
    drainPrayer(s);
    if (s.window && s.window.at <= s.tick && s.window.k === "bank") s.bankSeen = {...s.bank};
    if (s.tick % 94 === 0 && s.me.hp < s.me.maxHp) s.me.hp++;
}

// What the client sees.

function lastMessage(s: Sim): LogLine | null {
    for (let i = s.log.length - 1; i >= 0; i--) if (s.log[i].server) return s.log[i];
    return null;
}

const SLOT_NONE: Ref = {kind: "slot", id: -1};

/** An item's facts, as the game's data has them; NaN, "" and false for no item. */
function itemFact(name: string, fact: string): Fact | undefined {
    const d = itemOf(name);
    switch (fact) {
        case "name":
            return d ? name : "";
        case "command":
            return d?.command ?? "";
        case "stackable":
        case "members":
        case "wearable":
            return d?.[fact] ?? false;
        case "value":
        case "heals":
        case "wieldLevel":
            return d?.[fact] ?? NaN;
        case "wieldSkill":
            return d?.wieldSkill ?? "";
        default:
            return undefined;
    }
}

/** The client's view of the sim: only what is in view, and the bank as it last saw it. */
export function view(s: Sim): ClientView {
    const me = s.me;
    const seen = (x: number, y: number) => dist(x, y, me.x, me.y) <= VIEW;
    const byDistance = <T extends {x: number; y: number}>(xs: T[]) =>
        xs.filter((x) => seen(x.x, x.y)).sort((a, b) => dist(a.x, a.y, me.x, me.y) - dist(b.x, b.y, me.x, me.y));
    const names = (a: unknown): string[] => (Array.isArray(a) ? a.map(String) : [String(a)]);
    const npcsSeen = () => byDistance(s.npcs.filter(alive));
    const nearest = (kind: Ref["kind"], xs: {id: number; x: number; y: number}[]): Ref =>
        ref(kind, byDistance(xs).at(0)?.id ?? -1);
    const count = (items: string[]) => me.inv.filter((i) => items.includes(i.item)).reduce((n, i) => n + i.amount, 0);
    const shopOffer = (item: string) => {
        const sh = openShop(s);
        return sh ? get(sh.stock, item) : undefined;
    };

    const mine = (name: string, args: unknown[] | null): Fact => {
        const a = args ?? [];
        switch (name) {
            case "now":
                return s.tick;
            case "x":
                return me.x;
            case "y":
                return me.y;
            case "level":
                return a[0] === "Hits" ? me.hp : (s.levels[String(a[0])] ?? NaN);
            case "maxLevel":
                return a[0] === "Hits" ? me.maxHp : a[0] === "Prayer" ? 20 : (s.levels[String(a[0])] ?? NaN);
            case "combatLevel":
                return 32;
            case "fatigue":
                return Math.floor(s.fatigue);
            case "inCombat":
                return s.combat != null;
            case "opponent":
                return ref("npc", s.combat ? s.combat.npc.id : -1);
            case "playerOpponent":
                return ref("player", -1);
            case "combatRounds":
                return s.combat?.rounds ?? 0;
            case "combatStyle":
                return COMBAT_STYLES[s.combatStyle];
            case "prayer":
                return s.prayers.includes(String(a[0]));
            case "walking":
                return s.walk != null;
            case "batching":
                return s.batch != null || s.tick < s.barUntil;
            case "deaths":
                return s.deaths;
            case "lastMessage":
                return lastMessage(s)?.text ?? "";
            case "lastMessageAt":
                return lastMessage(s)?.tick ?? NaN;
            case "messages":
                return s.log.filter((l) => l.server && l.n >= s.heard.from && l.n < s.heard.to).map((l) => l.text);
            case "inventory":
                return me.inv.map((_, i) => ref("slot", i));
            case "freeSlots":
                return INV_SIZE - used(s);
            case "item": {
                const want = names(a[0]);
                for (const w of want) {
                    const i = me.inv.findIndex((x) => x.item === w);
                    if (i >= 0) return ref("slot", i);
                }
                return SLOT_NONE;
            }
            case "itemInfo":
                return ref("item", itemOf(String(a[0]))?.id ?? -1);
            case "count":
                return count(names(a[0]));
            case "reachable": {
                const at = {x: Number(a[0]), y: Number(a[1])};
                return findPath(s, me.x, me.y, solid(s, at.x, at.y) ? nextTo(s, at) : onTile(at)) != null;
            }
            case "blocked":
                return fullyBlocked(s, Number(a[0]), Number(a[1]));
            case "wearing":
                return me.inv.some((i) => i.worn && names(a[0]).includes(i.item));
            case "scenery":
                return byDistance(s.scenery).map((x) => ref("scenery", x.id));
            case "walls":
                return byDistance(s.walls).map((x) => ref("wall", x.id));
            case "npcs":
                return npcsSeen().map((x) => ref("npc", x.id));
            case "players":
                return byDistance(s.others).map((x) => ref("player", x.id));
            case "groundItems":
                return byDistance(s.ground).map((x) => ref("ground", x.id));
            case "nearestScenery":
                return nearest(
                    "scenery",
                    s.scenery.filter((x) => names(a[0]).includes(defOf(x).name)),
                );
            case "nearestWall":
                return nearest(
                    "wall",
                    s.walls.filter((x) => names(a[0]).includes(wallData(x.kind).name)),
                );
            case "nearestNpc":
                return nearest(
                    "npc",
                    s.npcs.filter((x) => alive(x) && names(a[0]).includes(x.name)),
                );
            case "nearestGroundItem":
                return nearest(
                    "ground",
                    s.ground.filter((x) => names(a[0]).includes(x.item)),
                );
            case "nearestPlayer":
                return nearest("player", s.others);
            case "menu":
                return s.menu?.options ?? [];
            case "bankOpen":
                return s.window?.k === "bank" && s.window.at <= s.tick;
            case "banked":
                return s.bankSeen ? names(a[0]).reduce((n, i) => n + (s.bankSeen?.[i] ?? 0), 0) : NaN;
            case "shopOpen":
                return openShop(s) != null;
            case "shopStock":
                return s.outOfStock ? 0 : (shopOffer(String(a[0]))?.n ?? 0);
            case "shopPrice":
                return shopOffer(String(a[0]))?.price ?? NaN;
            default:
                throw new Error(`bot.${name}`);
        }
    };

    const of = (r: Ref, name: string, args: unknown[] | null): Fact => {
        if (r.kind === "item") {
            const f = r.id >= 0 ? itemFact(itemData(r.id).name, name) : itemFact("", name);
            if (f === undefined) throw new Error(`an item's ${name}`);
            return f;
        }
        if (r.kind === "slot") {
            const slot = r.id >= 0 ? me.inv.at(r.id) : undefined;
            switch (name) {
                case "exists":
                    return slot != null;
                case "amount":
                    return slot?.amount ?? 0;
                case "worn":
                    return slot?.worn ?? false;
            }
            const f = itemFact(slot?.item ?? "", name);
            if (f === undefined) throw new Error(`an item's ${name}`);
            return f;
        }
        const at = r.id >= 0 ? locate(s, r) : null;
        const there = at != null && seen(at.x, at.y);
        switch (name) {
            case "exists":
                return there;
            case "x":
                return there ? at.x : NaN;
            case "y":
                return there ? at.y : NaN;
            case "distance":
                return there ? dist(at.x, at.y, me.x, me.y) : Infinity;
        }
        if (!there) {
            if (name === "gives" || name === "gives2") return [];
            if (["name", "command1", "command2", "command", "wieldSkill"].includes(name)) return "";
            if (["inCombat", "stackable", "members", "wearable", "sees"].includes(name)) return false;
            return NaN;
        }
        switch (r.kind) {
            case "scenery": {
                const d = defOf(s.scenery[r.id]);
                if (name === "name") return d.name;
                if (name === "command1") return d.command1;
                if (name === "command2") return d.command2;
                if (name === "width") return sceneryData(s.scenery[r.id].base).width;
                if (name === "height") return sceneryData(s.scenery[r.id].base).height;
                if (name === "level") return d.gathers[0]?.level ?? NaN;
                if (name === "gives") return d.gathers[0]?.gives ?? [];
                if (name === "level2") return d.gathers[1]?.level ?? NaN;
                if (name === "gives2") return d.gathers[1]?.gives ?? [];
                break;
            }
            case "wall": {
                const d = wallData(s.walls[r.id].kind);
                if (name === "name") return d.name;
                if (name === "command1") return d.command1;
                if (name === "command2") return d.command2;
                break;
            }
            case "npc": {
                const n = s.npcs[r.id];
                const d = npcData(n.def);
                switch (name) {
                    case "name":
                        return n.name;
                    case "command1":
                    case "command2":
                        return d[name];
                    case "inCombat":
                        return s.combat?.npc === n;
                    case "hitsPercent":
                        return s.combat?.npc === n ? Math.round((100 * n.hp) / n.maxHp) : NaN;
                    case "combatLevel":
                    case "maxHit":
                    case "attack":
                    case "strength":
                    case "defense":
                    case "hits":
                        return d[name];
                    case "sees":
                        return canBeSeen(s, n.x, n.y, Number(args?.[0]), Number(args?.[1]));
                    case "shopPrice": {
                        const sh = s.shops.find((x) => x.owner === n.name);
                        const item = String(args?.[0]);
                        return sh ? (get(SHOPS.find((x) => x.name === sh.name)?.stock ?? {}, item)?.price ?? NaN) : NaN;
                    }
                }
                break;
            }
            case "player": {
                const o = s.others[r.id];
                if (name === "name") return o.name;
                if (name === "combatLevel") return 40;
                break;
            }
            case "ground": {
                const g = s.ground.find((x) => x.id === r.id);
                if (name === "amount") return g?.n ?? 0;
                const f = itemFact(g?.item ?? "", name);
                if (f !== undefined) return f;
                break;
            }
        }
        throw new Error(`a ${r.kind}'s ${name}`);
    };

    return {
        me: mine,
        of,
        test: (r, name, args, op, rhs) => {
            const v = r ? of(r, name, args) : mine(name, args);
            return typeof v === "number" && compare(v, op, rhs);
        },
    };
}

function noteEval(s: Sim, why: string | null) {
    s.evals.push({tick: s.tick, why});
    if (s.evals.length > 64) s.evals.splice(0, s.evals.length - 64);
}

/**
 * One game tick for a bot script: the world moves, the script runs if something it read or a variable it keeps
 * changed, and the server receives its packets. Else the last run's packets are sent again: a script is a function of
 * what it reads and keeps, so it would send them again.
 * `host` wraps the script's host, to watch what the run asks of it.
 */
export function stepScript(s: Sim, b: Script, host: (h: Host) => Host = (h) => h) {
    if (s.stopped) return;
    advance(s);
    s.heard = {from: s.heard.to, to: s.logged};
    if (s.stopped) return;
    const v = view(s);
    let why: string | null;
    if (!s.reads || !s.run) why = "start";
    else if (s.runFor !== b) why = "program";
    else if (s.run.wrote) why = "variables";
    else why = changedFact(s.reads, v) ?? (s.always ? "every tick" : null);
    noteEval(s, why);
    if (why == null) {
        for (const x of s.run?.sent ?? []) if (!s.stopped) receive(s, x.packet);
        return;
    }
    const w = watch(v);
    const r = tick(b.program, b.library, b.state, b.consts, host(hostOf(w.view)));
    s.run = r;
    s.reads = w.reads;
    s.runFor = b;
    const warnings: string[] = [];
    for (const m of r.marks) {
        if (m.k !== "step" || m.state !== "warn" || !m.source) continue;
        const key = `${m.at}:${m.why}`;
        warnings.push(key);
        if (!s.warnings.includes(key)) note(s, `⚠ ${m.fn}: ${m.why}`);
    }
    s.warnings = warnings;
    if (r.error) {
        s.stopped = `Error: ${r.error.message}`;
        note(s, s.stopped);
        return;
    }
    for (const x of r.sent) if (!s.stopped) receive(s, x.packet);
}

/** What the state panel shows of the bot besides its inventory. */
export function status(s: Sim): string {
    const parts = [`${used(s)}/${INV_SIZE} inv`, `${coins(s)} coins`, `fatigue ${Math.floor(s.fatigue)}%`];
    if (s.batch) parts.push(`batch ${s.batch.done}/${s.batch.total}`);
    if (s.window && s.window.at <= s.tick) parts.push(s.window.k === "bank" ? "bank open" : "shop open");
    if (s.menu) parts.push("menu open");
    if (s.combat) parts.push(`fighting ${s.combat.npc.name} ${Math.max(0, s.combat.npc.hp)}/${s.combat.npc.maxHp}`);
    if (s.prayers.length) parts.push(`praying ${s.prayers.join(", ")}`);
    return parts.join(" · ");
}

export {SKILLS};

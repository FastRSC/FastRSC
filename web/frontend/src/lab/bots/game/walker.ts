// The walker: bot-lang-rs/walk's planner, built for WebAssembly (Gradle's :web:frontend:walkerWasm puts it in
// target/walker), over a realm bake's hosted files (api/nav/<realm>.walk, .cut, .edges, .lbl, .paid and .sitelist).
// Its source is private: a build without it has an empty file in its place, and `walkerModule` answers null.
//
// The lab's bots route as the hosted engine's do, and no other way: on the hosted world (`walk_world_hosted_labels`:
// the walker file cut as a host cuts it, its teleports dropped, the void's kept walks added, gates only quests open
// assumed open), planned by the host's own planner, the same routes, tiles and prices. A bot pays a plan's flat price
// in the tick it gets a new destination, or strays where its route cannot lead it back from; every other tick's step
// is charged its fixed part and the walker's work in it, its near walk's (costs.ts `routeStepUnits`). The gates it
// judges itself, from what the bot's client holds
// (EligibilityInputs.Fact.test), and its profile covers every transport, as a host's does. Each fare is paid from what
// the bot carries, as a hosted bot's: no transport whose fare its pack cannot pay (fares.rs).
//
// Nothing here plans in the hosted planner's place: where it has no route the script is told so, a route through one
// of the few transports the walker's step does not take stops the script, naming it (route.ts `RouteError`), and a
// panic of the walker's is the lab's failure (`WalkerPanic`).

import {gateTree, lacked} from "../../planner/needs.ts";
import type {Realm} from "../lang/api.ts";
import type {Tile} from "./route.ts";

interface Exports {
    memory: WebAssembly.Memory;
    walk_alloc(len: number): number;
    walk_world_hosted_labels(
        bytes: number,
        len: number,
        cut: number,
        cutLen: number,
        edges: number,
        edgesLen: number,
        labels: number,
        labelsLen: number,
        paid: number,
        paidLen: number,
        sites: number,
        sitesLen: number,
    ): number;
    walk_hosted_route(
        w: number,
        p: number,
        sx: number,
        sy: number,
        gx: number,
        gy: number,
        out: number,
        cap: number,
    ): number;
    /** Absent from a walker built before it. */
    walk_hosted_routes?: (
        w: number,
        sx: number,
        sy: number,
        gx: number,
        gy: number,
        cap: number,
        len: number,
    ) => number;
    walk_searcher(w: number): number;
    walk_describe(w: number, len: number): number;
    walk_profile_funded(
        w: number,
        truth: number,
        facts: number,
        cover: number,
        words: number,
        pack: number,
        items: number,
        cache: number,
        len: number,
    ): number;
    walk_profile_free(p: number): void;
    walk_last_panic(out: number, cap: number): number;
    walk_last_refusal(out: number, cap: number): number;
    walk_view_echo(bytes: number, len: number, out: number, cap: number): number;
    walk_local(): number;
    walk_local_work(l: number): bigint;
    walk_reachable(
        w: number,
        l: number,
        n: number,
        view: number,
        len: number,
        x: number,
        y: number,
        radius: number,
    ): number;
    walk_nearest_engaged(
        w: number,
        l: number,
        n: number,
        view: number,
        len: number,
        targets: number,
        nTargets: number,
        radius: number,
        prefer: number,
        out: number,
        cap: number,
    ): number;
    walk_bot(): number;
    walk_bot_free(b: number): void;
    walk_bot_clone(b: number): number;
    walk_bot_crossings(b: number, tickMs: number): number;
    walk_bot_allow(b: number, work: number): void;
    walk_bot_spent(b: number): number;
    walk_bot_priced(b: number): number;
    walk_bot_bodies(b: number): bigint;
    walk_bot_pending(b: number): number;
    walk_bot_lacking(b: number): number;
    walk_bot_ticks(w: number, b: number): number;
    walk_bot_path(w: number, b: number, out: number, cap: number): number;
    walk_doors(walls: number, nWalls: number, gates: number, nGates: number): number;
    walk_npcs(facts: number, n: number, blocking: number): number;
    walk_npc_blocks(n: number, id: number, level: number): number;
    walk_combat_level(base: number): number;
    walk_step(
        w: number,
        s: number,
        l: number,
        b: number,
        p: number,
        profile: bigint,
        d: number,
        n: number,
        view: number,
        len: number,
        goals: number,
        nGoals: number,
        target: number,
        nTarget: number,
        out: number,
        cap: number,
    ): number;
}

/** `Walker.allow`'s no bound. */
export const UNBOUNDED = 0xffffffff;

const WASM = new URL("../../../../target/walker/walk.wasm", import.meta.url);

/** The walker's module; null in a build without it. */
export async function walkerModule(): Promise<WebAssembly.Module | null> {
    let bytes: ArrayBuffer;
    if (WASM.protocol === "file:") {
        const fs = "node:fs/promises";
        const {readFile} = (await import(/* @vite-ignore */ fs)) as typeof import("node:fs/promises");
        const b = await readFile(WASM);
        bytes = b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);
    } else {
        const r = await fetch(WASM);
        if (!r.ok) throw new Error(`${WASM.href}: ${String(r.status)}`);
        bytes = await r.arrayBuffer();
    }
    return bytes.byteLength === 0 ? null : WebAssembly.compile(bytes);
}

/**
 * A realm's hosted files, as its bake has them under api/nav/: the walker file; the void taken off the map and its kept
 * walks; the hosted planner's labels and the legs between its paid arcs (the walker's examples/window.rs writes both).
 */
export interface WalkFiles {
    walk: Uint8Array;
    cut: Uint8Array;
    edges: Uint8Array;
    labels: Uint8Array;
    paid: Uint8Array;
    /** The scenery sites whose distances the walker builds as bots ask (`sites::Sites::list`, `<realm>.sitelist`). */
    sites: Uint8Array;
}

/** The walker stopped inside a call (a panic: its build aborts on one), with what it said. */
export class WalkerPanic extends Error {}

/** A walker built without the call that lists every route. */
export class NoRoutesList extends Error {}

/** What the walker last panicked with, read after a call trapped. */
function panicText(w: Exports, panic: number): string {
    const len = Math.min(PANIC_BYTES, w.walk_last_panic(panic, PANIC_BYTES));
    return new TextDecoder().decode(new Uint8Array(w.memory.buffer, panic, len));
}

/** `call`'s answer; a trap inside it thrown as a `WalkerPanic` with the walker's own words. */
function guarded<T>(w: Exports, panic: number, call: () => T): T {
    try {
        return call();
    } catch (e) {
        if (!(e instanceof WebAssembly.RuntimeError)) throw e;
        throw new WalkerPanic(`the walker panicked: ${panicText(w, panic) || e.message}`);
    }
}

/**
 * The hosted world of `files` in `w`'s memory; `panic`, `PANIC_BYTES` from `walk_alloc`, takes a panic's text. Throws
 * when this walker does not read the files, naming the walker file's header, or when loading them panicked.
 */
function loadWorld(w: Exports, files: WalkFiles, panic: number): number {
    const put = (b: Uint8Array) => {
        const at = w.walk_alloc(Math.max(1, b.length));
        new Uint8Array(w.memory.buffer, at, b.length).set(b);
        return at;
    };
    // The walker file's bytes are the walker's to free; the others it reads and leaves.
    const [walk, cut, edges, labels, paid, sites] = [
        files.walk,
        files.cut,
        files.edges,
        files.labels,
        files.paid,
        files.sites,
    ].map(put);
    const world = guarded(w, panic, () =>
        w.walk_world_hosted_labels(
            walk,
            files.walk.length,
            cut,
            files.cut.length,
            edges,
            files.edges.length,
            labels,
            files.labels.length,
            paid,
            files.paid.length,
            sites,
            files.sites.length,
        ),
    );
    if (world !== 0) return world;
    const said = panicText(w, panic);
    if (said !== "") throw new Error(`the walker panicked loading its files: ${said}`);
    const header = new TextDecoder("latin1").decode(files.walk.subarray(0, 8)).replace(/[^\x20-\x7e]/g, "?");
    throw new Error(
        `the walker does not read its files: the walker file ${String(files.walk.length)} bytes headed "${header}", ` +
            `cut ${String(files.cut.length)}, edges ${String(files.edges.length)}, labels ${String(files.labels.length)}, ` +
            `paid legs ${String(files.paid.length)}, sites ${String(files.sites.length)}`,
    );
}

/** Throws as the lab's walker would on `files`, when `module` does not read them (`loadWorld`). */
export function checkWalkFiles(module: WebAssembly.Module, files: WalkFiles): void {
    const w = new WebAssembly.Instance(module, {}).exports as unknown as Exports;
    loadWorld(w, files, w.walk_alloc(PANIC_BYTES));
}

/** A fact a transport's gate reads, as the walker file holds it (nav WalkFile.Fact). */
export interface GateFact {
    kind: string;
    item: number;
    /** nav's Skill ordinal: the client's stat order; -1 for none. */
    skill: number;
    threshold: number;
    key: string;
}

export interface WalkTransport {
    name: string;
    /** On a hosted world, a way the cut assumed open: the gate it came with, a postfix program over the facts. */
    assumed?: number[];
    /** Its own gate where it has one, a postfix program over the facts. */
    gate?: number[];
    kind: string;
    /** Deci-ticks a use takes. */
    cost: number;
    /** Cast from a region rather than taken from an entry. */
    region: boolean;
}

/**
 * Something a fare spends (nav WalkFile.Consumable): an item by its id, or a charge an item holds by a negative id,
 * `perItem` of them an item less the uses the player-cache int `usesKey` counts on the one in use (Charge.held).
 */
interface Consumable {
    id: number;
    item?: number;
    perItem?: number;
    usesKey?: string;
}

/** What the facts read of the bot, from its client. */
export interface Account {
    /** Unnoted items carried, worn ones too, by id. */
    carried: ReadonlyMap<number, number>;
    /** Noted items carried, by id. */
    notes: ReadonlyMap<number, number>;
    /** Items in the pack, worn ones too where the world has no equipment tab: what takes a pack slot. */
    packed: ReadonlySet<number>;
    freeSlots: number;
    /** The bot's combat level, as the server sends it; 0 until it has, as a hosted bot's stats not yet known. */
    combat: number;
    current: readonly number[];
    base: readonly number[];
    /** By quest id, its stage, -1 complete; a quest not listed is at 0. */
    quests: ReadonlyMap<number, number>;
    /** The bank as last seen, by id, noted and unnoted alike; empty while never seen. */
    banked: ReadonlyMap<number, number>;
    /** The player cache's ints the host tracks, by key: a key absent is one nobody tracks (CacheValues). */
    cache: ReadonlyMap<string, number>;
    questPoints: number;
    stackable(item: number): boolean;
}

/** An account as plain data, to keep and post: `stackable` is the realm's items' to answer again (`accountOf`). */
export interface AccountState {
    carried: [number, number][];
    notes: [number, number][];
    packed: number[];
    freeSlots: number;
    combat: number;
    current: number[];
    base: number[];
    quests: [number, number][];
    banked: [number, number][];
    cache: [string, number][];
    questPoints: number;
}

export function stateOf(a: Account): AccountState {
    return {
        carried: [...a.carried],
        notes: [...a.notes],
        packed: [...a.packed],
        freeSlots: a.freeSlots,
        combat: a.combat,
        current: [...a.current],
        base: [...a.base],
        quests: [...a.quests],
        banked: [...a.banked],
        cache: [...a.cache],
        questPoints: a.questPoints,
    };
}

export function accountOf(s: AccountState, stackable: (item: number) => boolean): Account {
    return {
        carried: new Map(s.carried),
        notes: new Map(s.notes),
        packed: new Set(s.packed),
        freeSlots: s.freeSlots,
        combat: s.combat,
        current: s.current,
        base: s.base,
        quests: new Map(s.quests),
        banked: new Map(s.banked),
        cache: new Map(s.cache),
        questPoints: s.questPoints,
        stackable,
    };
}

/** What the gates' item facts read beyond the walker's own sections: the item sets the walker file holds (walkFile.ts). */
export interface ItemSets {
    meleeWeapons: readonly number[];
    banned: Readonly<Record<string, readonly number[]>>;
    noteBans: Readonly<Record<string, readonly number[]>>;
    meals: readonly number[];
}

/** nav's Skill.HITS. */
const HITS = 3;
/** Profiles kept made: past it the least recently used is freed. */
const PROFILES_KEPT = 256;
const PANIC_BYTES = 1024;

/**
 * `walk_step`'s answer: the commands' count, then each command's kind and ints (ffi.rs STEP_*), at most
 * `MAX_COMMANDS` of them and one walk of at most `STEP_TILES` tiles (step.rs MAX_COMMANDS, follow.rs PACKET).
 */
const MAX_COMMANDS = 4;
const STEP_TILES = 25;
const STEP_CAP = 1 + 2 + 2 * STEP_TILES + MAX_COMMANDS * 6;
/** The ints `walk_bot_path` may fill: a stretch of 256 tiles; a longer one is not followed. */
const PATH_CAP = 3 + 2 * 256;
const STEP_WALK = 0;
const STEP_TAKE = 1;
const STEP_BANK = 2;
const STEP_ARRIVED = 3;
const STEP_NO_ROUTE = 4;
const STEP_WAIT = 6;
const STEP_CLICK = 7;
const STEP_FIRE = 8;
const STEP_CROSS = 9;
const STEP_STUCK = 10;
const STEP_NPC_BLOCKING = 11;
const CLICK_WALL = 1;
const CLICK_SCENERY = 2;
/** A crossing's commands (ffi.rs CROSS_*). */
const CROSS_WALL1 = 1;
const CROSS_WALL2 = 2;
const CROSS_SCENERY1 = 3;
const CROSS_SCENERY2 = 4;
const CROSS_USE_ON_WALL = 5;
const CROSS_USE_ON_SCENERY = 6;
const CROSS_USE_ON_NPC = 7;
const CROSS_NPC1 = 8;
const CROSS_NPC2 = 9;
const CROSS_TALK = 10;
const CROSS_CAST_SELF = 11;
const CROSS_CAST_SCENERY = 12;
const CROSS_ITEM_COMMAND = 13;
const CROSS_ANSWER = 14;
const CROSS_WEAR = 15;
const CROSS_UNWEAR = 16;
/** How a crossing's tries ended (ffi.rs WHY_*). */
const WHY = [
    "",
    "nothing carried to take it",
    "its target out of reach",
    "its item worn",
    "refused",
    "unanswered",
    "unfinished after its fare",
];
/** walk_npcs's flags of an NPC def (ffi.rs NPC_*). */
const NPC_KNOWN = 1;
const NPC_ATTACKABLE = 2;
const NPC_AGGRESSIVE = 4;
/**
 * A step's target's ints: its kind; a mob's server index, or a thing's x, y, id and direction; the action and its
 * radius; the engage bits (ffi.rs TARGET_*, ACT_*, ENGAGE_*).
 */
const TARGET_INTS = 8;
/** The widest radius of a rule of a projectile's line the walker takes (engage.rs `LINE_REACH`). */
export const LINE_REACH = 5;
/** The most targets one `walk_nearest_engaged` takes (step.rs MAX_NEAREST_TARGETS). */
export const NEAREST_TARGETS = 256;
const TARGET = {npc: 1, player: 2, scenery: 3, wall: 4, ground: 5} as const;
const ACT = {
    melee: 1,
    range: 2,
    cast: 4,
    object: 5,
    castOnScenery: 6,
    take: 7,
    useOnGround: 8,
    tinderbox: 9,
} as const;
const ENGAGE_BREAKS_OFF = 1;

/** What an action is taken on (the walker's step::Target): a mob by its server index, a thing by where it stands. */
export type Target =
    | {kind: "npc" | "player"; index: number}
    | {kind: "scenery" | "wall"; x: number; y: number; id: number; dir: number}
    | {kind: "ground"; x: number; y: number; id: number};

/**
 * The action taken on a target, by the reach its handler tests (the walker's step::Act): on a mob, a melee action or a
 * ranged attack within its radius, or a spell, which a ground item takes too; a scenery's or a wall's command or an
 * item used on one; a spell on scenery; a ground item taken, an item used on it, or a tinderbox used on it.
 */
export type Act =
    | {kind: "melee"}
    | {kind: "range"; radius: number}
    | {kind: "cast" | "object" | "castOnScenery" | "take" | "useOnGround" | "tinderbox"};

/**
 * An action this tick (the walker's step::Engage): `breaksOff` sends a walk onto the bot's own tile ahead of it in a
 * fight, which ends the fight once the game lets it.
 */
export interface Engage {
    target: Target;
    act: Act;
    breaksOff: boolean;
}

/** What the walker reads of a world's NPCs, as the world gives them (Sandbox.serverTraits' `walk`). */
/** The skills a combat level reads (the walker's live::COMBAT_SKILLS). */
const COMBAT_SKILLS = 7;

export interface WalkNpcs {
    /** The world's `npc_blocking`. */
    blocking: number;
    /** By def id: attackable and aggressive (0 or 1) and its combat level; null for none. */
    npcs: readonly (readonly [number, number, number] | null)[];
}

/** The doors and gates any player opens with a click (the walker's step::Doors): boundary ids, and scenery with its size. */
export interface StepDoors {
    walls: readonly number[];
    gates: readonly {id: number; w: number; h: number}[];
}

/** A door a step clicks: a boundary on its edge, or a scenery by its anchor. */
export type Door = {kind: "wall"; x: number; y: number; dir: number} | {kind: "scenery"; x: number; y: number};

/** An item a crossing's command names: an inventory slot, or an equipment slot. */
export interface CrossItem {
    worn: boolean;
    slot: number;
}

/** A crossing's command (cross.rs `Act`); `op` a command's number. */
export type CrossAct =
    | {k: "wall"; x: number; y: number; dir: number; op: 1 | 2}
    | {k: "scenery"; x: number; y: number; op: 1 | 2}
    | {k: "useOnWall"; item: CrossItem; x: number; y: number; dir: number}
    | {k: "useOnScenery"; item: CrossItem; x: number; y: number}
    | {k: "useOnNpc"; item: CrossItem; npc: number}
    | {k: "npcCommand"; npc: number; op: 1 | 2}
    | {k: "talk"; npc: number}
    | {k: "castSelf"; spell: number}
    | {k: "castScenery"; spell: number; x: number; y: number}
    | {k: "itemCommand"; item: CrossItem}
    | {k: "answer"; option: number}
    | {k: "wear"; slot: number}
    | {k: "unwear"; item: CrossItem};

/** `STEP_CROSS`'s five ints as the command they name. */
function crossAct(kind: number, a: number, b: number, c: number, d: number): CrossAct {
    const item = (v: number): CrossItem => (v < 0 ? {worn: true, slot: -1 - v} : {worn: false, slot: v});
    switch (kind) {
        case CROSS_WALL1:
        case CROSS_WALL2:
            return {k: "wall", x: a, y: b, dir: c, op: kind === CROSS_WALL1 ? 1 : 2};
        case CROSS_SCENERY1:
        case CROSS_SCENERY2:
            return {k: "scenery", x: a, y: b, op: kind === CROSS_SCENERY1 ? 1 : 2};
        case CROSS_USE_ON_WALL:
            return {k: "useOnWall", item: item(a), x: b, y: c, dir: d};
        case CROSS_USE_ON_SCENERY:
            return {k: "useOnScenery", item: item(a), x: b, y: c};
        case CROSS_USE_ON_NPC:
            return {k: "useOnNpc", item: item(a), npc: b};
        case CROSS_NPC1:
        case CROSS_NPC2:
            return {k: "npcCommand", npc: a, op: kind === CROSS_NPC1 ? 1 : 2};
        case CROSS_TALK:
            return {k: "talk", npc: a};
        case CROSS_CAST_SELF:
            return {k: "castSelf", spell: a};
        case CROSS_CAST_SCENERY:
            return {k: "castScenery", spell: a, x: b, y: c};
        case CROSS_ITEM_COMMAND:
            return {k: "itemCommand", item: item(a)};
        case CROSS_ANSWER:
            return {k: "answer", option: a};
        case CROSS_WEAR:
            return {k: "wear", slot: a};
        case CROSS_UNWEAR:
            return {k: "unwear", item: item(a)};
    }
    throw new Error(`walk_step's crossing command of kind ${String(kind)}`);
}

/** One of a bot's commands this tick from the walker's step, in their order (ffi.rs walk_step). */
export type StepCommand =
    /** Walk the tiles, the next first. */
    | {k: "walk"; tiles: Tile[]}
    /** Click the door. */
    | {k: "click"; door: Door}
    /** The action the step was asked for (`Engage`). */
    | {k: "fire"}
    /** Take the transport: the bot stands on its entry. Only for a crossing the walker does not take. */
    | {k: "take"; transport: WalkTransport; landing: Tile}
    /** A crossing's command. */
    | {k: "cross"; act: CrossAct}
    /** The crossing's tries ended the same way three times in a row, and are tried on. */
    | {k: "stuck"; transport: WalkTransport; why: string}
    /**
     * An NPC of this server index and id holds the walk's next tile, and no way round it was found: the bot sends
     * nothing and waits on it.
     */
    | {k: "npcBlocking"; npc: number; id: number}
    | {k: "wait"}
    | {k: "arrived"}
    | {k: "noRoute"};

/** `e` as `walk_step`'s target ints (ffi.rs TARGET_INTS). */
function targetInts(e: Engage): number[] {
    const t = e.target;
    let where: number[];
    switch (t.kind) {
        case "npc":
        case "player":
            where = [t.index, 0, 0, 0];
            break;
        case "scenery":
        case "wall":
            where = [t.x, t.y, t.id, t.dir];
            break;
        case "ground":
            where = [t.x, t.y, t.id, 0];
    }
    const radius = e.act.kind === "range" ? e.act.radius : 0;
    if (radius > LINE_REACH)
        throw new Error(`a line of ${String(radius)} tiles, past the walker's ${String(LINE_REACH)}`);
    return [TARGET[t.kind], ...where, ACT[e.act.kind], radius, e.breaksOff ? ENGAGE_BREAKS_OFF : 0];
}

/** Each item list as a set, made once a list: the gates' lists run to hundreds of items, an account's to a few. */
const SETS = new WeakMap<readonly number[], ReadonlySet<number>>();
const NO_ITEMS: readonly number[] = [];
function setOf(ids: readonly number[] | undefined): ReadonlySet<number> {
    const list = ids ?? NO_ITEMS;
    let s = SETS.get(list);
    if (s === undefined) {
        s = new Set(list);
        SETS.set(list, s);
    }
    return s;
}
const anyIn = (held: ReadonlyMap<number, number>, ids: readonly number[] | undefined) => {
    const set = setOf(ids);
    for (const [id, n] of held) if (n > 0 && set.has(id)) return true;
    return false;
};

/** Whether `f` holds for the account (EligibilityInputs.Fact.test, under NavPolicy.DEFAULT). */
export function holds(f: GateFact, a: Account, sets: ItemSets): boolean {
    const count = (id: number) => a.carried.get(id) ?? 0;
    const stage = (id: number) => a.quests.get(id) ?? 0;
    const carriesAny = (ids: readonly number[] | undefined, notes: readonly number[] | undefined) =>
        anyIn(a.carried, ids) || anyIn(a.notes, notes);
    switch (f.kind) {
        case "CARRIED_AT_LEAST":
            return count(f.item) >= f.threshold;
        case "NOT_CARRYING":
            return count(f.item) <= f.threshold;
        case "ROOM_FOR":
            return a.stackable(f.item) && count(f.item) > 0 ? true : a.freeSlots >= Math.max(1, f.threshold);
        case "WEARING":
            return count(f.item) >= 1;
        case "SKILL_AT_LEAST":
            return (
                (a.current.at(f.skill) ?? 0) >= f.threshold ||
                (f.skill === HITS && (a.base.at(f.skill) ?? 0) >= f.threshold && anyIn(a.carried, sets.meals))
            );
        case "BASE_SKILL_AT_LEAST":
            return (a.base.at(f.skill) ?? 0) >= f.threshold;
        case "QUEST_AT_LEAST":
            return stage(f.item) < 0 || stage(f.item) >= f.threshold;
        case "QUEST_COMPLETE":
            return stage(f.item) < 0;
        case "QUEST_EQUALS":
            return stage(f.item) === f.threshold;
        case "CARRYING_MELEE_WEAPON":
            return anyIn(a.carried, sets.meleeWeapons);
        case "NOT_CARRYING_COMBAT_GEAR":
        case "NOT_CARRYING_MAGE_ARENA_BANNED":
            return !carriesAny(sets.banned[f.kind], sets.noteBans[f.kind]);
        case "NOT_CARRYING_TOMB_BANNED":
            // What is worn off the pack the tomb lets in (GlarialTombAccess.carriesBannedGear).
            return ![...a.packed].some((id) => setOf(sets.banned[f.kind]).has(id));
        // The player cache's values the client is not sent: a key not tracked passes (EligibilityInputs's
        // CacheValues).
        case "CACHE_BOOL":
        case "CACHE_INT_AT_LEAST":
        case "CACHE_INT_EQUALS":
            return true;
        case "OWNED_AT_LEAST":
            // Carried or banked, noted or not: only a fare's condition reads it.
            return count(f.item) + (a.notes.get(f.item) ?? 0) + (a.banked.get(f.item) ?? 0) >= f.threshold;
        case "QUEST_POINTS_AT_LEAST":
            return a.questPoints >= f.threshold;
        case "TOTAL_LEVEL_AT_LEAST":
            return a.base.reduce((n, l) => n + l, 0) >= f.threshold;
        case "TELEPORT_SPELLS_ALLOWED":
        case "TELEPORT_JEWELLERY_ALLOWED":
            return false;
    }
    throw new Error(`a gate's fact of kind ${f.kind}`);
}

/** A hosted route as the Route panel shows it (ffi.rs walk_hosted_route): what a bot of the account would walk. */
export interface HostedRoute {
    /** What the planner weighs it at, in deci-ticks: its time and its fares. */
    weight: number;
    /** What it takes, in deci-ticks. */
    time: number;
    /** Its transports in order: a cast has no entry. */
    hops: {transport: WalkTransport; entry: Tile | null; landing: Tile}[];
    /** Its steps, walks and transports. */
    steps: number;
    /** Every tile it crosses, the start first; `jump` on one a transport lands on. */
    tiles: (Tile & {jump: boolean})[];
}

/** walk_hosted_route's ints (ffi.rs ROUTE_HEADER, STEP_INTS, TILE_INTS). */
const ROUTE_HEADER = 6;
const STEP_INTS = 6;
const TILE_INTS = 3;

/** The walker over a realm's hosted files (`WalkFiles`), its world loaded by `load` or on its first use. */
export class Walker {
    private readonly wasm: Exports;
    private file: WalkFiles | null;
    private world = 0;
    private searcher = 0;
    private facts: GateFact[] = [];
    transports: WalkTransport[] = [];
    private consumables: Consumable[] = [];
    private readonly sets: ItemSets;
    /** The profiles made, by `key`, least recently used first; `id` names one to `walk_step`, never reused. */
    private readonly profiles = new Map<string, {p: number; id: bigint}>();
    private profilesMade = 0n;
    private cover = 0;
    private words = 0;
    /** The buffers the calls take and fill, made once: `walk_alloc`'s are never freed. */
    private buf = {
        len: 0,
        truth: 0,
        pack: 0,
        cache: 0,
        cacheCap: 0,
        panic: 0,
        step: 0,
        path: 0,
        target: 0,
        goal: 0,
        view: 0,
        viewCap: 0,
        targets: 0,
        nearest: 0,
        nearestCap: 0,
        base: 0,
    };
    private local = 0;
    /** The doors and gates its steps open. */
    readonly doorsOf: StepDoors;
    /** The map's tiles a row, every floor's rows one under another: the walker file's header's, after its magic. */
    readonly width: number;
    private doors = 0;
    /** The NPC facts made, by the world's facts they were made of. */
    private readonly npcs = new Map<string, number>();
    /** The ms its world took to load. */
    buildMs = 0;
    /** Why the world did not load, which every later use of it answers. */
    private failed: Error | null = null;
    private route_ = {at: 0, cap: 0};

    /**
     * Over `file`, the realm's hosted files, the gates' item facts judged by `sets`.
     */
    constructor(module: WebAssembly.Module, file: WalkFiles, sets: ItemSets, doors: StepDoors) {
        this.wasm = new WebAssembly.Instance(module, {}).exports as unknown as Exports;
        this.file = file;
        this.width = new DataView(file.walk.buffer, file.walk.byteOffset, file.walk.byteLength).getInt32(8);
        this.sets = sets;
        this.doorsOf = doors;
    }

    private built(): number {
        if (this.world !== 0) return this.world;
        if (this.failed !== null) throw this.failed;
        const file = this.file;
        if (file === null) throw new Error("the walker's world is built twice at once");
        this.file = null;
        const t0 = performance.now();
        const w = this.wasm;
        let world: number;
        try {
            this.buf.panic = w.walk_alloc(PANIC_BYTES);
            world = loadWorld(w, file, this.buf.panic);
        } catch (e) {
            this.failed = e instanceof Error ? e : new Error(String(e));
            throw this.failed;
        }
        this.world = world;
        this.searcher = w.walk_searcher(world);
        this.buf.len = w.walk_alloc(8);
        const json = w.walk_describe(world, this.buf.len);
        if (json === 0) throw new Error(`the walker panicked: ${this.panic()}`);
        const len = new DataView(w.memory.buffer).getUint32(this.buf.len, true);
        const about = JSON.parse(new TextDecoder().decode(new Uint8Array(w.memory.buffer, json, len))) as {
            facts: GateFact[];
            transports: WalkTransport[];
            consumables: Consumable[];
        };
        this.facts = about.facts;
        this.transports = about.transports;
        this.consumables = about.consumables;
        this.words = Math.ceil(this.transports.length / 64);
        this.cover = w.walk_alloc(this.words * 8);
        const cover = new BigUint64Array(w.memory.buffer, this.cover, this.words);
        // Every transport of the hosted world, as a host's bots: its planner takes a gate's transports all or none.
        this.transports.forEach((_, i) => {
            cover[i >> 6] |= 1n << BigInt(i & 63);
        });
        this.buf.truth = w.walk_alloc(Math.max(1, this.facts.length));
        this.buf.pack = w.walk_alloc(Math.max(1, this.consumables.length) * 8);
        this.buf.cacheCap = 64;
        this.buf.cache = w.walk_alloc(this.buf.cacheCap);
        this.buf.step = w.walk_alloc(STEP_CAP * 4);
        this.buf.path = w.walk_alloc(PATH_CAP * 4);
        this.buf.target = w.walk_alloc(TARGET_INTS * 4);
        this.buf.targets = w.walk_alloc(NEAREST_TARGETS * TARGET_INTS * 4);
        this.buf.goal = w.walk_alloc(8);
        this.local = w.walk_local();
        const {walls, gates} = this.doorsOf;
        const wallsAt = w.walk_alloc(Math.max(1, walls.length) * 2);
        new Uint16Array(w.memory.buffer, wallsAt, walls.length).set(walls);
        const gatesAt = w.walk_alloc(Math.max(1, gates.length) * 4);
        new Uint32Array(w.memory.buffer, gatesAt, gates.length).set(
            gates.map((g) => (g.id | (Math.max(1, g.w) << 16) | (Math.max(1, g.h) << 24)) >>> 0),
        );
        this.doors = w.walk_doors(wallsAt, walls.length, gatesAt, gates.length);
        if (this.local === 0 || this.doors === 0) throw new Error(`the walker panicked: ${this.panic()}`);
        this.buildMs = performance.now() - t0;
        return world;
    }

    /** Loads its world, if it is not yet: 2 to 4 s under wasm. Never inside a bot's tick. */
    load(): void {
        this.built();
    }

    private panic(): string {
        return panicText(this.wasm, this.buf.panic);
    }

    /**
     * The route a bot of the account gets from `from` to `to`, every tile of it (ffi.rs walk_hosted_route): the hosted
     * planner's own plan, as `step` walks it. Null for no route.
     */
    route(account: Account, from: Tile, to: Tile): HostedRoute | null {
        const world = this.built();
        const w = this.wasm;
        const profile = this.profile(account);
        for (;;) {
            if (this.route_.cap === 0) {
                this.route_.cap = 1 << 14;
                this.route_.at = w.walk_alloc(this.route_.cap * 4);
            }
            const {at, cap} = this.route_;
            const n = guarded(w, this.buf.panic, () =>
                w.walk_hosted_route(world, profile.p, from.x, from.y, to.x, to.y, at, cap),
            );
            if (n === -1) return null;
            if (n === -3) throw new WalkerPanic(`the walker panicked: ${this.panic()}`);
            const r = new Int32Array(w.memory.buffer, at, Math.min(cap, ROUTE_HEADER));
            if (n === -2) {
                // The counts it wrote say how much it needs.
                this.route_.cap = Math.max(2 * cap, ROUTE_HEADER + STEP_INTS * r[3] + TILE_INTS * r[5]);
                this.route_.at = w.walk_alloc(this.route_.cap * 4);
                continue;
            }
            if (n < 0) throw new Error(`walk_hosted_route answered ${String(n)}`);
            const out = new Int32Array(w.memory.buffer, at, n);
            const [weight, time, , steps, , tiles] = out;
            const hops: HostedRoute["hops"] = [];
            for (let k = 0; k < steps; k++) {
                const [kind, transport, ex, ey, lx, ly] = out.subarray(ROUTE_HEADER + STEP_INTS * k);
                if (kind !== 1 && kind !== 2) continue;
                hops.push({
                    transport: this.transports[transport],
                    entry: kind === 1 ? {x: ex, y: ey} : null,
                    landing: {x: lx, y: ly},
                });
            }
            const tilesAt = ROUTE_HEADER + STEP_INTS * steps;
            const drawn: HostedRoute["tiles"] = [];
            for (let k = 0; k < tiles; k++) {
                const [x, y, jump] = out.subarray(tilesAt + TILE_INTS * k);
                drawn.push({x, y, jump: jump !== 0});
            }
            return {weight, time, hops, steps, tiles: drawn};
        }
    }

    /** Whether this walker lists every route between two tiles (`allRoutes`). */
    get listsRoutes(): boolean {
        return typeof this.wasm.walk_hosted_routes === "function";
    }

    /**
     * Every route the hosted world knows from `from` to `to`, lightest first, `cap` at most (0: the walker's default),
     * as the walker's JSON (its docs/routes-debug.md, world 1; ffi.rs walk_hosted_routes). For the lab's debugging
     * alone: no bot's step reads it. Throws `NoRoutesList` where the walker has no such call.
     */
    allRoutes(from: Tile, to: Tile, cap = 0): string {
        const world = this.built();
        const w = this.wasm;
        const list = w.walk_hosted_routes;
        if (list === undefined) throw new NoRoutesList("All routes needs a newer walker");
        const at = guarded(w, this.buf.panic, () => list(world, from.x, from.y, to.x, to.y, cap, this.buf.len));
        if (at === 0) throw new WalkerPanic(`the walker panicked: ${this.panic()}`);
        const len = new DataView(w.memory.buffer).getUint32(this.buf.len, true);
        return new TextDecoder().decode(new Uint8Array(w.memory.buffer, at, len));
    }

    /** The facts gates read, in the order `truths` gives them (walk_describe). */
    gateFacts(): readonly GateFact[] {
        this.built();
        return this.facts;
    }

    /** The account's facts' truths, as its profile takes them. */
    truths(a: Account): boolean[] {
        this.built();
        return this.facts.map((f) => holds(f, a, this.sets));
    }

    /** What the account's pack can pay of each consumable (fares.rs Funds::new, Charge.held). */
    private purse(a: Account): number[] {
        return this.consumables.map((k) => {
            if (k.item === undefined) return a.carried.get(k.id) ?? 0;
            const items = a.carried.get(k.item) ?? 0;
            const per = k.perItem ?? 0;
            const used = Math.min(per, Math.max(0, a.cache.get(k.usesKey ?? "") ?? 0));
            return items === 0 ? 0 : per * items - used;
        });
    }

    /**
     * What a profile is kept to of the account's (fares.rs Funds::new): the pack as the consumables' items, each once
     * with its count, (item id, count) pairs; the player cache as the charges' use counters (CacheValues::parse).
     */
    funds(a: Account): {pack: number[]; cache: Uint8Array} {
        this.built();
        const pack: number[] = [];
        const items = new Set<number>();
        const cache: Uint8Array[] = [];
        const text = new TextEncoder();
        for (const k of this.consumables) {
            const item = k.item ?? k.id;
            if (!items.has(item)) pack.push(item, a.carried.get(item) ?? 0);
            items.add(item);
            const used = k.usesKey === undefined ? undefined : a.cache.get(k.usesKey);
            if (k.usesKey !== undefined && used !== undefined) {
                const name = text.encode(k.usesKey);
                const v = new Uint8Array(1 + 2 + name.length + 4);
                const view = new DataView(v.buffer);
                view.setUint8(0, 1);
                view.setUint16(1, name.length);
                v.set(name, 3);
                view.setInt32(3 + name.length, used);
                cache.push(v);
            }
        }
        const out = new Uint8Array(cache.reduce((n, v) => n + v.length, 0));
        let at = 0;
        for (const v of cache) {
            out.set(v, at);
            at += v.length;
        }
        return {pack, cache: out};
    }

    /** The account's profile: its facts' truths and what its pack pays, made once for each. */
    private profile(a: Account): {p: number; id: bigint} {
        const truth = this.facts.map((f) => (holds(f, a, this.sets) ? 1 : 0));
        const purse = this.purse(a);
        const key = `${truth.join("")} ${purse.join(",")}`;
        let p = this.profiles.get(key);
        if (p !== undefined) {
            this.profiles.delete(key);
            this.profiles.set(key, p);
            return p;
        }
        const w = this.wasm;
        new Uint8Array(w.memory.buffer, this.buf.truth, truth.length).set(truth);
        const {pack, cache} = this.funds(a);
        new Uint32Array(w.memory.buffer, this.buf.pack, pack.length).set(pack);
        const len = cache.length;
        if (len > this.buf.cacheCap) {
            this.buf.cacheCap = Math.max(len, 2 * this.buf.cacheCap);
            this.buf.cache = w.walk_alloc(this.buf.cacheCap);
        }
        new Uint8Array(w.memory.buffer, this.buf.cache, len).set(cache);
        const made = w.walk_profile_funded(
            this.world,
            this.buf.truth,
            truth.length,
            this.cover,
            this.words,
            this.buf.pack,
            pack.length / 2,
            this.buf.cache,
            len,
        );
        if (made === 0) throw new Error(`the walker refused the facts: ${this.panic()}`);
        p = {p: made, id: ++this.profilesMade};
        this.profiles.set(key, p);
        if (this.profiles.size > PROFILES_KEPT) {
            const [oldest, kept] = this.profiles.entries().next().value as [string, {p: number; id: bigint}];
            this.profiles.delete(oldest);
            w.walk_profile_free(kept.p);
        }
        return p;
    }

    /** What decides the account's plans: its facts' truths, what its pack pays and its combat level. */
    key(a: Account): string {
        this.built();
        return `${this.facts.map((f) => (holds(f, a, this.sets) ? "1" : "0")).join("")} ${this.purse(a).join(",")} ${String(a.combat)}`;
    }

    /**
     * A bot's navigator for `step`: one goal at a time, its route kept between ticks, taking its crossings itself in
     * ticks of `tickMs`. Freed by `freeBot`.
     */
    bot(tickMs: number): number {
        this.built();
        const b = this.wasm.walk_bot();
        if (b === 0) throw new Error(`the walker panicked: ${this.panic()}`);
        if (this.wasm.walk_bot_crossings(b, tickMs) !== 0) throw new Error(`walk_bot_crossings refused ${tickMs} ms`);
        return b;
    }

    /** A copy of bot `b`'s navigator, its route and state as they stand (ffi.rs walk_bot_clone); freed by `freeBot`. */
    cloneBot(b: number): number {
        const c = this.wasm.walk_bot_clone(b);
        if (c === 0) throw new WalkerPanic(`the walker panicked: ${this.panic()}`);
        return c;
    }

    freeBot(b: number): void {
        this.wasm.walk_bot_free(b);
    }

    /**
     * The work each of bot `b`'s steps from now on may spend, in the walker's work units (ffi.rs walk_bot_allow);
     * `UNBOUNDED` for no bound. A bot never allowed any spends its own share a tick (ffi.rs BOT_SHARE).
     */
    allow(b: number, work: number): void {
        if (!(Number.isInteger(work) && work >= 0 && work <= UNBOUNDED)) throw new Error(`an allowance of ${work}`);
        this.wasm.walk_bot_allow(b, work);
    }

    /** The work bot `b`'s last step spent (ffi.rs walk_bot_spent): on the hosted world its new plans' prices alone. */
    spent(b: number): number {
        return this.wasm.walk_bot_spent(b) >>> 0;
    }

    /** Bot `b`'s steps so far that found a body on the walk ahead, and the walks found round one (ffi.rs walk_bot_bodies). */
    bodies(b: number): {ahead: number; detours: number} {
        const v = this.wasm.walk_bot_bodies(b);
        return {ahead: Number(v >> 32n), detours: Number(v & 0xffff_ffffn)};
    }

    /** The part of `spent` that is new plans' flat prices (ffi.rs walk_bot_priced, step.rs PLAN_PRICE each). */
    priced(b: number): number {
        return this.wasm.walk_bot_priced(b) >>> 0;
    }

    /**
     * The ticks from where bot `b` stood at its last step to the end of the route it walks (ffi.rs walk_bot_ticks);
     * NaN while a plan is under way, or with no route.
     */
    ticks(b: number): number {
        const t = this.wasm.walk_bot_ticks(this.built(), b) >>> 0;
        return t === UNBOUNDED ? NaN : t;
    }

    /**
     * The stretch bot `b`'s walk holds as of its last step (ffi.rs walk_bot_path): its serial, which changes exactly
     * when its tiles do, the bot's place on it, and the tiles, x and y a pair each; null with none, or one longer than
     * `PATH_CAP` holds.
     */
    path(b: number): {serial: number; at: number; tiles: Int32Array} | null {
        const w = this.wasm;
        const n = w.walk_bot_path(this.built(), b, this.buf.path, PATH_CAP);
        if (n < 3) return null;
        const r = new Int32Array(w.memory.buffer, this.buf.path, n);
        return r[2] === 0 ? null : {serial: r[0], at: r[1], tiles: r.slice(3, 3 + 2 * r[2])};
    }

    /** Whether bot `b`'s last step left a plan under way, which its next steps go on with (ffi.rs walk_bot_pending). */
    pending(b: number): boolean {
        return this.wasm.walk_bot_pending(b) !== 0;
    }

    /**
     * What bot `b`'s last no route lacks, where a gate decided it: what account `a` fails of the gate of the way it
     * names (ffi.rs walk_bot_lacking), the one the hosted cut assumed open or else its own, read out, "Front door
     * key"; the way's name where it has none or the gate reads a fact past the file's. Null for none.
     */
    lacking(b: number, a: Account, realm: Realm): string | null {
        const t = this.wasm.walk_bot_lacking(b);
        if (t < 0) return null;
        const way = this.transports.at(t);
        const name = way?.name ?? `transport ${String(t)}`;
        const gate = way?.assumed ?? way?.gate;
        if (gate === undefined) return name;
        const facts = this.facts.map((f) => ({...f, kindName: f.kind}));
        return lacked(gateTree(gate), this.truths(a), facts, realm) ?? name;
    }

    /**
     * Whether an NPC of a def blocks a bot of base levels `base` (Attack, Defense, Strength, Hits, Ranged, Prayer and
     * Magic) on a world of `npcs`: the walker's own rule (live::Npcs::blocks) at its combat level.
     */
    blocks(npcs: WalkNpcs, base: readonly number[]): (id: number) => boolean {
        const w = this.wasm;
        const n = this.npcFacts(npcs);
        if (this.buf.base === 0) this.buf.base = w.walk_alloc(COMBAT_SKILLS * 4);
        const levels = new Uint32Array(w.memory.buffer, this.buf.base, COMBAT_SKILLS);
        for (let i = 0; i < COMBAT_SKILLS; i++) levels[i] = Math.max(0, Math.min(255, base[i] ?? 0));
        const level = w.walk_combat_level(this.buf.base);
        return (id) => w.walk_npc_blocks(n, id, level) !== 0;
    }

    /** The NPC facts of a world's `npcs`, made once for each. */
    private npcFacts(npcs: WalkNpcs): number {
        const key = JSON.stringify(npcs);
        let n = this.npcs.get(key);
        if (n === undefined) {
            const w = this.wasm;
            const facts = npcs.npcs.map((f) =>
                f === null
                    ? 0
                    : (NPC_KNOWN |
                          (f[0] ? NPC_ATTACKABLE : 0) |
                          (f[1] ? NPC_AGGRESSIVE : 0) |
                          (Math.min(0xffff, Math.max(0, f[2])) << 16)) >>>
                      0,
            );
            const at = w.walk_alloc(Math.max(1, facts.length) * 4);
            new Uint32Array(w.memory.buffer, at, facts.length).set(facts);
            n = w.walk_npcs(at, facts.length, npcs.blocking);
            if (n === 0) throw new Error(`the walker panicked: ${this.panic()}`);
            this.npcs.set(key, n);
        }
        return n;
    }

    /** The view's bytes in the walker's memory, its buffer grown to hold them. */
    private viewAt(view: Uint8Array): number {
        const w = this.wasm;
        if (view.length > this.buf.viewCap) {
            this.buf.viewCap = Math.max(view.length, 2 * this.buf.viewCap, 4096);
            this.buf.view = w.walk_alloc(this.buf.viewCap);
        }
        new Uint8Array(w.memory.buffer, this.buf.view, view.length).set(view);
        return this.buf.view;
    }

    private refusal(): string {
        const w = this.wasm;
        const len = Math.min(PANIC_BYTES, w.walk_last_refusal(this.buf.panic, PANIC_BYTES));
        return new TextDecoder().decode(new Uint8Array(w.memory.buffer, this.buf.panic, len));
    }

    /**
     * Bot `b`'s commands this tick from its view's bytes (stepView.ts) (ffi.rs walk_step): toward `goal`'s tile, or
     * taking its action (`Engage`, the walker's engage). The account decides the transports, as `plan`.
     */
    step(
        b: number,
        account: Account,
        view: Uint8Array,
        npcs: WalkNpcs,
        goal: {tile: Tile} | {engage: Engage},
    ): StepCommand[] {
        const world = this.built();
        const w = this.wasm;
        const profile = this.profile(account);
        const n = this.npcFacts(npcs);
        const at = this.viewAt(view);
        const {step: out, goal: goalAt, target} = this.buf;
        let goals = 0;
        let targets = 0;
        if ("tile" in goal) {
            new Uint32Array(w.memory.buffer, goalAt, 2).set([goal.tile.x, goal.tile.y]);
            goals = 1;
        } else {
            new Uint32Array(w.memory.buffer, target, TARGET_INTS).set(targetInts(goal.engage));
            targets = TARGET_INTS;
        }
        const k = guarded(w, this.buf.panic, () =>
            w.walk_step(
                world,
                this.searcher,
                this.local,
                b,
                profile.p,
                profile.id,
                this.doors,
                n,
                at,
                view.length,
                goalAt,
                goals,
                target,
                targets,
                out,
                STEP_CAP,
            ),
        );
        if (k === -1) throw new Error(`the walker refused the step: ${this.refusal()}`);
        if (k === -3) throw new Error(`the walker panicked: ${this.panic()}`);
        if (k === -4) return [{k: "noRoute"}];
        if (k < 0) throw new Error(`walk_step answered ${String(k)}`);
        const r = new Int32Array(w.memory.buffer, out, k);
        const commands: StepCommand[] = [];
        let i = 1;
        for (let c = 0; c < r[0]; c++) {
            const kind = r[i++];
            switch (kind) {
                case STEP_WALK: {
                    const tiles: Tile[] = [];
                    const count = r[i++];
                    for (let t = 0; t < count; t++, i += 2) tiles.push({x: r[i], y: r[i + 1]});
                    commands.push({k: "walk", tiles});
                    break;
                }
                case STEP_CLICK: {
                    const [click, x, y, dir] = r.subarray(i, i + 4);
                    i += 4;
                    if (click === CLICK_WALL) commands.push({k: "click", door: {kind: "wall", x, y, dir}});
                    else if (click === CLICK_SCENERY) commands.push({k: "click", door: {kind: "scenery", x, y}});
                    else throw new Error(`walk_step's click of kind ${String(click)}`);
                    break;
                }
                case STEP_FIRE:
                    commands.push({k: "fire"});
                    break;
                case STEP_TAKE:
                    commands.push({k: "take", transport: this.transports[r[i]], landing: {x: r[i + 1], y: r[i + 2]}});
                    i += 3;
                    break;
                case STEP_CROSS:
                    commands.push({k: "cross", act: crossAct(r[i], r[i + 1], r[i + 2], r[i + 3], r[i + 4])});
                    i += 5;
                    break;
                case STEP_STUCK: {
                    const why = WHY.at(r[i + 1]);
                    if (!why) throw new Error(`walk_step's crossing stuck for a reason of ${String(r[i + 1])}`);
                    commands.push({k: "stuck", transport: this.transports[r[i]], why});
                    i += 2;
                    break;
                }
                case STEP_BANK:
                    throw new Error("a bank stop: the lab plans none");
                case STEP_NPC_BLOCKING:
                    commands.push({k: "npcBlocking", npc: r[i], id: r[i + 1]});
                    i += 2;
                    break;
                case STEP_WAIT:
                    commands.push({k: "wait"});
                    break;
                case STEP_ARRIVED:
                    commands.push({k: "arrived"});
                    break;
                case STEP_NO_ROUTE:
                    commands.push({k: "noRoute"});
                    break;
                default:
                    throw new Error(`walk_step's command of kind ${String(kind)}`);
            }
        }
        return commands;
    }

    /**
     * Of `targets` (`NEAREST_TARGETS` at most), the one a bot that the view's bytes show reaches soonest by walking,
     * within `radius` steps, preferring the one at index `prefer` (-1 for none) among those as near (ffi.rs
     * walk_nearest_engaged): its index, its steps and a shortest walk to it, x and y a pair each, the bot's tile first;
     * null for none. With the work the search took, in the walker's units (walk_local_work).
     */
    nearest(
        view: Uint8Array,
        npcs: WalkNpcs,
        targets: readonly Engage[],
        radius: number,
        prefer: number,
    ): {found: {target: number; steps: number; walk: Int32Array} | null; work: number} {
        if (targets.length > NEAREST_TARGETS) throw new Error(`${String(targets.length)} targets to one search`);
        const world = this.built();
        const w = this.wasm;
        const n = this.npcFacts(npcs);
        const at = this.viewAt(view);
        const ints = new Uint32Array(w.memory.buffer, this.buf.targets, targets.length * TARGET_INTS);
        targets.forEach((e, i) => {
            ints.set(targetInts(e), i * TARGET_INTS);
        });
        const before = this.work();
        for (;;) {
            if (this.buf.nearestCap === 0) {
                this.buf.nearestCap = 3 + 2 * (radius + 1);
                this.buf.nearest = w.walk_alloc(this.buf.nearestCap * 4);
            }
            const {nearest: out, nearestCap: cap} = this.buf;
            const k = guarded(w, this.buf.panic, () =>
                w.walk_nearest_engaged(
                    world,
                    this.local,
                    n,
                    at,
                    view.length,
                    this.buf.targets,
                    targets.length,
                    radius,
                    prefer,
                    out,
                    cap,
                ),
            );
            if (k === -2) {
                this.buf.nearestCap = 2 * cap;
                this.buf.nearest = w.walk_alloc(this.buf.nearestCap * 4);
                continue;
            }
            if (k === -1) throw new Error(`the walker refused the search: ${this.refusal()}`);
            if (k === -3) throw new WalkerPanic(`the walker panicked: ${this.panic()}`);
            if (k < 0) throw new Error(`walk_nearest_engaged answered ${String(k)}`);
            const work = this.work() - before;
            if (k === 0) return {found: null, work};
            const r = new Int32Array(w.memory.buffer, out, k);
            return {found: {steps: r[0], target: r[1], walk: r.slice(3, 3 + 2 * r[2])}, work};
        }
    }

    /** The work of the walker's searches so far, in its units (ffi.rs walk_local_work): what a call took is the difference. */
    work(): number {
        this.built();
        return Number(this.wasm.walk_local_work(this.local));
    }

    /**
     * How many steps the bot the view's bytes show walks on the static map to the tile, or to a tile beside it where no
     * step ends on it, within `radius` (ffi.rs walk_reachable); null where it reaches neither. With the work the search
     * took.
     */
    reachable(
        view: Uint8Array,
        npcs: WalkNpcs,
        x: number,
        y: number,
        radius: number,
    ): {steps: number | null; work: number} {
        const world = this.built();
        const w = this.wasm;
        const n = this.npcFacts(npcs);
        const at = this.viewAt(view);
        const before = this.work();
        const k = guarded(w, this.buf.panic, () =>
            w.walk_reachable(world, this.local, n, at, view.length, x, y, radius),
        );
        if (k === -2) throw new Error(`the walker refused the view: ${this.refusal()}`);
        if (k === -3) throw new WalkerPanic(`the walker panicked: ${this.panic()}`);
        if (k < -1) throw new Error(`walk_reachable answered ${String(k)}`);
        return {steps: k < 0 ? null : k, work: this.work() - before};
    }

    /** The bytes the walker reads `view` as, written back (ffi.rs walk_view_echo); why it refuses them. */
    echo(view: Uint8Array): Uint8Array | string {
        this.built();
        const w = this.wasm;
        const at = this.viewAt(view);
        const out = w.walk_alloc(view.length);
        const n = w.walk_view_echo(at, view.length, out, view.length);
        if (n === -1) return this.refusal();
        if (n < 0) throw new Error(`walk_view_echo answered ${String(n)}`);
        return new Uint8Array(w.memory.buffer, out, n).slice();
    }
}

import type {Account, CharacterDetail} from "../api";
import {logWith, type NoteEntry, type NoteStatus, type Templates} from "./notes.ts";
import type {Sort, SortColumn} from "../logic";
import type {BotState, HostedBot, MemEdit, MemNode, ScriptFile, Step, StoreRef} from "./api";

/** The bots pages' rules, apart from their components: the list's rows, the watch's state, and the memory tree's edits. */

// ---- the list ----

/** A character of the user's and its hosted bot, if it has one: a row of the bots' list. */
export interface BotRow {
    key: string;
    name: string;
    realm: string;
    /** The world it is logged in on now; null for none. */
    online: number | null;
    bot: HostedBot | null;
}

/** Every character of the user's accounts, each with its bot. */
export function botRows(accounts: readonly Account[], bots: readonly HostedBot[]): BotRow[] {
    const byKey = new Map(bots.map((b) => [`${b.realm}\n${b.character.toLowerCase()}`, b]));
    return accounts.flatMap((a) =>
        a.characters.map((c) => ({
            key: `${c.realm}\n${a.name.toLowerCase()}`,
            name: a.name,
            realm: c.realm,
            online: c.online?.world ?? null,
            bot: byKey.get(`${c.realm}\n${a.name.toLowerCase()}`) ?? null,
        })),
    );
}

export type BotSort = "name" | "world" | "entry" | "state" | "status";

export const BOT_COLUMNS: SortColumn<BotSort>[] = [
    {key: "name", label: "Name"},
    {key: "world", label: "World", right: true},
    {key: "entry", label: "Script"},
    {key: "state", label: "State"},
    {key: "status", label: "Status"},
];

/**
 * The status a bot's row and page show: while it runs, the one its JVM sends live; else the one it stopped with, its
 * lines' parts given; null for none.
 */
export function statusShown(
    bot: Pick<HostedBot, "state" | "lastStatus"> | null,
    live: {status: NoteStatus | null; templates: Templates | null} | null | undefined,
): {status: NoteStatus; templates: Templates | null} | null {
    if (!bot) return null;
    if (bot.state === "running" || bot.state === "starting")
        return live?.status ? {status: live.status, templates: live.templates} : null;
    if (bot.lastStatus == null) return null;
    try {
        return {status: JSON.parse(bot.lastStatus) as NoteStatus, templates: null};
    } catch {
        return null;
    }
}

/** The list's first order: by name, so a row stays where it is while its bot starts, stops or faults. */
export const BOTS_FIRST: Sort<BotSort> = {by: "name", desc: false};

/** A state filter: a bot's state, or a character with no bot. */
export type StateFilter = BotState | "none" | "";

export interface BotFilter {
    q: string;
    realm: string;
    world: number | null;
    state: StateFilter;
    /** Each row's status's first line as text, by its key, for the sort by status. */
    statuses?: ReadonlyMap<string, string>;
}

/** The states in the list's order: what needs a look first. */
const STATE_ORDER: Record<BotState | "none", number> = {
    faulted: 0,
    running: 1,
    starting: 2,
    parked: 3,
    stopped: 4,
    none: 5,
};

export const stateOf = (r: BotRow): BotState | "none" => r.bot?.state ?? "none";

/** The rows a search and the filters leave, in `sort`'s order, a tie by name and realm. */
export function filterBots(all: readonly BotRow[], f: BotFilter, sort: Sort<BotSort>): BotRow[] {
    const needle = f.q.trim().toLowerCase();
    const out = all.filter(
        (r) =>
            (f.realm === "" || r.realm === f.realm) &&
            (f.world == null || r.bot?.world === f.world) &&
            (f.state === "" || stateOf(r) === f.state) &&
            (needle === "" ||
                r.name.toLowerCase().includes(needle) ||
                (r.bot?.entry.toLowerCase().includes(needle) ?? false)),
    );
    const name = (a: BotRow, b: BotRow) =>
        a.name.localeCompare(b.name, "en", {sensitivity: "base"}) || a.realm.localeCompare(b.realm);
    const has = (a: BotRow, b: BotRow) => Number(a.bot == null) - Number(b.bot == null);
    const by: Record<BotSort, (a: BotRow, b: BotRow) => number> = {
        name,
        world: (a, b) => (a.bot?.world ?? 0) - (b.bot?.world ?? 0),
        entry: (a, b) => (a.bot?.entry ?? "").localeCompare(b.bot?.entry ?? ""),
        state: (a, b) => STATE_ORDER[stateOf(a)] - STATE_ORDER[stateOf(b)],
        status: (a, b) => (f.statuses?.get(a.key) ?? "").localeCompare(f.statuses?.get(b.key) ?? ""),
    };
    const way = sort.desc ? -1 : 1;
    // A character with no bot stays last either way but by state, where it is a state of its own.
    return out.sort(
        (a, b) => (sort.by === "state" || sort.by === "name" ? 0 : has(a, b)) || way * by[sort.by](a, b) || name(a, b),
    );
}

/** The worlds the rows' bots are on, lowest first. */
export function botWorlds(rows: readonly BotRow[], realm: string): number[] {
    const out = new Set<number>();
    for (const r of rows) if (r.bot && (realm === "" || r.realm === realm)) out.add(r.bot.world);
    return [...out].sort((a, b) => a - b);
}

/** How many rows are in each state. */
export function stateCounts(rows: readonly BotRow[]): Record<BotState | "none", number> {
    const n = {faulted: 0, running: 0, starting: 0, parked: 0, stopped: 0, none: 0};
    for (const r of rows) n[stateOf(r)]++;
    return n;
}

export const STATE_LABEL: Record<BotState | "none", string> = {
    running: "Running",
    starting: "Starting",
    parked: "Parked",
    stopped: "Stopped",
    faulted: "Failed",
    none: "No script",
};

/**
 * What a bot's owner is told beside its state: why it is in it, none while it runs; else why their latest version of
 * its script does not run.
 */
export const reasonShown = (bot: Pick<HostedBot, "state" | "reason" | "updateError"> | null): string =>
    bot == null ? "" : bot.state !== "running" && bot.reason !== "" ? bot.reason : bot.updateError;

/** A script a bot may be assigned: one of the user's files, or one of the lab's examples. */
export interface ScriptChoice {
    path: string;
    example: boolean;
    /** Why a migration left it of an earlier bot API; "" for none. */
    stuck: string;
}

/** The scripts to pick from: the user's own first, by path, then the examples. */
export function scriptChoices(
    files: readonly ScriptFile[] | null,
    examples: readonly string[],
): {label: string; items: ScriptChoice[]}[] {
    return [
        {
            label: "Your scripts",
            items: entryFiles(files ?? []).map((f) => ({path: f.path, example: false, stuck: f.stuck})),
        },
        {label: "Examples", items: examples.map((path) => ({path, example: true, stuck: ""}))},
    ];
}

/** Where the lab opens the user's file at `path`. */
export const labHref = (path: string): string => `/lab/bots?script=${encodeURIComponent(path)}`;

/** A bot's page. */
/** The bots of a realm. */
export const botsHref = (realm: string): string => `/bots/${encodeURIComponent(realm)}`;

/** The realm the bots' list shows: the one asked for where it is one, else the first with a bot, else the first. */
export function shownRealm(
    realms: readonly {key: string}[],
    asked: string | null,
    bots: readonly Pick<HostedBot, "realm">[] | null,
): string | null {
    if (asked != null && realms.some((r) => r.key === asked)) return asked;
    return realms.find((r) => bots?.some((b) => b.realm === r.key))?.key ?? realms.at(0)?.key ?? null;
}

export const botHref = (realm: string, name: string): string =>
    `/bots/${encodeURIComponent(realm)}/${encodeURIComponent(name)}`;

/** A realm's memory page, a store opened. */
export function memoryHref(realm: string, store: StoreRef | null): string {
    const base = `/bots/memory/${encodeURIComponent(realm)}`;
    return store == null ? base : `${base}?store=${encodeURIComponent(storeParam(store))}`;
}

export function storeParam(s: StoreRef): string {
    return s.kind === "user" ? "user" : s.kind === "world" ? `world:${s.world}` : `bot:${s.character}`;
}

export function parseStoreParam(v: string | null): StoreRef | null {
    if (v == null) return null;
    if (v === "user") return {kind: "user"};
    const w = /^world:(\d+)$/.exec(v);
    if (w) return {kind: "world", world: Number(w[1])};
    if (v.startsWith("bot:") && v.length > 4) return {kind: "bot", character: v.slice(4)};
    return null;
}

export const sameStore = (a: StoreRef, b: StoreRef): boolean => storeParam(a) === storeParam(b);

/** The entry file a script is about: its file's listing; null for a path the user has no file at. */
export const fileOf = (files: readonly ScriptFile[] | undefined, path: string): ScriptFile | null =>
    files?.find((f) => f.path === path) ?? null;

/** The files an entry can be: the scripts, `.ts` but declarations, by path. */
export function entryFiles(files: readonly ScriptFile[]): ScriptFile[] {
    return files
        .filter((f) => f.path.endsWith(".ts") && !f.path.endsWith(".d.ts"))
        .sort((a, b) => a.path.localeCompare(b.path));
}

/** A compile error's place in its file's text: line and column, from 1, at UTF-16 offset `at`. */
export function lineCol(text: string, at: number): {line: number; col: number} {
    let line = 1;
    let start = 0;
    const end = Math.min(Math.max(at, 0), text.length);
    for (let i = 0; i < end; i++) {
        if (text.charCodeAt(i) === 10) {
            line++;
            start = i + 1;
        }
    }
    return {line, col: end - start + 1};
}

// ---- the watch ----

export interface BotLine {
    kind: "game" | "pm" | "pmSent" | "public";
    from: string;
    text: string;
}

export interface BotCpu {
    turn: "ran" | "satOut" | "late";
    taken: number;
    bucket: number;
}

/** What a page holds of a watched bot, from its `bot` events. */
export interface Watched {
    world: number | null;
    tick: number | null;
    state: BotState | null;
    why: string;
    cpu: BotCpu | null;
    lines: BotLine[];
    vars: Record<string, unknown> | null;
    /** Its notes: its status, null for none or not yet; its log; its program's templates, null until they came. */
    status: NoteStatus | null;
    log: NoteEntry[];
    templates: Templates | null;
    /** Why the watch was refused; null while it stands. */
    denied: string | null;
}

export const NOTHING_WATCHED: Watched = {
    world: null,
    tick: null,
    state: null,
    why: "",
    cpu: null,
    lines: [],
    vars: null,
    status: null,
    log: [],
    templates: null,
    denied: null,
};

/** The most chat lines a page keeps. */
export const LINES_KEPT = 200;

/** `w` with a `bot` event `d` taken in: a full one replaces what it holds, any other adds to it. */
export function watchEvent(w: Watched, d: unknown): Watched {
    if (d == null || typeof d !== "object") return w;
    const e = d as {
        world?: number;
        tick?: number;
        full?: boolean;
        state?: Watched["state"];
        why?: string;
        cpu?: BotCpu;
        lines?: BotLine[];
        vars?: Record<string, unknown>;
        status?: NoteStatus | null;
        log?: {whole: boolean; entries: NoteEntry[]};
        templates?: Templates;
        denied?: boolean;
    };
    if (e.denied === true) return {...w, denied: e.why ?? "refused"};
    const base = e.full === true ? {...NOTHING_WATCHED, vars: w.vars, status: w.status, templates: w.templates} : w;
    const lines = e.lines && e.lines.length > 0 ? [...base.lines, ...e.lines].slice(-LINES_KEPT) : base.lines;
    return {
        world: e.world ?? base.world,
        tick: e.tick ?? base.tick,
        state: e.state ?? base.state,
        why: e.state != null ? (e.why ?? "") : base.why,
        cpu: e.cpu ?? (e.state != null && e.state !== "running" ? null : base.cpu),
        lines,
        vars: e.vars ?? base.vars,
        status: e.status !== undefined ? e.status : base.status,
        log: e.log ? logWith(base.log, e.log.whole, e.log.entries) : base.log,
        templates: e.templates ?? base.templates,
        denied: null,
    };
}

/** A variable's `file#name` split: the name, and the file it is of. */
export function varName(key: string): {file: string; name: string} {
    const i = key.lastIndexOf("#");
    return i < 0 ? {file: "", name: key} : {file: key.slice(0, i), name: key.slice(i + 1)};
}

// ---- the memory tree ----

/** A node's place: the steps from the root, and how a row shows its label. */
export interface Place {
    at: Step[];
    label: string;
}

export const isScalar = (n: MemNode): boolean =>
    n.t === "undefined" || n.t === "null" || n.t === "bool" || n.t === "num" || n.t === "text" || n.t === "def";

export const isContainer = (n: MemNode): n is Extract<MemNode, {items: unknown}> =>
    n.t === "obj" || n.t === "list" || n.t === "set" || n.t === "map";

/** A scalar as a row shows it: a text quoted, a def as its kind and id. */
export function scalarText(n: MemNode): string {
    switch (n.t) {
        case "undefined":
            return "undefined";
        case "null":
            return "null";
        case "bool":
            return String(n.v);
        case "num":
            return typeof n.v === "number" ? formatNumber(n.v) : n.v;
        case "text":
            return JSON.stringify(n.v);
        case "def":
            return `${n.kind}(${n.id})`;
        default:
            return "";
    }
}

/** A number as a script writes it: whole numbers with no exponent below 1e21, else as JavaScript writes it. */
function formatNumber(v: number): string {
    return Object.is(v, -0) ? "-0" : String(v);
}

/** How many items a container holds. */
export const sizeOf = (n: MemNode): number => (isContainer(n) ? n.items.length : 0);

export const KIND_LABEL: Record<MemNode["t"], string> = {
    undefined: "undefined",
    null: "null",
    bool: "boolean",
    num: "number",
    text: "text",
    def: "def",
    obj: "object",
    list: "list",
    set: "Set",
    map: "Map",
    ref: "ref",
    deep: "deep",
};

/** The container nodes by id, as first met from the root: what a `ref` points at. */
export function nodesById(root: MemNode): Map<number, MemNode> {
    const out = new Map<number, MemNode>();
    const walk = (n: MemNode) => {
        if (!isContainer(n)) return;
        if (n.id != null) {
            if (out.has(n.id)) return;
            out.set(n.id, n);
        }
        if (n.t === "obj") for (const [, v] of n.items) walk(v);
        else if (n.t === "map")
            for (const [k, v] of n.items) {
                walk(k);
                walk(v);
            }
        else for (const v of n.items) walk(v);
    };
    walk(root);
    return out;
}

/** Container `parent`'s `i`th item: an object's or a Map's value, a list's item or a Set's member. */
export function childOf(parent: MemNode, i: number): MemNode {
    if (parent.t === "obj" || parent.t === "map") return parent.items[i][1];
    if (parent.t === "list" || parent.t === "set") return parent.items[i];
    throw new Error(`no items in ${parent.t}`);
}

/** The step from container `parent` to its `i`th item. */
export function stepTo(parent: MemNode, i: number): Step {
    if (parent.t === "obj") return {key: parent.items[i][0]};
    if (parent.t === "map") return {entry: parent.items[i][0]};
    if (parent.t === "set") return {entry: parent.items[i]};
    return {index: i};
}

/** A value typed in an editor, as its kind reads it: null for text that is not one of the kind. */
export function parseValue(kind: NewKind, text: string): MemNode | null {
    switch (kind) {
        case "text":
            return {t: "text", v: text};
        case "num": {
            const s = text.trim();
            if (s === "NaN" || s === "Infinity" || s === "-Infinity") return {t: "num", v: s};
            if (s === "" || !/^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(s)) return null;
            const v = Number(s);
            return Number.isFinite(v) ? {t: "num", v} : null;
        }
        case "bool":
            return text === "true" ? {t: "bool", v: true} : text === "false" ? {t: "bool", v: false} : null;
        case "null":
            return {t: "null"};
        case "undefined":
            return {t: "undefined"};
        case "obj":
            return {t: "obj", id: 0, items: []};
        case "list":
            return {t: "list", id: 0, items: []};
        case "map":
            return {t: "map", id: 0, items: []};
        case "set":
            return {t: "set", id: 0, items: []};
    }
}

/** The kinds a new value can be: scalars, and empty containers to fill after. */
export type NewKind = "text" | "num" | "bool" | "null" | "undefined" | "obj" | "list" | "map" | "set";

export const NEW_KINDS: {key: NewKind; label: string}[] = [
    {key: "text", label: "Text"},
    {key: "num", label: "Number"},
    {key: "bool", label: "Boolean"},
    {key: "null", label: "null"},
    {key: "undefined", label: "undefined"},
    {key: "obj", label: "Object"},
    {key: "list", label: "List"},
    {key: "map", label: "Map"},
    {key: "set", label: "Set"},
];

/** The kinds a Map's key or a Set's member can be: scalars alone. */
export const SCALAR_KINDS = NEW_KINDS.filter((k) => !["obj", "list", "map", "set"].includes(k.key));

/** A scalar's kind and text as its editor starts with them. */
export function editorOf(n: MemNode): {kind: NewKind; text: string} {
    switch (n.t) {
        case "text":
            return {kind: "text", text: n.v};
        case "num":
            return {kind: "num", text: typeof n.v === "number" ? formatNumber(n.v) : n.v};
        case "bool":
            return {kind: "bool", text: String(n.v)};
        case "null":
            return {kind: "null", text: ""};
        default:
            return {kind: "undefined", text: ""};
    }
}

/** A new value as an edit sends it: an empty container's id is none of the store's. */
function fresh(n: MemNode): MemNode {
    if (n.t === "obj") return {t: "obj", items: []};
    if (n.t === "list" || n.t === "set" || n.t === "map") return {t: n.t, items: []} as unknown as MemNode;
    return n;
}

export const setEdit = (at: Step[], value: MemNode): MemEdit => ({at, set: fresh(value)});
export const deleteEdit = (at: Step[]): MemEdit => ({at, delete: true});
export const addEdit = (at: Step[], value: MemNode): MemEdit => ({at, add: fresh(value)});
export const CLEAR: MemEdit = {clear: true};

/** A store's name as the memory page heads it. */
export function storeLabel(s: StoreRef): string {
    return s.kind === "user" ? "User" : s.kind === "world" ? `World ${s.world}` : s.character;
}

/** The script expression a store is, as a script reads it. */
export function storeExpr(s: StoreRef): string {
    return s.kind === "user" ? "bot.userMemory" : s.kind === "world" ? "bot.worldMemory" : "bot.memory";
}

/** How full a store is, a whole per cent of its cap, at most 100; 0 for no cap. */
export const fullness = (kept: number, cap: number): number =>
    cap <= 0 ? 0 : Math.min(100, Math.round((kept * 100) / cap));

// ---- the bot's page ----

/** The zoom the bot's map follows it at: close, as the staff character page's. */
export const FOLLOW_ZOOM = 40;

/**
 * Where the bot's map opens: where its world shows the character now, once its follow's records say; else, unless that
 * is still to come (`awaitingLive`), where it was saved; null until one is known.
 */
export function mapOpensAt(
    saved: {x: number; y: number} | null,
    live: LiveRecords | null,
    awaitingLive: boolean,
): {x: number; z: number} | null {
    if (live?.x != null && live.y != null) return {x: live.x, z: live.y + (live.floor ?? 0) * 944};
    return awaitingLive || saved == null ? null : {x: saved.x, z: saved.y};
}

/** The map's address following character `name` on `world`, its tag marked, over `at` while it is not yet shown. */
export function followAddress(world: number, name: string, at: {x: number; z: number} | null): URLSearchParams {
    const p = new URLSearchParams({world: String(world), player: name, follow: "1", mark: "1"});
    if (at) {
        p.set("x", String(at.x));
        p.set("z", String(at.z));
        p.set("zoom", String(FOLLOW_ZOOM));
    }
    return p;
}

/** A stack as a follow's records hold it. */
interface LiveStack {
    item: number;
    amount: number;
    noted?: boolean;
    worn?: boolean;
}

/** What a follow's records hold of a character that its panels show (staff/api.ts CharacterLive). */
export interface LiveRecords {
    world?: number;
    x?: number;
    y?: number;
    floor?: number;
    inventory?: LiveStack[] | null;
    bank?: LiveStack[] | null;
    skills?: {current: number; max: number; experience: number}[] | null;
    fatigue?: number | null;
    equipment?: {slot: number; item: number; amount: number; noted: boolean}[] | null;
    combat?: number;
}

/**
 * Each part a record's, made once for each version of it: the follow replaces a record only when it changes, so a
 * panel whose record is the same keeps the same part, and is not drawn again on each tick.
 */
function once<K extends object, V>(cache: WeakMap<K, V>, key: K, make: () => V): V {
    let v = cache.get(key);
    if (v === undefined) {
        v = make();
        cache.set(key, v);
    }
    return v;
}
type Stack = CharacterDetail["inventory"][number];
const STACKS = new WeakMap<readonly LiveStack[], Stack[]>();
const SKILLS = new WeakMap<object, {cur: number[]; max: number[]; xp: number[]}>();
const WORN = new WeakMap<object, WeakMap<readonly Stack[], Stack[]>>();
const stacksOf = (list: readonly LiveStack[]) =>
    once(STACKS, list, () =>
        list.map((s) => ({id: s.item, amount: s.amount, noted: s.noted === true, worn: s.worn === true})),
    );
const wornOf = (inventory: readonly Stack[]): Stack[] => inventory.filter((s) => s.worn);

/** A save's panels as its world shows them now: each record the follow holds in place of the save's. */
export function liveDetail(saved: CharacterDetail, live: LiveRecords | null): CharacterDetail {
    if (!live) return saved;
    const inventory = live.inventory ? stacksOf(live.inventory) : saved.inventory;
    const equipment = live.equipment;
    const worn = equipment
        ? once(
              once(WORN, equipment, () => new WeakMap()),
              inventory,
              () => [
                  ...equipment.map((e) => ({id: e.item, amount: e.amount, noted: e.noted, worn: true})),
                  ...wornOf(inventory),
              ],
          )
        : live.inventory
          ? once(
                once(WORN, live.inventory, () => new WeakMap()),
                inventory,
                () => wornOf(inventory),
            )
          : saved.worn;
    const skills = live.skills;
    const levels = skills
        ? once(SKILLS, skills, () => ({
              cur: skills.map((s) => s.current),
              max: skills.map((s) => s.max),
              xp: skills.map((s) => s.experience),
          }))
        : null;
    return {
        ...saved,
        skillCur: levels?.cur ?? saved.skillCur,
        skillMax: levels?.max ?? saved.skillMax,
        skillXp: levels?.xp ?? saved.skillXp,
        combatLevel: live.combat ?? saved.combatLevel,
        fatigue: live.fatigue ?? saved.fatigue,
        inventory,
        bank: live.bank ? stacksOf(live.bank) : saved.bank,
        worn,
        x: live.x ?? saved.x,
        y: live.y != null ? live.y + (live.floor ?? 0) * 944 : saved.y,
    };
}

// What a lab bot's script reads (`ClientView`), answered from its client: what the world's packets told it, the region
// and collision its client keeps, and the game's data (gamedata) for what no packet carries.
import type {Npc, Thing} from "../../../world/own/view.ts";
import type {ClientWorld} from "../../../world/play/clientWorld.ts";
import {shopPrice} from "../../../world/stock/shop.ts";
import {
    item as itemData,
    KIMCHI_SKILLS,
    npc as npcData,
    scenery as sceneryData,
    SKILLS,
    wall as wallData,
} from "../gamedata/index.ts";
import type {DefKind} from "../lang/api.ts";
import {NEAREST_STEPS, nearestUnits, routeStepUnits, SIGHT_TEST, VIEW_AT, VIEW_CELL, VIEW_ITEM} from "../lang/costs.ts";
import {COMBAT_STYLES} from "../lang/host.ts";
import {said, type Flight} from "../lang/machine.ts";
import {
    compare,
    type ClientView,
    type DefRef,
    type Fact,
    type Input,
    type InputVersion,
    type NumOp,
    type Ref,
    type ViewOperand,
    type ViewTest,
} from "../world.ts";
import {counted, digest, tracked} from "./inputs.ts";
import type {LabClient} from "./client.ts";
import type {Navigator, RouteView, Step} from "./route.ts";
import {
    FLAG_BANK,
    FLAG_DIALOG,
    FLAG_FIGHTING,
    FLAG_HIT,
    FLAG_MENU,
    ITEM_NOTED,
    ITEM_WORN,
    MOB_FIGHTING,
    MOB_SKULLED,
    NONE,
    NONE16,
    StepView,
} from "./stepView.ts";
import {NEAREST_TARGETS, type Account, type Engage, type StepDoors} from "./walker.ts";
import type {Meter} from "../lang/value.ts";
import {canBeSeen, seenBy, seenTile, SIGHT_BLOCK} from "./sight.ts";
import {inGrid, inMobView, Tables, type Read} from "./viewTables.ts";

/** The inventory's slots. */
export const INV_SIZE = 30;
/** A mob's sprite from which on it is fighting (the client's combat sprites, 8 and 9). */
const FIGHTING = 8;
/** The client's collision flags a tile nothing walks onto has: an object's, or the landscape's (CollisionFlag.java). */
const FULL_BLOCK = 16 | 32 | 64;

export const dist = (ax: number, ay: number, bx: number, by: number) => Math.max(Math.abs(ax - bx), Math.abs(ay - by));

/**
 * The script's handles on what it sees, kept for the session: a thing's ref is its number here, by what the client knows
 * it by: a tile and an id, an index.
 */
export class Refs {
    private readonly ids = new Map<string, number>();
    private readonly keys: string[] = [];

    of(key: string): number {
        let id = this.ids.get(key);
        if (id === undefined) {
            id = this.keys.length;
            this.keys.push(key);
            this.ids.set(key, id);
        }
        return id;
    }

    key(id: number): string | undefined {
        return this.keys.at(id);
    }
}

export const sceneryKey = (t: Thing) => `${t.x},${t.y}`;
export const wallKey = (t: Thing) => `${t.x},${t.y},${t.dir ?? 0}`;
export const groundKey = (t: Thing, n: number) => `${t.x},${t.y},${t.id},${n}`;

/** What the bot's own reads need of its session beyond the client: its fight and its walk, as the lab follows them. */
export interface Followed {
    /** The opponent's swings at the bot this fight. */
    rounds: number;
    /** The walk sent and not yet finished, where to. */
    walkingTo: {x: number; y: number} | null;
    /** The tick the bot's tile last changed, as its client saw it. */
    movedAt: number;
    /** What the bot last acted on: talked to, attacked, took, or clicked, used an item on or cast on; and the tick. */
    acted: Ref | null;
    actedAt: number;
    /** The last menu the bot answered, and the tick. */
    answered: {menu: readonly string[]; at: number} | null;
    /** The last walk it sent, its waypoints and the tick; and the tick it last sent an attack, -1 for never. */
    walkSent: {tick: number; tiles: readonly {x: number; y: number}[]} | null;
    attackSentAt: number;
    /** Its script's walk in flight: the walk last sent for it, nothing sent since (machine.ts `walkCut`). */
    flight: Flight | null;
    /** The tick the bot last took a step: moved a tile, as walking does. */
    steppedAt: number;
    /** Its routes (`bot.route`) and walks to what it acts on; why it has none, in a world without the walker. */
    routes: Navigator | string;
}

/** By bot, the view the walker reads of it (stepView.ts), and the tick it was written for. */
const stepViews = new WeakMap<Followed, {view: StepView; tick: number; bytes: Uint8Array}>();

/** A `nearest*` question: what kind of thing, of which ids, with which command, an NPC in a fight or not. */
interface Ask {
    kind: "scenery" | "wall" | "npc" | "player" | "ground";
    ids: number[];
    command?: string;
    fighting?: boolean;
    /** An NPC's server index among these (`nearestNpc`'s `index`). */
    index?: number[];
}

/**
 * A question's last answer, kept on the bot's session: its ref's key, null for none; the tiles of the walker's walk to
 * it (x * 65536 + y); and the sum of what it was found of (`Shown`).
 */
interface Answered {
    answer: string | null;
    walk: Set<number>;
    shown: string;
    /** The bot's tile as it was found, `x * 65536 + y`. */
    at: number;
    /** The tick it was last answered in: asked again in it, it is the answer, no search made. */
    tick: number;
}

/** A question's targets the view shows, as the walker takes them: their refs' keys and places in a tie; their sum. */
interface Shown {
    engages: Engage[];
    keys: string[];
    ties: number[][];
    sum: string;
    /** The tables' cells read for the targets, and the things in them. */
    cells: number;
    read: number;
}

/** The most tiles a scenery's footprint spans either way, of every def (nearest.test.ts checks). */
export const SCENERY_EXTENT = 6;

/**
 * How far from a scenery or ground item target the walker's goal tiles read the mask, in its anchor's tiles each way:
 * a scenery's footprint, or the tiles a take steps over round an item (act.rs `at_scenery`, `at_ground`, 2 each way),
 * and the locs that stamp onto them, whose footprint and the tile beside it reach `SCENERY_EXTENT` from their anchor.
 */
export const LOC_REACH = SCENERY_EXTENT + 2;

/** By bot, its `nearest*` questions' last answers, by question, the least recently asked first. */
const nearestAnswers = new WeakMap<Followed, Map<string, Answered>>();
/** The questions a bot keeps the last answers of. */
const ASKS_KEPT = 16;

/**
 * Whether the server shows a bot on (bx, by) the locs on (x, y): their 8-tile chunks within 2 of each other (the
 * walker's act.rs `in_live_chunks`, `view_distance: 2`).
 */
const inLiveChunks = inGrid;

/** A lone client's tables, of its own view, for one in no world's (`LabClient.tables`). */
const ownTables = new WeakMap<LabClient, {at: number; t: Tables}>();

/** The skills, Kimchi's among them, in the game's order: a skill's id is its index. */
const ALL_SKILLS: readonly string[] = [...SKILLS, ...KIMCHI_SKILLS];

/** The sleep screen's word the bot answers: the sandbox's words are not checked (UnpaintedSleepWords). */
const SLEEP_WORD = "sleep";

/** The ids of a def argument, one or many, of the kind. */
function idsOf(a: unknown, kind: DefKind): number[] {
    const one = (x: unknown) =>
        typeof x === "object" && x !== null && "def" in x && "id" in x && x.def === kind ? Number(x.id) : -1;
    return (Array.isArray(a) ? a.map(one) : [one(a)]).filter((id) => id >= 0);
}

/** What the bot's route reads of it this tick (route.ts), the bot logged in. */
export function routeViewOf(c: LabClient, refs: Refs, followed: Followed): RouteView {
    const v = c.view;
    if (v === null) throw new Error(`${c.name} is not logged in`);
    const realm = c.realm;
    const me = v.self;
    const client = v.client;
    const ref = (kind: Ref["kind"], id: number): Ref => ({kind, id});
    const fighting = (sprite: number) => sprite >= FIGHTING;
    const inv = client.inventory;
    const worn = [...client.equipment.values()];
    const tab = c.flags.equipmentTab;
    /** The NPC on the bot's tile in its fight. */
    const opponent = () =>
        fighting(me.sprite) ? v.npcs.find((n) => n.x === me.x && n.y === me.y && fighting(n.sprite)) : undefined;
    /** What the walker reads of the bot this tick, as headless-bot-java's hosted bots fill it (StepShadow.fill). */
    const seen = (): Uint8Array => {
        let kept = stepViews.get(followed);
        if (kept?.tick === c.tick) return kept.bytes;
        const sv = (kept?.view ?? new StepView()).clear();
        const self = me;
        const fight = fighting(self.sprite);
        const hit = v.playerMarks.get(self.index)?.damage;
        sv.tick(c.tick)
            .at(self.x, self.y)
            .flags(
                (fight ? FLAG_FIGHTING : 0) |
                    (client.menu && !c.conversation.cancelled ? FLAG_MENU : 0) |
                    (c.conversation.inDialog(c.tick) ? FLAG_DIALOG : 0) |
                    (client.bank.open ? FLAG_BANK : 0) |
                    (hit?.tick === v.tick ? FLAG_HIT : 0),
            );
        const foe = opponent();
        // The lab's client reads no sound, so no retreat (the server's "retreat" sound) is known.
        sv.fight(
            fight ? Math.min(255, followed.rounds) : 0,
            foe ? foe.index : NONE16,
            followed.attackSentAt < 0 ? NONE : followed.attackSentAt,
            followed.walkSent?.tick ?? NONE,
            NONE,
        );
        const sent = followed.walkSent?.tiles ?? [];
        const end = sent.at(-1);
        sv.walk(sent.length, end?.x ?? 0, end?.y ?? 0);
        const stats = client.stats;
        if (stats) stats.current.forEach((cur, i) => sv.skill(Math.min(255, cur), Math.min(255, stats.base[i] ?? cur)));
        for (const i of inv) sv.item(i.id, i.amount, (i.wielded ? ITEM_WORN : 0) | (i.noted ? ITEM_NOTED : 0));
        if (tab) for (const [slot, i] of client.equipment) sv.worn(slot, i.id, i.amount);
        if (c.bankSeen !== null) {
            sv.bankSeen();
            for (const [id, amount] of c.bankSeen) sv.banked(id, amount);
        }
        for (const n of v.npcs) sv.npc(n.index, n.id, n.x, n.y, fighting(n.sprite) ? MOB_FIGHTING : 0);
        for (const p of v.players) {
            if (p.index === self.index) continue;
            const look = v.lookOf(p.index);
            sv.player(p.index, p.x, p.y, (fighting(p.sprite) ? MOB_FIGHTING : 0) | (look?.skulled ? MOB_SKULLED : 0));
        }
        for (const b of v.boundaries.values()) sv.boundary(b.x, b.y, b.dir ?? 0, b.id);
        for (const t of v.scenery.values()) sv.scenery(t.x, t.y, t.id, t.dir ?? 0);
        for (const g of v.items) sv.ground(g.x, g.y, g.id);
        const talk = c.conversation;
        if (!talk.cancelled) for (const o of client.menu ?? []) sv.option(o);
        sv.dialog(
            talk.menuNpc < 0 ? NONE16 : talk.menuNpc,
            talk.menuOrdinal,
            talk.talking < 0 ? NONE16 : talk.talking,
            Number.isFinite(talk.at) ? talk.at : NONE,
        );
        for (const h of c.heardNow) sv.line(h.from === null ? 0 : 1, h.text);
        sv.lastLine(c.lastHeardAt < 0 ? NONE : c.lastHeardAt);
        sv.lastServerLine(c.heard.at(-1)?.tick ?? NONE);
        kept = {view: sv, tick: c.tick, bytes: sv.bytes()};
        stepViews.set(followed, kept);
        return kept.bytes;
    };
    return {
        realm,
        tick: c.tick,
        self: {x: me.x, y: me.y},
        view: v,
        menu: client.menu,
        followed,
        tickMs: c.traits.tickMs,
        flight: followed.flight,
        walking: followed.steppedAt === c.tick,
        fighting: fighting(me.sprite),
        ahead: (doors: StepDoors, blocks: (base: readonly number[]) => (id: number) => boolean) => {
            const walls = new Set(doors.walls);
            const gates = new Map(doors.gates.map((g) => [g.id, Math.max(1, g.w, g.h)]));
            const shut: number[] = [];
            for (const b of v.boundaries.values()) if (walls.has(b.id)) shut.push(b.x, b.y, 1, 1);
            for (const t of v.scenery.values()) {
                const size = gates.get(t.id);
                if (size !== undefined) shut.push(t.x, t.y, size, size);
            }
            const stats = client.stats;
            let blocking: ((id: number) => boolean) | null = null;
            const bodies: number[] = [];
            for (const n of v.npcs) {
                blocking ??= blocks(stats ? stats.current.map((cur, i) => stats.base[i] ?? cur) : []);
                if (blocking(n.id)) bodies.push(n.x, n.y);
            }
            return {doors: Int32Array.from(shut), bodies: Int32Array.from(bodies)};
        },
        seen,
        npcs: c.traits.walk,
        account: (): Account => {
            const carried = new Map<number, number>();
            const notes = new Map<number, number>();
            for (const i of inv) {
                const into = i.noted ? notes : carried;
                into.set(i.id, (into.get(i.id) ?? 0) + i.amount);
            }
            for (const i of worn) carried.set(i.id, (carried.get(i.id) ?? 0) + i.amount);
            const quests = new Map<number, number>();
            for (const q of client.quests ?? []) quests.set(q.id, q.complete ? -1 : (q.stage ?? 0));
            return {
                carried,
                notes,
                packed: new Set(inv.map((i) => i.id)),
                freeSlots: INV_SIZE - inv.length,
                combat: v.selfLook?.combat ?? 0,
                current: client.stats?.current ?? [],
                base: client.stats?.base ?? [],
                quests,
                banked: c.bankSeen ?? new Map(),
                // The lab tracks no player-cache value: a charge's item holds all its charges (Charge.held).
                cache: new Map(),
                questPoints: client.questPoints ?? 0,
                stackable: (id) => itemData(id, realm).stackable,
            };
        },
        command: (kind, id, n) => {
            if (kind === "item") return itemData(id, realm).commands[n - 1] ?? "";
            const d =
                kind === "scenery"
                    ? sceneryData(id, realm)
                    : kind === "wall"
                      ? wallData(id, realm)
                      : npcData(id, realm);
            return n === 2 ? d.command2 : d.command1;
        },
        ref: {
            scenery: (x, y) => ref("scenery", refs.of(`s${String(x)},${String(y)}`)),
            wall: (x, y, dir) => ref("wall", refs.of(`w${String(x)},${String(y)},${String(dir)}`)),
            npc: (index) => ref("npc", refs.of(`n${String(index)}`)),
            slot: (slot) => ref("slot", slot),
            worn: (slot) => ref("worn", slot),
        },
    };
}

/** The longest text asked of `heardAt` that is an input of its own. */
const TEXT_MOST = 128;

/** The most ids an input of the things of some ids is told by: a version is told in steps bounded by it. */
const IDS_MOST = 32;

/** What the view holds of a kind of thing a script has a handle on, by the handle's kind: a fact of one reads that one. */
const ONE: Partial<Record<Ref["kind"], string[]>> = {
    npc: ["v.npcs", "v.npcMarks"],
    player: ["v.players", "v.looks"],
    scenery: ["v.scenery"],
    wall: ["v.boundaries"],
};

/** A world's collision flags' version: their digest, taken again only once something that can change them has. */
const flagsTold = new WeakMap<ClientWorld, {layout: number; base: number; version: InputVersion}>();
function flagsVersion(w: ClientWorld): InputVersion {
    const base = w.midRegionBaseX * 65536 + w.midRegionBaseZ;
    const told = flagsTold.get(w);
    if (told?.layout === w.layoutChanges && told.base === base) return told.version;
    const version = digest(w.flags);
    flagsTold.set(w, {layout: w.layoutChanges, base, version});
    return version;
}

/** A view's, or a world's, number among those a session has had: a count kept in one is of that one's changes. */
const serials = new WeakMap<object, number>();
let lastSerial = 0;
function serial(of: object): number {
    let n = serials.get(of);
    if (n === undefined) {
        n = ++lastSerial;
        serials.set(of, n);
    }
    return n;
}

/**
 * The input a property of the client's stands for, where it is not the property itself: the count kept of its changes,
 * the tick for what every tick changes, and one input for the world's collision, and for what is the same all session.
 */
const ALIASES: Record<string, string> = {
    "v.scenery": "v.things",
    "v.boundaries": "v.things",
    "v.sceneryOn": "v.things",
    "v.thingsChanged": "v.things",
    "w.flags": "w",
    "w.worldDrawn": "w",
    "w.midRegionBaseX": "w",
    "w.midRegionBaseZ": "w",
    "w.playerLocalX": "w",
    "w.playerLocalZ": "w",
    "w.layoutChanges": "w",
    "c.tick": "now",
    "followed.routes": "now",
    "c.traits": "static",
    "c.flags": "static",
    "c.realm": "static",
    "c.name": "static",
};

/** The client's view of the world, for a script. */
export function clientView(lab: LabClient, refs: Refs, followed: Followed): ClientView {
    const c0 = lab;
    const view = c0.view;
    const world = c0.world;
    if (view === null || world === null) throw new Error(`${c0.name} is not logged in`);
    const realm = c0.realm;
    // What an answer reads of the client is known by its going through these (inputs.ts `tracked`), while an answer
    // that is no bounded fact of its own is being made.
    let note: ((name: string, input: Input, version: InputVersion) => void) | null = null;
    let tracking = 0;
    /** The NPC or the player the answer under way is a fact of: what it reads of the characters in view is that one. */
    let one: {kind: Ref["kind"]; of: string} | null = null;
    const noted = (input: string): void => {
        let name = ALIASES[input] ?? input;
        if (one !== null && ONE[one.kind]?.includes(input)) name = `${one.kind}:${one.of}`;
        note?.(`r${name}`, {raw: name}, rawVersion(name));
    };
    const tracks = () => tracking > 0 && note !== null;
    const raw = {v: view, w: world, me: view.self, client: view.client, c: lab, followed};
    const v = tracked(raw.v, "v", tracks, noted);
    const w = tracked(raw.w, "w", tracks, noted);
    const me = tracked(raw.me, "me", tracks, noted);
    const client = tracked(raw.client, "client", tracks, noted);
    const c = tracked(raw.c, "c", tracks, noted);
    const follow = tracked(raw.followed, "followed", tracks, noted);
    /** A raw input's version: a count the client keeps of its changes where it keeps one, else its digest. */
    /** An answer under way reads from the input named. */
    const reads = (name: string): void => {
        if (tracks()) noted(name);
    };
    /**
     * An answer under way reads, of a kind of thing in view, those of the ids `want` alone: so noted when they are
     * few, and the caller is then to read them past the tracked view. With more the kind is read whole, as tracked.
     */
    const readsOf = (kind: "npcs" | "items" | "sceneries" | "walls", want: number[]): boolean => {
        if (want.length > IDS_MOST) return false;
        reads(`${kind}:${want.join(",")}`);
        return true;
    };
    // What the client holds stays as it is while this view is read: a version is told once.
    const versions = new Map<string, InputVersion>();
    const rawVersion = (name: string): InputVersion => {
        let version = versions.get(name);
        if (version === undefined) {
            version = versionOf(name);
            versions.set(name, version);
        }
        return version;
    };
    const each: {npcs?: InputVersion[]; items?: InputVersion[]} = {};
    const versionOf = (name: string): InputVersion => {
        switch (name) {
            case "now":
                return counted(raw.c.tick);
            case "v.things":
                return digest([serial(raw.v), raw.v.thingsChanged]);
            // What `flags` is made from, and where the bot stands in it (KeptNearest's).
            case "w":
                return digest([
                    flagsVersion(raw.w),
                    raw.w.midRegionBaseX,
                    raw.w.midRegionBaseZ,
                    raw.w.playerLocalX,
                    raw.w.playerLocalZ,
                    raw.w.worldDrawn(),
                ]);
            case "static":
                return counted(0);
            case "tile":
                return digest([raw.me.x, raw.me.y]);
            case "noRoute": {
                const routes = raw.followed.routes;
                if (typeof routes === "string") return digest(routes);
                return digest([serial(routes), routes.plansKey(routeView()), raw.me.x, raw.me.y]);
            }
        }
        const colon = name.indexOf(":");
        if (colon >= 0) {
            const of = name.slice(colon + 1);
            switch (name.slice(0, colon)) {
                // A `nearest*` question's answer, its targets read again, not searched.
                case "nearest": {
                    const e = nearestAnswers.get(raw.followed)?.get(name);
                    return e === undefined
                        ? digest(["gone", name])
                        : answeredVersion(e, shownOf(JSON.parse(of) as Ask));
                }
                // The stretch a tile's route holds (route.ts `stretchKey`).
                case "route": {
                    const routes = raw.followed.routes;
                    if (typeof routes === "string") return digest(routes);
                    const [x, y] = of.split(",").map(Number);
                    return digest([serial(routes), routes.stretchKey(routeView(), {x, y})]);
                }
                case "npc":
                    return digest([raw.v.npcs.find((n) => n.index === Number(of)), raw.v.npcMarks.get(Number(of))]);
                // A thing by its tile, a boundary by its side of it too: where the view keeps it.
                case "scenery": {
                    const [x, y] = of.split(",").map(Number);
                    return digest([serial(raw.v), raw.v.sceneryOn(x, y)]);
                }
                case "wall": {
                    const [x, y, dir] = of.split(",").map(Number);
                    return digest([serial(raw.v), raw.v.boundaries.get((x * 65536 + y) * 4 + dir)]);
                }
                // The things of some ids, by the view's counts of what changed of each.
                case "sceneries": {
                    const ids = of.split(",").map(Number);
                    return digest([serial(raw.v), ids.map((id) => raw.v.sceneryChanged.get(id) ?? 0)]);
                }
                case "walls": {
                    const ids = of.split(",").map(Number);
                    return digest([serial(raw.v), ids.map((id) => raw.v.boundariesChanged.get(id) ?? 0)]);
                }
                case "player":
                    return digest([raw.v.players.find((x) => x.index === Number(of)), raw.v.looks.get(Number(of))]);
                // Those of some ids, in the view's order: each one's digest taken once a tick, whoever asks.
                case "npcs": {
                    const ids = new Set(of.split(",").map(Number));
                    each.npcs ??= raw.v.npcs.map(digest);
                    return digest(raw.v.npcs.flatMap((n, i) => (ids.has(n.id) ? (each.npcs?.[i] ?? []) : [])));
                }
                case "items": {
                    const ids = new Set(of.split(",").map(Number));
                    each.items ??= raw.v.items.map(digest);
                    return digest(raw.v.items.flatMap((t, i) => (ids.has(t.id) ? (each.items?.[i] ?? []) : [])));
                }
            }
            throw new Error(`${name}: no input`);
        }
        const dot = name.indexOf(".");
        const x: unknown = (raw[name.slice(0, dot) as keyof typeof raw] as unknown as Record<string, unknown>)[
            name.slice(dot + 1)
        ];
        if (typeof x === "function") throw new Error(`${name} is a method: no input`);
        return digest(x);
    };
    const ref = (kind: Ref["kind"], id: number): Ref => ({kind, id});
    const def = (kind: DefKind, id: number): DefRef => ({def: kind, id});
    /** The command, when one is asked for, is among the def's. */
    const offers = (commands: readonly string[], command: unknown) =>
        command === undefined || (typeof command === "string" && commands.includes(command));
    const sceneryRef = (t: Thing) => ref("scenery", refs.of(`s${sceneryKey(t)}`));
    const wallRef = (t: Thing) => ref("wall", refs.of(`w${wallKey(t)}`));
    const npcRef = (n: Npc) => ref("npc", refs.of(`n${n.index}`));
    const playerRef = (index: number) => ref("player", refs.of(`p${index}`));
    /** The tables of what the bots of the bot's world see, this tick's (viewTables.ts). */
    const tables = (): Tables => {
        if (c0.tables !== null) return c0.tables.get();
        let own = ownTables.get(c0);
        if (own?.at !== c0.received) {
            own = {at: c0.received, t: new Tables([raw.v], realm)};
            ownTables.set(c0, own);
        }
        return own.t;
    };
    /** What a read of the tables' cells took, charged. */
    const readCells = <T>(r: Read<T>): T[] => {
        meter?.charge(r.cells * VIEW_CELL + r.read * VIEW_ITEM);
        return r.seen;
    };
    /** Ground items as refs, in their order: each with its place among the items alike on its tile before it. */
    const groundRefs = (items: readonly Thing[]): Ref[] => {
        const n = new Map<string, number>();
        return items.map((t) => {
            const k = `${t.x},${t.y},${t.id}`;
            const i = n.get(k) ?? 0;
            n.set(k, i + 1);
            return ref("ground", refs.of(`g${groundKey(t, i)}`));
        });
    };
    /** Ground items, each with its place among the same items on its tile. */
    const grounds = (want?: number[]) => {
        const n = new Map<string, number>();
        // Those of the ids wanted are read from the items of those ids alone: an item's ref counts the items like it.
        const few = want !== undefined && readsOf("items", want);
        return (few ? raw.v.items : v.items).map((t) => {
            const k = `${t.x},${t.y},${t.id}`;
            const i = n.get(k) ?? 0;
            n.set(k, i + 1);
            return {t, r: ref("ground", refs.of(`g${groundKey(t, i)}`))};
        });
    };

    /** What a ref is now, in view; null when it is not. */
    const locate = (r: Ref): {x: number; y: number; thing?: Thing; npc?: Npc; player?: number} | null => {
        const key = refs.key(r.id);
        if (key === undefined) return null;
        const rest = key.slice(1);
        switch (key[0]) {
            case "s": {
                const t = [...v.scenery.values()].find((x) => sceneryKey(x) === rest);
                return t ? {x: t.x, y: t.y, thing: t} : null;
            }
            case "w": {
                const t = [...v.boundaries.values()].find((x) => wallKey(x) === rest);
                return t ? {x: t.x, y: t.y, thing: t} : null;
            }
            case "n": {
                const n = v.npcs.find((x) => x.index === Number(rest));
                return n ? {x: n.x, y: n.y, npc: n} : null;
            }
            case "p": {
                const p = v.players.find((x) => x.index === Number(rest));
                return p ? {x: p.x, y: p.y, player: p.index} : null;
            }
            case "g": {
                const g = grounds().find((x) => x.r.id === r.id);
                return g ? {x: g.t.x, y: g.t.y, thing: g.t} : null;
            }
        }
        return null;
    };

    /** The tile's collision flags, 0 off the client's map. */
    const flagsAt = (x: number, y: number): number => {
        const lx = x - w.midRegionBaseX;
        const lz = y - w.midRegionBaseZ;
        if (lx < 0 || lz < 0 || lx >= 96 || lz >= 96) return 0;
        return w.flags[lx * 96 + lz];
    };
    const blocked = (x: number, y: number): boolean => (flagsAt(x, y) & FULL_BLOCK) !== 0;
    const sightBlocked = (x: number, y: number): boolean => (flagsAt(x, y) & SIGHT_BLOCK) !== 0;
    const sees = (fromX: number, fromY: number, toX: number, toY: number): boolean =>
        canBeSeen(sightBlocked, fromX, fromY, toX, toY);
    /** The run's meter, for what charges its own work. */
    let meter: Meter | null = null;
    /** The NPC an argument is a handle on, by its index; -1 for anything else. */
    const npcIndex = (x: unknown): number => {
        const r = typeof x === "object" && x !== null && "of" in x ? x.of : null;
        if (typeof r !== "object" || r === null || !("kind" in r) || r.kind !== "npc" || !("id" in r)) return -1;
        const key = refs.key(Number(r.id));
        return key?.[0] === "n" ? Number(key.slice(1)) : -1;
    };

    const fighting = (sprite: number) => sprite >= FIGHTING;
    // A world's equipment tab holds what is worn apart from the inventory; without one the inventory keeps it, marked worn.
    const tab = c0.flags.equipmentTab;
    /** How many of `items` are held: worn or not as `worn` says, either when undefined. */
    const count = (items: number[], worn: unknown) =>
        [
            ...client.inventory.filter((i) => worn === undefined || i.wielded === worn),
            ...(worn === false ? [] : client.equipment.values()),
        ]
            .filter((i) => items.includes(i.id))
            .reduce((n, i) => n + i.amount, 0);
    const shopItem = (items: number[]) =>
        client.shop.open ? client.shop.items.find((i) => items.includes(i.id)) : undefined;
    /** The NPC on the bot's tile in its fight. */
    const opponent = () =>
        fighting(me.sprite) ? v.npcs.find((n) => n.x === me.x && n.y === me.y && fighting(n.sprite)) : undefined;

    const playerOpponent = () =>
        fighting(me.sprite)
            ? v.players.find((x) => x.x === me.x && x.y === me.y && x.index !== me.index && fighting(x.sprite))
            : undefined;

    const navigator = (): Navigator => {
        // What its answer is read from is `bot.route`'s to say.
        const n = raw.followed.routes;
        if (typeof n === "string") throw new Error(`bot.route: ${n}`);
        return n;
    };
    const routeView = (): RouteView => routeViewOf(raw.c, refs, followed);
    /** The bot's session's last answers to `nearest*`, made on first use. */
    const answers = (): Map<string, Answered> => {
        let m = nearestAnswers.get(raw.followed);
        if (m === undefined) {
            m = new Map();
            nearestAnswers.set(raw.followed, m);
        }
        return m;
    };
    /**
     * The targets of `ask` the view shows the bot, as the walker takes them (step.rs `nearest_engaged`: a thing in the
     * live chunks, a mob within `MOB_VIEW`), each with its ref's key and its place in a tie; and a sum of all an
     * answer reads of them: their places, and what their goal tiles read beside the map. For scenery and ground items
     * that is the mask on and round them (act.rs `LiveMask`): the locs in view within `LOC_REACH` of one, and the bot's
     * chunk where one lies that near the live chunks' edge, past which the mask is the map's; for ground items also
     * an NPC on one's tile, which widens a take. Read past the tracked view: the answer is an input of its own.
     */
    const shownOf = (ask: Ask): Shown => {
        const vv = raw.v;
        const bx = raw.me.x;
        const by = raw.me.y;
        const live = (x: number, y: number) => inLiveChunks(bx, by, x, y);
        const engages: Engage[] = [];
        const keys: string[] = [];
        const ties: number[][] = [];
        const wanted = (id: number) => ask.ids.includes(id);
        const push = (engage: Engage, key: string, tie: number[]) => {
            engages.push(engage);
            keys.push(key);
            ties.push(tie);
        };
        const melee = {kind: "melee"} as const;
        // The targets come of the tables' cells round the bot, in their order (`Tables.listed`).
        const t0 = tables();
        let read: Read<unknown> = {seen: [], cells: 0, read: 0};
        const listed = <T>(r: Read<T>): T[] => {
            read = r;
            return r.seen;
        };
        switch (ask.kind) {
            case "scenery":
                for (const t of listed(t0.listed(t0.sceneryCells, false, raw.v, bx, by, (x) => x))) {
                    if (!wanted(t.id) || !offers(sceneryData(t.id, realm).commands, ask.command) || !live(t.x, t.y))
                        continue;
                    const dir = t.dir ?? 0;
                    const target = {kind: "scenery", x: t.x, y: t.y, id: t.id, dir} as const;
                    push({target, act: {kind: "object"}, breaksOff: false}, `s${sceneryKey(t)}`, [t.x, t.y, t.id, dir]);
                }
                break;
            case "wall":
                for (const t of listed(t0.listed(t0.wallCells, false, raw.v, bx, by, (x) => x))) {
                    if (!wanted(t.id) || !offers(wallData(t.id, realm).commands, ask.command) || !live(t.x, t.y))
                        continue;
                    const dir = t.dir ?? 0;
                    const target = {kind: "wall", x: t.x, y: t.y, id: t.id, dir} as const;
                    push({target, act: {kind: "object"}, breaksOff: false}, `w${wallKey(t)}`, [t.x, t.y, t.id, dir]);
                }
                break;
            case "npc":
                for (const n of listed(t0.listed(t0.npcCells, true, raw.v, bx, by, (x) => x))) {
                    if (
                        !wanted(n.id) ||
                        (ask.index !== undefined && !ask.index.includes(n.index)) ||
                        !offers(npcData(n.id, realm).commands, ask.command) ||
                        (ask.fighting !== undefined && fighting(n.sprite) !== ask.fighting) ||
                        !inMobView(bx, by, n.x, n.y)
                    )
                        continue;
                    const target = {kind: "npc", index: n.index} as const;
                    push({target, act: melee, breaksOff: false}, `n${String(n.index)}`, [n.x, n.y, n.index, 0]);
                }
                break;
            case "player":
                for (const {mob: p} of listed(t0.listed(t0.playerCells, true, raw.v, bx, by, (x) => x.mob))) {
                    if (p.index === raw.me.index || !inMobView(bx, by, p.x, p.y)) continue;
                    const target = {kind: "player", index: p.index} as const;
                    push({target, act: melee, breaksOff: false}, `p${String(p.index)}`, [p.x, p.y, p.index, 0]);
                }
                break;
            case "ground": {
                // Items alike on a tile are one target, the first of them its ref.
                const seen = new Set<string>();
                for (const t of listed(t0.listed(t0.groundCells, false, raw.v, bx, by, (x) => x))) {
                    const at = `${String(t.x)},${String(t.y)},${String(t.id)}`;
                    if (!wanted(t.id) || !live(t.x, t.y) || seen.has(at)) continue;
                    seen.add(at);
                    const target = {kind: "ground", x: t.x, y: t.y, id: t.id} as const;
                    push({target, act: {kind: "take"}, breaksOff: false}, `g${groundKey(t, 0)}`, [t.x, t.y, t.id, 0]);
                }
                break;
            }
        }
        const sum: unknown[] = [ask.kind, ties];
        if (engages.length > 0 && (ask.kind === "scenery" || ask.kind === "ground")) {
            const near = (x: number, y: number) =>
                ties.some((t) => Math.abs(t[0] - x) <= LOC_REACH && Math.abs(t[1] - y) <= LOC_REACH);
            const locs: string[] = [];
            for (const t of vv.scenery.values())
                if (near(t.x, t.y)) locs.push(`s${String(t.x)},${String(t.y)},${String(t.id)},${String(t.dir ?? 0)}`);
            for (const t of vv.boundaries.values())
                if (near(t.x, t.y)) locs.push(`b${String(t.x)},${String(t.y)},${String(t.id)},${String(t.dir ?? 0)}`);
            const edge = ties.some(
                (t) => !live(t[0] - LOC_REACH, t[1] - LOC_REACH) || !live(t[0] + LOC_REACH, t[1] + LOC_REACH),
            );
            sum.push(locs.sort(), edge ? [bx >> 3, by >> 3] : null);
        }
        if (engages.length > 0 && ask.kind === "ground") {
            const on = vv.npcs.filter((n) => ties.some((t) => t[0] === n.x && t[1] === n.y));
            sum.push(
                on.map((n) => [n.index, n.id]),
                on.length > 0 ? (vv.selfLook?.combat ?? 0) : null,
            );
        }
        return {engages, keys, ties, sum: digest(sum).join(","), cells: read.cells, read: read.read};
    };
    /**
     * What the answer `e` stands on, the view's targets now `now`: while they are as it was found of and the bot
     * stands on a tile of its walk, the walker finds it anew that many steps nearer and prefers it among those as near
     * (step.rs `NearestScratch::walk`), so its version stays; else the targets, and the bot's tile where any is shown.
     */
    const answeredVersion = (e: Answered, now: Shown): InputVersion => {
        const tile = raw.me.x * 65536 + raw.me.y;
        if (e.answer !== null && now.sum === e.shown && e.walk.has(tile)) return digest([1, e.shown, e.answer]);
        return digest([2, now.sum, now.engages.length > 0 ? tile : null]);
    };
    /**
     * `bot.nearest*`'s answer to `ask`: of the targets the view shows, the one the walker finds the fewest steps off
     * (walker.ts `nearest`), within `NEAREST_STEPS`; of those as near, the question's last answer, else what the bot
     * last acted on, else the least by tile. Past `NEAREST_TARGETS` targets, a search a `NEAREST_TARGETS` of them, the
     * nearest of their answers by the same rule. The search's work is charged (`nearestUnits`); the answer is an input
     * of its own (`answeredVersion`).
     */
    const nearest = (ask: Ask): Ref => {
        const n = raw.followed.routes;
        if (typeof n === "string") throw new Error(`bot.nearest: ${n}`);
        const name = `nearest:${JSON.stringify(ask)}`;
        const kept = answers();
        const last = kept.get(name);
        // Asked again in the tick: the view is as it was, and the answer the walker's preference among those as near,
        // so a search would find it again.
        if (last?.tick === raw.c.tick) {
            reads(name);
            return ref(ask.kind, last.answer === null ? -1 : refs.of(last.answer));
        }
        const shown = shownOf(ask);
        const {engages, keys, ties} = shown;
        meter?.charge(shown.cells * VIEW_CELL + shown.read * VIEW_ITEM);
        const tile = raw.me.x * 65536 + raw.me.y;
        // The targets as the last answer was found of, and the bot on its walk (or, none found, on the tile it was
        // asked on): a search would find it again (`answeredVersion`), so none is made.
        if (last?.shown === shown.sum && (last.answer !== null ? last.walk.has(tile) : last.at === tile)) {
            kept.delete(name);
            kept.set(name, {...last, tick: raw.c.tick});
            versions.delete(name);
            reads(name);
            return ref(ask.kind, last.answer === null ? -1 : refs.of(last.answer));
        }
        const acted = raw.followed.acted;
        const actedKey = acted?.kind === ask.kind ? refs.key(acted.id) : undefined;
        let prefer = last?.answer == null ? -1 : keys.indexOf(last.answer);
        if (prefer < 0 && actedKey !== undefined) prefer = keys.indexOf(actedKey);
        let best: {steps: number; k: number; walk: Int32Array} | null = null;
        if (engages.length > 0) {
            const r = routeView();
            const view = r.seen();
            let work = 0;
            const tie = (a: number, b: number) => {
                for (let i = 0; i < 4; i++) if (ties[a][i] !== ties[b][i]) return ties[a][i] - ties[b][i];
                return 0;
            };
            for (let base = 0; base < engages.length; base += NEAREST_TARGETS) {
                const chunk = engages.slice(base, base + NEAREST_TARGETS);
                const p = prefer >= base && prefer < base + chunk.length ? prefer - base : -1;
                const s = n.walker.nearest(view, r.npcs, chunk, NEAREST_STEPS, p);
                work += s.work;
                const f = s.found;
                if (f === null) continue;
                const k = base + f.target;
                if (
                    best === null ||
                    f.steps < best.steps ||
                    (f.steps === best.steps && best.k !== prefer && (k === prefer || tie(k, best.k) < 0))
                )
                    best = {steps: f.steps, k, walk: f.walk};
            }
            meter?.charge(nearestUnits(work));
        }
        const walk = new Set<number>();
        if (best) for (let i = 0; i + 1 < best.walk.length; i += 2) walk.add(best.walk[i] * 65536 + best.walk[i + 1]);
        const e: Answered = {answer: best ? keys[best.k] : null, walk, shown: shown.sum, at: tile, tick: raw.c.tick};
        kept.delete(name);
        kept.set(name, e);
        for (const old of kept.keys()) {
            if (kept.size <= ASKS_KEPT) break;
            kept.delete(old);
        }
        versions.delete(name);
        reads(name);
        return ref(ask.kind, best ? refs.of(keys[best.k]) : -1);
    };
    /** A step's ref, by the tile it heads for and the step: the same step the same ref. */
    const routeRef = (x: number, y: number, step: Step): Ref =>
        ref("route", refs.of(`r${JSON.stringify({x, y, step})}`));
    const routeFact = (r: Ref, name: string): Fact => {
        if (r.id < 0 && name === "present") return false;
        const key = refs.key(r.id);
        if (key?.[0] !== "r") throw new Error(`a route's ${name}`);
        const {x, y, step} = JSON.parse(key.slice(1)) as {x: number; y: number; step: Step};
        switch (name) {
            case "present":
                return true;
            case "kind":
                return step.kind;
            case "arrives": {
                // The same while the bot keeps pace with its stretch.
                reads("now");
                return {tick: c.tick + navigator().ticks(routeView(), {x, y})};
            }
            case "x":
            case "y":
                return step.kind === "walk" ? (step.tiles.at(-1)?.[name] ?? NaN) : NaN;
            case "tiles":
                return step.kind === "walk" ? step.tiles.map((t) => ref("tile", refs.of(`t${t.x},${t.y}`))) : [];
            case "door":
                return step.kind === "walk" && step.door ? step.door : ref("scenery", -1);
            case "target":
                return step.kind === "interact" ? step.target : ref("scenery", -1);
            case "command":
                return step.kind === "interact" || step.kind === "walk" || step.kind === "itemCommand"
                    ? step.command
                    : "";
            case "npc":
                return step.kind === "talk" || step.kind === "npcBlocking" ? step.npc : ref("npc", -1);
            case "def":
                return def("npc", step.kind === "npcBlocking" ? step.id : -1);
            case "item":
                return step.kind === "use" ||
                    step.kind === "equip" ||
                    step.kind === "unequip" ||
                    step.kind === "itemCommand"
                    ? step.item
                    : ref("slot", -1);
            case "on":
                if (step.kind === "use") return step.on;
                return step.kind === "cast" && step.on !== null ? step.on : ref("scenery", -1);
            case "option":
                return step.kind === "answer" ? step.option : NaN;
            case "spell":
                return {def: "spell", id: step.kind === "cast" ? step.spell : -1};
        }
        throw new Error(`a route's ${name}`);
    };

    const mine = (name: string, args: unknown[] | null): Fact => {
        const a = args ?? [];
        const stats = client.stats;
        const skill = ALL_SKILLS.indexOf(String(a[0]));
        switch (name) {
            case "realm":
                return realm;
            case "tickMs":
                return c.traits.tickMs;
            case "idleTimeOut":
                return c.traits.idleTimeOut;
            case "idleInFights":
                return c.traits.idleInFights;
            case "now":
                return {tick: c.tick};
            case "x":
                return me.x;
            case "y":
                return me.y;
            case "level":
                return stats && skill >= 0 ? stats.current[skill] : NaN;
            case "maxLevel":
                return stats && skill >= 0 ? stats.base[skill] : NaN;
            case "combatLevel":
                return v.selfLook?.combat ?? NaN;
            case "fatigue": {
                const f = client.sleep.open ? client.sleep.fatigue : client.fatigue;
                return f === null ? NaN : Math.trunc((f * 100) / 750);
            }
            case "sleeping":
                return client.sleep.open;
            case "sleepWord":
                return client.sleep.open ? SLEEP_WORD : "";
            case "inCombat":
                return fighting(me.sprite);
            case "opponent": {
                const n = opponent();
                return n ? npcRef(n) : ref("npc", -1);
            }
            case "playerOpponent": {
                const p = playerOpponent();
                return p ? playerRef(p.index) : ref("player", -1);
            }
            case "combatRounds":
                return fighting(me.sprite) ? follow.rounds : 0;
            case "combatStyle":
                return COMBAT_STYLES[client.combatStyle ?? 0];
            case "prayer": {
                const p = idsOf(a[0], "prayer").at(0);
                return p !== undefined && client.prayers?.[p] === true;
            }
            case "walking":
                return follow.walkingTo !== null;
            case "movedAt":
                return {tick: follow.movedAt};
            case "idleLogoutAt": {
                // Warned since it last moved: the game logs it out `idleTimeOut` ticks after the warning.
                const warned = raw.c.heardAt(IDLE_WARNING);
                return {tick: warned >= follow.movedAt ? warned + c.traits.idleTimeOut : NaN};
            }
            case "batching":
                return false;
            case "deaths":
                return client.deaths;
            case "messages":
                return c.heardNow.filter((h) => h.from === null).map((h) => h.text);
            case "heardAt":
                // Its own input (`BOUNDED`); read from the lines when its text is too long for one.
                reads("c.heard");
                return {tick: raw.c.heardAt(String(a[0]).toLowerCase())};
            case "inventory":
                return client.inventory.map((_, i) => ref("slot", i));
            case "freeSlots":
                return INV_SIZE - client.inventory.length;
            case "item": {
                // Its option as the compiler passes it: `worn`, undefined for any.
                const worn = a[1];
                const want = idsOf(a[0], "item");
                for (const id of want) {
                    const i = client.inventory.findIndex(
                        (x) => x.id === id && (worn === undefined || x.wielded === worn),
                    );
                    if (i >= 0) return ref("slot", i);
                }
                if (tab && worn !== false)
                    for (const id of want)
                        for (const [s, x] of [...client.equipment].sort(([p], [q]) => p - q))
                            if (x.id === id) return ref("worn", s);
                return ref("slot", -1);
            }
            case "count":
                // Its option as the compiler passes it: `worn`, undefined for any.
                return count(idsOf(a[0], "item"), a[1]);
            case "reachable": {
                // The walker's search on the static map: the bot's tile all it reads beside the tile asked.
                const n = raw.followed.routes;
                if (typeof n === "string") throw new Error(`bot.reachable: ${n}`);
                reads("tile");
                const r = routeView();
                const {steps, work} = n.walker.reachable(r.seen(), r.npcs, Number(a[0]), Number(a[1]), NEAREST_STEPS);
                meter?.charge(nearestUnits(work));
                return steps !== null;
            }
            case "blocked":
                return blocked(Number(a[0]), Number(a[1]));
            case "seenBy": {
                // `seenBy(x, y, …)` or `seenBy(tiles, …)`, the options from the third argument on, as the compiler
                // passes them: groups of three, `npcIds`, `npcs`, `range`, one group or many. A group's NPC either
                // filter names counts; with neither, any. An NPC watches from the largest range of the groups that
                // keep it.
                const groups: {ids: Set<number> | null; picked: Set<number> | null; range: number}[] = [];
                for (let g = 2; g === 2 || g < a.length; g += 3) {
                    groups.push({
                        ids: a[g] === undefined ? null : new Set(idsOf(a[g], "npc")),
                        picked:
                            a[g + 1] === undefined
                                ? null
                                : new Set(
                                      (Array.isArray(a[g + 1]) ? (a[g + 1] as unknown[]) : [a[g + 1]]).map(npcIndex),
                                  ),
                        range:
                            a[g + 2] === undefined
                                ? Infinity
                                : typeof a[g + 2] === "number"
                                  ? (a[g + 2] as number)
                                  : NaN,
                    });
                }
                reads("v.npcs");
                const inView = readCells(tables().listed(tables().npcCells, true, raw.v, me.x, me.y, (n) => n));
                const watchers: {x: number; y: number; range: number}[] = [];
                for (const n of inView) {
                    let range = NaN;
                    for (const g of groups) {
                        const keeps =
                            (g.ids === null && g.picked === null) ||
                            g.ids?.has(n.id) === true ||
                            g.picked?.has(n.index) === true;
                        if (keeps && !Number.isNaN(g.range) && !(g.range <= range)) range = g.range;
                    }
                    if (!Number.isNaN(range)) watchers.push({x: n.x, y: n.y, range});
                }
                const many = Array.isArray(a[0]);
                const tiles = many
                    ? (a[0] as unknown[]).map((t) => (Array.isArray(t) && t.length === 2 ? seenTile(t[0], t[1]) : null))
                    : [seenTile(a[0], a[1])];
                const r = seenBy(
                    sightBlocked,
                    watchers,
                    tiles,
                    inView.length * groups.length * SIGHT_TEST,
                    meter?.left() ?? Infinity,
                );
                meter?.charge(r.units);
                return many ? r.seen : (r.seen[0] ?? false);
            }
            case "route": {
                const x = Number(a[0]);
                const y = Number(a[1]);
                const r = navigator().route(routeView(), {x, y});
                // A step is the navigator's, stepped each tick it is asked: read from the tick itself. No route is
                // kept, and answered again with no step, while what the account's plans read and the bot's tile
                // stay (route.ts `route`).
                // A stretch held is answered again while the bot follows it (route.ts `stretchKey`): what that
                // stands on is as this answer left it.
                const held = `route:${String(x)},${String(y)}`;
                versions.delete(held);
                reads(r.step === null ? "noRoute" : r.held ? held : "now");
                if (r.stepped && !r.bought) meter?.charge(routeStepUnits(r.work));
                if (r.lacks !== null) said(`no route: lacks ${r.lacks}`);
                return r.step ? routeRef(x, y, r.step) : ref("route", -1);
            }
            case "worn":
                return tab
                    ? [...client.equipment.keys()].sort((p, q) => p - q).map((s) => ref("worn", s))
                    : client.inventory.flatMap((i, s) => (i.wielded ? [ref("slot", s)] : []));
            case "wearing": {
                const want = idsOf(a[0], "item");
                return (
                    client.inventory.some((i) => i.wielded && want.includes(i.id)) ||
                    [...client.equipment.values()].some((i) => want.includes(i.id))
                );
            }
            // Read of the tables, as the bot's client holds them: the inputs are the client's. Those of some defs are
            // the things read that are of them.
            case "scenery":
            case "walls":
            case "groundItems": {
                const kind = ({scenery: "scenery", walls: "wall", groundItems: "item"} as const)[name];
                const want = a[0] === undefined ? null : idsOf(a[0], kind);
                const of = (t: Thing) => want === null || want.includes(t.id);
                const t = tables();
                if (name === "scenery") {
                    reads("v.scenery");
                    return readCells(t.listed(t.sceneryCells, false, raw.v, me.x, me.y, (x) => x))
                        .filter(of)
                        .map(sceneryRef);
                }
                if (name === "walls") {
                    reads("v.boundaries");
                    return readCells(t.listed(t.wallCells, false, raw.v, me.x, me.y, (x) => x))
                        .filter(of)
                        .map(wallRef);
                }
                reads("v.items");
                return groundRefs(readCells(t.listed(t.groundCells, false, raw.v, me.x, me.y, (x) => x)).filter(of));
            }
            case "npcs": {
                reads("v.npcs");
                const t = tables();
                // A list of numbers is server indices, looked up in its order; else defs, or none for all.
                const given = a[0];
                if (Array.isArray(given) && given.some((k) => typeof k === "number")) {
                    return given.flatMap((k) => {
                        const n = typeof k === "number" ? t.npc(raw.v, k) : undefined;
                        return n !== undefined && inMobView(me.x, me.y, n.x, n.y) ? [npcRef(n)] : [];
                    });
                }
                const want = given === undefined ? null : idsOf(given, "npc");
                return readCells(t.listed(t.npcCells, true, raw.v, me.x, me.y, (n) => n))
                    .filter((n) => want === null || want.includes(n.id))
                    .map(npcRef);
            }
            case "players": {
                reads("v.players");
                const t = tables();
                const seen = (p: {mob: {index: number; x: number; y: number}}) =>
                    p.mob.index !== raw.me.index && inMobView(me.x, me.y, p.mob.x, p.mob.y);
                if (Array.isArray(a[0])) {
                    reads("v.looks");
                    return (a[0] as unknown[]).flatMap((k) => {
                        const p = typeof k === "string" ? t.player(raw.v, k) : undefined;
                        return p !== undefined && seen(p) ? [playerRef(p.mob.index)] : [];
                    });
                }
                const r = readCells(t.listed(t.playerCells, true, raw.v, me.x, me.y, (p) => p.mob));
                return r.filter((p) => p.mob.index !== raw.me.index).map((p) => playerRef(p.mob.index));
            }
            case "nearestScenery":
            case "nearestWall":
            case "nearestNpc":
            case "nearestGroundItem":
            case "nearestPlayer": {
                const kind = NEAREST_KINDS[name];
                // Its options as the compiler passes them: the command, then whether in a fight, as `inCombat` reads it.
                const ask: Ask = {kind, ids: kind === "player" ? [] : idsOf(a[0], kind === "ground" ? "item" : kind)};
                if (typeof a[1] === "string" && kind !== "ground") ask.command = a[1];
                if (typeof a[2] === "boolean" && kind === "npc") ask.fighting = a[2];
                if (Array.isArray(a[3]) && kind === "npc") ask.index = a[3].filter((i) => typeof i === "number");
                return nearest(ask);
            }
            case "sceneryAt":
            case "wallsAt":
            case "npcsAt":
            case "groundItemsAt":
            case "playersAt": {
                const x = Number(a[0]);
                const y = Number(a[1]);
                const kind = {
                    sceneryAt: "scenery",
                    wallsAt: "wall",
                    npcsAt: "npc",
                    groundItemsAt: "item",
                    playersAt: null,
                }[name] as DefKind | null;
                const want = a[2] === undefined || kind === null ? null : idsOf(a[2], kind);
                const of = (id: number) => want === null || want.includes(id);
                // Those of some ids are read from the things of those ids alone; else the kind whole.
                const inputs: Record<string, ["sceneries" | "walls" | "npcs" | "items" | null, string]> = {
                    sceneryAt: ["sceneries", "v.scenery"],
                    wallsAt: ["walls", "v.boundaries"],
                    npcsAt: ["npcs", "v.npcs"],
                    groundItemsAt: ["items", "v.items"],
                    playersAt: [null, "v.players"],
                };
                const [few, whole] = inputs[name];
                if (few === null || want === null || !readsOf(few, want)) reads(whole);
                const t = tables();
                const charged = <T extends object>(tiles: ReadonlyMap<number, T[]>) => {
                    const {on, seen} = t.at(tiles, raw.v, x, y);
                    meter?.charge(on * VIEW_ITEM);
                    return seen;
                };
                const bx = me.x;
                const by = me.y;
                switch (name) {
                    case "sceneryAt": {
                        // One a tile: where footprints overlap, the one whose own tile it is, else the first.
                        const on = charged(t.sceneryTiles).filter((s) => inGrid(bx, by, s.x, s.y) && of(s.id));
                        const s = on.find((s) => s.x === x && s.y === y) ?? on.at(0);
                        return s === undefined ? ref("scenery", -1) : sceneryRef(s);
                    }
                    case "wallsAt":
                        return charged(t.wallTiles)
                            .filter((w) => inGrid(bx, by, w.x, w.y) && of(w.id))
                            .map(wallRef);
                    case "npcsAt":
                        return charged(t.npcTiles)
                            .filter((n) => inMobView(bx, by, n.x, n.y) && of(n.id))
                            .map(npcRef);
                    case "groundItemsAt":
                        return groundRefs(charged(t.groundTiles).filter((g) => inGrid(bx, by, g.x, g.y) && of(g.id)));
                    default:
                        return charged(t.playerTiles)
                            .filter((p) => p.mob.index !== raw.me.index && inMobView(bx, by, p.mob.x, p.mob.y))
                            .map((p) => playerRef(p.mob.index));
                }
            }
            case "npc":
            case "player": {
                meter?.charge(VIEW_AT);
                const t = tables();
                const k = a[0];
                if (name === "npc") {
                    reads(`npc:${String(k)}`);
                    const n = typeof k === "number" ? t.npc(raw.v, k) : undefined;
                    return n !== undefined && inMobView(me.x, me.y, n.x, n.y) ? npcRef(n) : ref("npc", -1);
                }
                reads("v.players");
                reads("v.looks");
                const p = typeof k === "string" ? t.player(raw.v, k) : undefined;
                const seen = p !== undefined && p.mob.index !== raw.me.index && inMobView(me.x, me.y, p.mob.x, p.mob.y);
                return seen ? playerRef(p.mob.index) : ref("player", -1);
            }
            case "menu":
                return client.menu ?? [];
            case "bankOpen":
                return client.bank.open;
            case "banked": {
                const seen = c.bankSeen;
                if (seen === null) return NaN;
                const want = idsOf(a[0], "item");
                let n = 0;
                for (const [id, amount] of seen) if (want.includes(id)) n += amount;
                return n;
            }
            case "shopOpen":
                return client.shop.open;
            case "shopStock":
                return shopItem(idsOf(a[0], "item"))?.amount ?? 0;
            case "shopPrice": {
                const s = shopItem(idsOf(a[0], "item"));
                const sh = client.shop;
                if (!s) return NaN;
                return shopPrice(
                    itemData(s.id, realm).value,
                    s.base,
                    sh.buyModifier,
                    true,
                    1,
                    s.amount,
                    sh.sensitivity ?? 1,
                );
            }
            default:
                throw new Error(`bot.${name}`);
        }
    };

    const of = (r: Ref, name: string, args: unknown[] | null): Fact => {
        if (r.kind === "route") return routeFact(r, name);
        if (r.kind === "tile") {
            const key = r.id >= 0 ? refs.key(r.id) : undefined;
            const [tx, ty] = key?.[0] === "t" ? key.slice(1).split(",").map(Number) : [NaN, NaN];
            switch (name) {
                case "present":
                    return key !== undefined;
                case "x":
                    return tx;
                case "y":
                    return ty;
                case "distance":
                    return dist(tx, ty, me.x, me.y);
            }
            throw new Error(`a tile's ${name}`);
        }
        if (r.kind === "slot" || r.kind === "worn") {
            const slot =
                r.kind === "worn" ? client.equipment.get(r.id) : r.id >= 0 ? client.inventory.at(r.id) : undefined;
            switch (name) {
                case "present":
                    return slot != null;
                case "def":
                    return def("item", slot?.id ?? -1);
                case "amount":
                    return slot?.amount ?? 0;
                case "worn":
                    return r.kind === "worn" ? slot !== undefined : (client.inventory.at(r.id)?.wielded ?? false);
            }
            throw new Error(`an inventory item's ${name}`);
        }
        const at = r.id >= 0 ? locate(r) : null;
        switch (name) {
            case "present":
                return at !== null;
            case "x":
                return at ? at.x : NaN;
            case "y":
                return at ? at.y : NaN;
            case "distance":
                return at ? dist(at.x, at.y, me.x, me.y) : Infinity;
            case "def":
                switch (r.kind) {
                    case "scenery":
                    case "wall":
                        return def(r.kind, at?.thing?.id ?? -1);
                    case "npc":
                        return def("npc", at?.npc?.id ?? -1);
                    case "ground":
                        return def("item", at?.thing?.id ?? -1);
                }
                break;
        }
        if (at === null) {
            if (name === "name") return "";
            if (name === "inCombat" || name === "sees") return false;
            // The custom client is sent no ground item's amount.
            if (name === "amount") return r.kind === "ground" ? 1 : NaN;
            return NaN;
        }
        switch (r.kind) {
            case "npc": {
                const n = at.npc;
                if (n === undefined) break;
                switch (name) {
                    case "inCombat":
                        return fighting(n.sprite);
                    case "index":
                        return n.index;
                    case "hitsPercent": {
                        const h = v.npcMarks.get(n.index)?.hits;
                        return fighting(n.sprite) && h && h.max > 0 ? Math.round((100 * h.hits) / h.max) : NaN;
                    }
                    case "sees":
                        return sees(n.x, n.y, Number(args?.[0]), Number(args?.[1]));
                    case "shopPrice": {
                        const id = idsOf(args?.[0], "item").at(0);
                        return id === undefined ? NaN : (c.shopsSeen.get(n.id)?.get(id) ?? NaN);
                    }
                }
                break;
            }
            case "player": {
                const look = v.looks.get(at.player ?? -1);
                if (name === "name") return look?.name ?? "";
                if (name === "combatLevel") return look?.combat ?? NaN;
                break;
            }
            case "ground":
                // The custom client is sent no ground item's amount.
                if (name === "amount") return 1;
                break;
        }
        throw new Error(`a ${r.kind}'s ${name}`);
    };

    /** A fact as asked, nothing said of what it reads. */
    const fact = (r: Ref | null, name: string, args: unknown[] | null): Fact =>
        r ? of(r, name, args) : mine(name, args);
    const holds = (x: Fact, op: NumOp, rhs: number): boolean => typeof x === "number" && compare(x, op, rhs);
    /**
     * A fact for a script. A bounded one (`BOUNDED`) is its own input, its answer the version, so that it reads
     * differently just when its answer is another; any other is read from the parts of the client it reads as it is
     * made.
     */
    /**
     * Whether a fact is one of the bot's own told in bounded steps (`BOUNDED`): a text longer than a line is looked
     * for through the lines themselves.
     */
    const bounded = (r: Ref | null, name: string, args: unknown[] | null): boolean =>
        r === null && BOUNDED.has(name) && !(name === "heardAt" && String(args?.[0]).length > TEXT_MOST);
    /**
     * What a test of facts comes to now, its facts told in bounded steps (`bounded`); a fact's answer that is no
     * number, where it was one, as neither yes nor no.
     */
    const testNow = (t: ViewTest): boolean | "neither" => {
        const num = (o: ViewOperand): number | null => {
            const f = mine(o.name, o.args);
            // A Tick its number; none, where there was one, neither.
            const x = typeof f === "object" && "tick" in f ? (Number.isNaN(f.tick) ? null : f.tick) : f;
            if (typeof x !== "number") return null;
            if (o.lin === null) return x;
            const [a, b] = o.lin.factFirst ? [x, o.lin.k] : [o.lin.k, x];
            switch (o.lin.op) {
                case "+":
                    return a + b;
                case "-":
                    return a - b;
                case "*":
                    return a * b;
                case "/":
                    return a / b;
                case "%":
                    return a % b;
            }
        };
        if (t.k === "truthy") return truthy(mine(t.a.name, t.a.args));
        const a = num(t.a);
        const b = typeof t.b === "number" ? t.b : num(t.b);
        return a === null || b === null ? "neither" : compare(a, t.op, b);
    };
    const read = (r: Ref | null, name: string, args: unknown[] | null): Fact => {
        if (note === null) return fact(r, name, args);
        if (bounded(r, name, args)) {
            const x = mine(name, args);
            note(`me${JSON.stringify([name, args])}`, {fn: "me", ref: null, name, args}, digest(told(name, () => x)));
            return x;
        }
        // A fact of an NPC, a player, or a thing is read from that one, of all in view.
        const key = r && r.kind in ONE && r.id >= 0 ? refs.key(r.id) : undefined;
        one = key === undefined || r === null ? null : {kind: r.kind, of: key.slice(1)};
        tracking++;
        try {
            return fact(r, name, args);
        } finally {
            tracking--;
            one = null;
        }
    };
    /** What a bounded fact's version is told from: its answer; the one it fights by its index, no ref made of it. */
    const told = (name: string, x: () => Fact): unknown =>
        name === "opponent" ? opponent()?.index : name === "playerOpponent" ? playerOpponent()?.index : x();
    return {
        me: (name, args) => read(null, name, args),
        of: (r, name, args) => read(r, name, args),
        meter: (m) => {
            meter = m;
        },
        // A number compared with a number: a bounded one is read as whether it holds, so that a change that leaves
        // the answer alone is none.
        test: (r, name, args, op, rhs) => {
            if (note === null || r !== null || !BOUNDED.has(name)) {
                return holds(read(r, name, args), op, rhs);
            }
            const t = holds(mine(name, args), op, rhs);
            note(
                `test${JSON.stringify([name, args, op, rhs])}`,
                {fn: "test", ref: null, name, args, op, rhs},
                digest(t),
            );
            return t;
        },
        // A test of the bot's own facts told in bounded steps is one input, what it came to its version: a change of
        // theirs that leaves it alone is none.
        tested: (t, holds) => {
            if (note === null) return false;
            const facts = t.k === "compare" && typeof t.b !== "number" ? [t.a, t.b] : [t.a];
            if (!facts.every((o) => bounded(o.ref, o.name, o.args))) return false;
            note(`cond${JSON.stringify(t)}`, {fn: "cond", test: t}, digest(holds));
            return true;
        },
        quiet: (f) => {
            const was = note;
            note = null;
            try {
                return f();
            } finally {
                note = was;
            }
        },
        watched: (to) => {
            note = to;
        },
        version: (input) => {
            if ("raw" in input) return rawVersion(input.raw);
            if (input.fn === "cond") return digest(testNow(input.test));
            const {name, args} = input;
            if (input.fn === "test") return digest(holds(mine(name, args), input.op, input.rhs));
            return digest(told(name, () => mine(name, args)));
        },
    };
}

/** The kind of thing each `nearest*` answers. */
const NEAREST_KINDS: Record<string, Ask["kind"]> = {
    nearestScenery: "scenery",
    nearestWall: "wall",
    nearestNpc: "npc",
    nearestGroundItem: "ground",
    nearestPlayer: "player",
};

/** The game's warning that it logs out a character that stands still (`idleLogoutAt`), in lower case as heard. */
const IDLE_WARNING = "please move to a new area";

/** Whether a fact's answer is truthy, as the script's value of it is (lang/host.ts `value`). */
const truthy = (x: Fact): boolean =>
    typeof x === "object" && "tick" in x
        ? !Number.isNaN(x.tick)
        : typeof x === "number"
          ? x !== 0 && !Number.isNaN(x)
          : typeof x === "boolean"
            ? x
            : typeof x === "string"
              ? x !== ""
              : Array.isArray(x) || !("kind" in x) || x.id >= 0;

/**
 * The bot's facts told in bounded steps from what its client holds, with no search and nothing changed: a number or a
 * flag the client keeps, its slots or its menu listed, the character on its tile, or a look through the lines heard
 * since it was last asked (`heardAt`): in steps no argument of the script's makes more. Each is its own input to the
 * watch (`clientView`'s `read`), its answer the version. Any other fact is read from the parts of the client it reads as it is made: one
 * NPC or player for a fact of it, the NPCs or items of the ids asked for, else a part whole: the characters, items
 * and things in view, the world's collision, and the tick for a route.
 */
const BOUNDED = new Set([
    "realm",
    "tickMs",
    "idleTimeOut",
    "idleInFights",
    "now",
    "x",
    "y",
    "level",
    "maxLevel",
    "combatLevel",
    "fatigue",
    "sleeping",
    "sleepWord",
    "inCombat",
    "opponent",
    "playerOpponent",
    "combatRounds",
    "combatStyle",
    "walking",
    "movedAt",
    "idleLogoutAt",
    "batching",
    "deaths",
    "heardAt",
    "inventory",
    "freeSlots",
    "worn",
    "menu",
    "bankOpen",
    "shopOpen",
]);

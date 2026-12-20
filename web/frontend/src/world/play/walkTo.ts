// "Walk to" (docs/2026-11-24-world-map.md §7.8): a far tile walked to while the page controls the character. The map's
// planner (rsc-map-renderer `nav`, compiled for the page as `nav-web`) plans the trip, as the session proxy's map walk
// plans it (rsc-map-renderer session-proxy-core MapWalk.java); the page then drives it a tick at a time from the
// character's own stream: a walk command toward each leg's end by the client's own path finding, the closed doors and
// gates in the way opened as DoorOps (game-client DoorOps.java) finds them, each crossing the planner chose taken as the
// proxy takes it, its conversation answered from its keywords, and each bank stop made at its bank (crossings.ts). A
// blocked step, a teleport or a crossing that went elsewhere plans again from where the character stands.
//
// The doors are read from the view. The client's world (clientWorld.ts) follows the same stream a packet a frame and
// applies each boundary to its collision as the client does (showWalls): a door the view shows open is open to the
// client's path finding once that world has read its packet. A walk sent in the frames between goes the way the client
// itself would send it, and a walk that leaves the character standing is sent again.

import type {
    EnginePlanStep,
    NavPolicy,
    PlanAccountInput,
    PlannerAccount,
    PlanRequest,
    PlanResponse,
} from "@rsc-map-renderer/world3d/planner/plannerApi.ts";
import type {ServerTransport} from "@rsc-map-renderer/world3d/sim/demoServer.ts";
import type {ClientState} from "../own/client.ts";
import type {Line, Npc, Thing} from "../own/view.ts";
import type {Command} from "../stock/model.ts";
import {
    BANK_OPTION,
    bankMoves,
    bankOpener,
    crossingCommands,
    type CrossingSpec,
    type CrossingsFile,
    groupsFor,
    heldOf,
    optionFor,
    placed,
    refusedNotes,
    type Tile,
    unwearFor,
    wearFor,
} from "./crossings.ts";
import type {WalkTarget} from "./types.ts";

export type {Tile} from "./crossings.ts";

/** The planner's calls the walk makes: the page's planner host's (`wasmPlannerHost`) and its bake's, or a stand-in's. */
export interface RoutePlanner {
    preview(req: PlanRequest): Promise<PlanResponse>;
    account(req: PlanRequest): Promise<PlannerAccount>;
    serverTransports(): Promise<ServerTransport[]>;
    /** What the realm's walker file says of its crossings (walkFile.ts). */
    crossings(): Promise<CrossingsFile>;
}

/** What the walk reads of the character's client each tick: an {@link OwnView}'s parts. */
export interface WalkView {
    /** The character; `y` is the absolute z. */
    readonly self: {readonly index: number; readonly x: number; readonly y: number; readonly sprite: number};
    /** The view distance, in 8-tile cells. */
    readonly viewDistance: number;
    readonly npcs: readonly Npc[];
    readonly scenery: ReadonlyMap<number, Thing>;
    readonly boundaries: ReadonlyMap<number, Thing>;
    /** The last tick's lines. */
    readonly lines: readonly Line[];
    readonly client: Pick<
        ClientState,
        "inventory" | "equipment" | "stats" | "quests" | "bank" | "menu" | "box" | "deaths" | "loggedOut"
    >;
}

export interface WalkToDeps {
    planner: RoutePlanner;
    /**
     * The client's own path finding (walk.ts walkCommand): the walk command toward `target` from the tile the client
     * holds the character on, null for none.
     */
    walk: (target: WalkTarget) => Command | null;
    send: (cmd: Command) => void;
    /** A scenery's footprint by its definition, unturned; null for one not known. */
    objectSize: (id: number) => {w: number; h: number} | null;
    /** The routing the trip is planned under. */
    policy: NavPolicy;
}

export type WalkToState = "planning" | "walking" | "opening" | "crossing" | "banking" | "arrived" | "stopped";

export interface WalkToStatus {
    target: Tile;
    state: WalkToState;
    /** Why the walk stopped; null while it goes on, and once it arrived. */
    reason: string | null;
    /** The tiles still to walk from the character's tile, each crossing's landing marked `hop`; null before a plan. */
    route: {x: number; z: number; hop: boolean}[] | null;
    /** The planner's own route, and the tile it was planned from. */
    plan: EnginePlanStep[] | null;
    planFrom: Tile | null;
}

/** nav's cost that rules a transport out (NavPolicy.PROHIBITIVE). */
const PROHIBITIVE = 2147483647;
/** How far along the plan a walk command heads: within the client's loaded area. */
const LOOK = 16;
/** A walk command's waypoint this close: the next is sent, so the character does not stop at it. */
const REWALK = 3;
/** Ticks standing still on a walk before it is sent again, shorter. */
const STALL_TICKS = 3;
/** Ticks standing still on a walk before the trip is planned again from where the character stands. */
const STUCK_TICKS = 8;
/** Ticks a door's click waits for the door to open before it is clicked again. */
const DOOR_TICKS = 8;
const DOOR_TRIES = 3;
/**
 * Ticks a crossing waits for its landing, and a conversation may be quiet before the crossing is over, as the session
 * proxy's crossing waits (Crossing.java QUIET_TICKS).
 */
const CROSS_TICKS = 30;

/**
 * The user's commands that stop or turn the character's walk on the server, from fastrsc's handlers
 * (server/src/main/java/fastrsc/server/player/):
 * - a walk clears the path for its own (Packets.java:997-998);
 * - a click on an NPC, a player, an object, a boundary or a ground item, an item used on one and a spell cast on one
 *   follow the target or walk to it: the client's entity walk sent first (Packets.java:981-984), then the target's
 *   follow or walk-to action (Interactions.java:131-132, :200-201, :254-255, :299-301, :369-371, :408, :439-441, :580,
 *   :658, :727, :778, :841, :890; Magic.java:1024);
 * - a trade or a duel the other side accepts resets both walks (Trades.java:117-121, Duels.java:149-153);
 * - a teleport spell cast on oneself drops the path (TELEPORT_SPELLS); bones to bananas and charge do not;
 * - a drop waits for the walk's end (ItemActions.java:108-112, Walking.java:285-286), and the walk's next command would
 *   forget it (Packets.java:997, Actions.java:42).
 * Chat, private messages, friends and ignores, settings, prayers and the combat style touch no path (Packets.java:340-367).
 * An item's own command leaves the walk going (ItemActions.java:198-204), as does wearing or removing one (Equip.java:72,
 * :84), an item used on another (ItemUse.java:56) or a spell on one (Magic.java:261), and a menu's answer
 * (Packets.java:879-898).
 */
const USER_STOPS: ReadonlySet<Command["kind"]> = new Set<Command["kind"]>([
    "walk",
    "walk_minimap",
    "npc_talk",
    "npc_command1",
    "npc_command2",
    "npc_attack",
    "player_attack",
    "player_follow",
    "player_trade",
    "player_duel",
    "ground_take",
    "object_command1",
    "object_command2",
    "boundary_command1",
    "boundary_command2",
    "use_on_npc",
    "use_on_player",
    "use_on_ground",
    "use_on_object",
    "use_on_boundary",
    "cast_npc",
    "cast_player",
    "cast_ground",
    "cast_object",
    "cast_land",
    "cast_boundary",
    "inv_drop",
    "inv_drop_x",
    "inv_drop_all",
    "equipment_drop",
]);

/**
 * The spells whose cast on oneself moves the character, which drops its path: the six teleports, by the index the
 * client sends and the server's spell table holds (Magic.java:41-49, :76-90): a self-cast of type 0 goes to the
 * teleport, which moves the character only for these (Magic.java:281-282, :741-751, Walking.java:261). Bones to bananas
 * and charge, of the client's type 0 too, move nothing (:572-578), and leave the walk going.
 */
const TELEPORT_SPELLS: ReadonlySet<number> = new Set([12, 15, 18, 22, 26, 31]);
const CROSS_TRIES = 2;
/** Ticks a bank stop may take, and its sends wait for an answer before they are sent again (BankVisit.java). */
const BANK_TICKS = 100;
const ANSWER_TICKS = 6;
/**
 * Ticks a conversation may be quiet and still run: the longest pause after an NPC's line, 4, and 3 for an answer to
 * reach the server (game-client Dialog.java LONGEST_LINE_DELAY and ANSWER_TICKS, at the authentic tick).
 */
const DIALOG_GAP = 7;
/** Plans in a row with no step forward before the walk gives up. */
const REPLANS = 3;
/** A move this far in one tick is no step: a teleport. */
const JUMP = 3;
/** The character this far from the plan is off it. */
const OFF_ROUTE = 4;

/** The combat stances of a mob's sprite (the client's animations 8 and 9). */
const FIGHTING = 8;

// The doors and gates any player opens for good with a click, swapped for their open forms by the content plugins'
// DoorAction.java: :268-270 and :462-464 (the doors), :1161-1170 (the bank doors) and :1199-1210 (the gates).
export const FREE_DOORS = new Set([2, 8]);
export const FREE_GATES = new Set([57, 60, 64]);

/** nav's skill names, in the client's stat order (the bot API's Skill). */
const SKILLS = [
    "attack",
    "defense",
    "strength",
    "hits",
    "ranged",
    "prayer",
    "magic",
    "cooking",
    "woodcutting",
    "fletching",
    "fishing",
    "firemaking",
    "crafting",
    "smithing",
    "mining",
    "herblaw",
    "agility",
    "thieving",
    "runecraft",
    "harvesting",
];

interface Hop {
    kind: "hop";
    name: string;
    landing: Tile;
    /** What the crossing checks is worn. */
    wears: number[];
}

interface Bank {
    kind: "bank";
    tile: Tile;
    withdraw: Record<number, number>;
    deposit: Record<number, number>;
}

/** A run of walked tiles, the first where it starts, and the crossing taken or the bank stop made on its last. */
interface Leg {
    tiles: Tile[];
    stop: Hop | Bank | null;
}

/** A closed door or gate on a step of the plan, and the click that opens it. */
interface Door {
    key: string;
    /** The step it is on: from the leg's tile of this index to the next. */
    edge: number;
    target: WalkTarget;
    open: Command;
}

interface Crossing {
    kind: "crossing";
    hop: Hop;
    from: Tile;
    /** Ticks since the click, or since the crossing began while it waits to click. */
    waited: number;
    tries: number;
    clicked: boolean;
    /** The tick of the click. */
    started: number;
    /** The last menu answered, and how many were. */
    answered: readonly string[] | null;
    answers: number;
}

interface Banking {
    kind: "banking";
    bank: Bank;
    /** The notes the stop banks: those a later crossing refuses (refusedNotes), each to none. */
    notes: Record<number, number>;
    ticks: number;
    openedAt: number;
    answered: readonly string[] | null;
    movedFrom: string | null;
    movedAt: number;
}

type Phase =
    | {kind: "planning"}
    | {kind: "walking"}
    | {kind: "opening"; door: Door; waited: number; tries: number}
    | Crossing
    | Banking
    | {kind: "done"};

/** What the walk knows of the crossings: nav-web's list of those it can take, by name, and the bake's sidecar. */
interface Known {
    transports: Map<string, ServerTransport>;
    file: CrossingsFile;
}

const chebyshev = (a: Tile, b: Tile) => Math.max(Math.abs(a.x - b.x), Math.abs(a.z - b.z));
const same = (a: Tile, b: Tile) => a.x === b.x && a.z === b.z;
const tileKey = (x: number, z: number) => x * 65536 + z;

/**
 * The account the planner judges the trip's crossings by, from what the character's client holds: its current levels
 * (a gate reads the current one), its quests, what it carries and wears, and its bank as last shown.
 */
export function accountOf(client: WalkView["client"]): PlanAccountInput {
    const skills: Record<string, number> = {};
    client.stats?.current.forEach((level, i) => {
        const name = SKILLS.at(i);
        if (name) skills[name] = level;
    });
    const quests: Record<number, number> = {};
    for (const q of client.quests ?? []) quests[q.id] = q.complete ? -1 : (q.stage ?? 0);
    const inventory: Record<number, number> = {};
    for (const h of client.inventory) if (!h.noted) inventory[h.id] = (inventory[h.id] ?? 0) + h.amount;
    for (const e of client.equipment.values()) inventory[e.id] = (inventory[e.id] ?? 0) + e.amount;
    const bank: Record<number, number> = {};
    for (const b of client.bank.items) bank[b.id] = (bank[b.id] ?? 0) + b.amount;
    return {skills, quests, inventory, bank};
}

/** The plan's walk cut into legs at its crossings and bank stops. */
export function legsOf(steps: PlanResponse["steps"]): Leg[] {
    const legs: Leg[] = [];
    let tiles: Tile[] = [];
    const walk = (t: Tile) => {
        if (tiles.length === 0 || !same(tiles[tiles.length - 1], t)) tiles.push({x: t.x, z: t.z});
    };
    for (const s of steps) {
        if (s.type === "hop") {
            const landing = {x: s.x, z: s.z};
            legs.push({tiles, stop: {kind: "hop", name: s.name ?? "", landing, wears: s.wears}});
            tiles = [landing];
        } else if (s.type === "bank") {
            walk(s);
            const tile = {x: s.x, z: s.z};
            legs.push({tiles, stop: {kind: "bank", tile, withdraw: s.withdraw ?? {}, deposit: s.deposit ?? {}}});
            tiles = [tile];
        } else {
            walk(s);
        }
    }
    legs.push({tiles, stop: null});
    return legs;
}

/**
 * "Walk to" on `tile`, from the character's view: offered for a tile out of the character's sight or on another floor,
 * where the client's own Walk here does not reach.
 */
export function walkToEntry(view: WalkView, tile: Tile): {label: string; actor: string; tile: Tile} | null {
    const self = {x: view.self.x, z: view.self.y};
    const floor = (t: Tile) => Math.floor(t.z / 944);
    if (floor(tile) === floor(self) && chebyshev(self, tile) <= view.viewDistance * 8) return null;
    return {label: "Walk to", actor: "", tile};
}

/**
 * One trip to `target`. The play controller hands it each tick of the character's stream ({@link tick}); it sends
 * through `deps.send` and ends on arrival, on a reason to stop, or on {@link cancel}.
 */
export class WalkTo {
    readonly target: Tile;
    private readonly deps: WalkToDeps;
    private phase: Phase = {kind: "planning"};
    private snapshot: WalkToStatus;
    private readonly listeners = new Set<() => void>();
    private legs: Leg[] = [];
    private plan: EnginePlanStep[] | null = null;
    private planFrom: Tile | null = null;
    private leg = 0;
    /** Where on the leg the character stands. */
    private at = 0;
    /** The leg's index the last walk command heads for; -1 for none since the leg began or the last stop. */
    private waypoint = -1;
    private still = 0;
    private last: Tile | null = null;
    private deaths: number | null = null;
    /** Ticks handed over. */
    private now = 0;
    /** The tick a conversation last moved: a menu or a box opened, an NPC spoke to the character. */
    private lastActivity = -Infinity;
    private lastMenu: readonly string[] | null = null;
    private lastBox: unknown = null;
    /** Bumped by each plan asked for and by the end, so a late answer to an older one is dropped. */
    private generation = 0;
    private planning = false;
    private replans = 0;
    /** Tiles walked on the plan since it was made. */
    private walked = 0;
    private known: Promise<Known> | null = null;
    private loaded: Known | null = null;
    private prohibited: Promise<Record<string, number>> | null = null;
    private readonly missed = new Set<string>();
    private readonly stopsMade = new Set<string>();
    private readonly doorClicks = new Map<string, number>();

    constructor(target: Tile, deps: WalkToDeps) {
        this.target = target;
        this.deps = deps;
        this.snapshot = {target, state: "planning", reason: null, route: null, plan: null, planFrom: null};
    }

    get status(): WalkToStatus {
        return this.snapshot;
    }

    /** Whether the walk is over: arrived, stopped or cancelled. */
    get done(): boolean {
        return this.phase.kind === "done";
    }

    subscribe(listener: () => void): () => void {
        this.listeners.add(listener);
        return () => {
            this.listeners.delete(listener);
        };
    }

    /**
     * A command the user sent: one that stops or turns the character's walk on the server ends the trip (USER_STOPS,
     * TELEPORT_SPELLS); any other leaves it going. A menu's answer while a crossing or a bank stop waits on one is the
     * user's, and the walk takes it as its own.
     */
    onUserCommand(cmd: Command): void {
        const p = this.phase;
        if (cmd.kind === "answer" && (p.kind === "crossing" || p.kind === "banking")) {
            p.answered = this.lastMenu;
            return;
        }
        if (USER_STOPS.has(cmd.kind) || (cmd.kind === "cast_self" && TELEPORT_SPELLS.has(cmd.spell)))
            this.cancel(false);
    }

    /**
     * Ends the walk. `stay`, for the walk's own cancel control, also sends the walk to the character's own tile that
     * drops the path the server is walking (rsc-map-renderer bot-api StayWalk.java).
     */
    cancel(stay = true): void {
        if (this.phase.kind === "done") return;
        if (stay && this.last && this.phase.kind !== "planning") {
            this.deps.send({kind: "walk", entity: false, x: this.last.x, z: this.last.z, steps: []});
        }
        this.stop("cancelled");
    }

    /** A tick of the character's stream: what it holds now. */
    tick(view: WalkView): void {
        if (this.phase.kind === "done") return;
        this.now++;
        const pos = {x: view.self.x, z: view.self.y};
        const was = this.last;
        this.last = pos;
        if (view.client.loggedOut) {
            this.stop("logged out");
            return;
        }
        if (this.deaths !== null && view.client.deaths !== this.deaths) {
            this.stop("died");
            return;
        }
        this.deaths = view.client.deaths;
        if (view.self.sprite >= FIGHTING) {
            this.stop("in combat");
            return;
        }
        this.noteActivity(view);
        this.still = was && same(was, pos) ? this.still + 1 : 0;
        if (this.planning) return;
        switch (this.phase.kind) {
            case "planning":
                this.replan(view, pos, null);
                return;
            case "crossing":
                this.crossing(view, pos, this.phase);
                return;
            case "banking":
                this.banking(view, pos, this.phase);
                return;
        }
        if (was && chebyshev(was, pos) > JUMP) {
            this.replan(view, pos, "moved off the route");
            return;
        }
        this.walking(view, pos);
    }

    private noteActivity(view: WalkView): void {
        const {menu, box} = view.client;
        if ((menu && menu !== this.lastMenu) || (box && box !== this.lastBox)) this.lastActivity = this.now;
        if (view.lines.some((l) => l.npc && l.to === view.self.index)) this.lastActivity = this.now;
        this.lastMenu = menu;
        this.lastBox = box;
    }

    private walking(view: WalkView, pos: Tile): void {
        const leg = this.legs.at(this.leg);
        if (!leg) {
            this.stop("no route");
            return;
        }
        const tiles = leg.tiles;
        const near = this.locate(tiles, pos);
        if (near.distance > OFF_ROUTE) {
            this.replan(view, pos, "moved off the route");
            return;
        }
        if (near.index > this.at) {
            this.walked += near.index - this.at;
            if (this.walked >= LOOK) this.replans = 0;
        }
        this.at = near.index;
        const end = tiles.length - 1;
        if (this.at === end && near.distance <= this.reach(leg.stop)) {
            const stop = leg.stop;
            if (!stop) this.finish();
            else if (stop.kind === "bank") this.startBank(view, pos, stop);
            else this.startCrossing(view, pos, stop, 1);
            return;
        }
        const door = this.doorAhead(view, tiles);
        if (door) {
            const phase = this.phase.kind === "opening" && this.phase.door.key === door.key ? this.phase : null;
            if (!phase) {
                this.openDoor(view, pos, door, 1);
                return;
            }
            phase.waited++;
            if ((phase.waited >= DOOR_TICKS && this.still >= 2) || phase.waited >= DOOR_TICKS * 4) {
                if (phase.tries >= DOOR_TRIES) {
                    this.replan(view, pos, "a door did not open");
                    return;
                }
                this.openDoor(view, pos, door, phase.tries + 1);
            }
            return;
        }
        if (this.phase.kind === "opening") {
            this.phase = {kind: "walking"};
            this.waypoint = -1;
        }
        if (this.still >= STUCK_TICKS) {
            this.replan(view, pos, "blocked");
            return;
        }
        // Standing still, the walk is sent again every few ticks, nearer: the way may be held by someone for a while.
        const stalled = this.still >= STALL_TICKS && this.still % STALL_TICKS === 0;
        const due =
            this.waypoint < 0 ||
            this.waypoint < this.at ||
            (this.waypoint < end && this.waypoint - this.at <= REWALK) ||
            stalled;
        if (due) {
            const sent = this.walkToward(tiles, Math.min(end, this.at + LOOK), stalled);
            if (sent >= 0) this.waypoint = sent;
        }
        this.emit();
    }

    /**
     * How near the leg's end the character must stand to take its stop: on it (WalkSession, which takes a crossing from
     * its entry), but beside a scenery's or a boundary's crossing, which the click's own walk reaches.
     */
    private reach(stop: Leg["stop"]): number {
        if (stop?.kind !== "hop") return 0;
        const k = this.loaded?.transports.get(stop.name)?.k;
        return k === "obj" || k === "wall" ? 1 : 0;
    }

    /**
     * A walk command toward the leg's tile `goal`, or nearer ones when the client finds no way there; `shorter` starts
     * nearer, for a walk that did not move the character. Answers the tile's index, -1 for none reached.
     */
    private walkToward(tiles: Tile[], goal: number, shorter: boolean): number {
        let i = shorter ? Math.max(this.at + 1, Math.min(goal, this.at + Math.ceil((goal - this.at) / 2))) : goal;
        for (; i > this.at; i = this.at + Math.floor((i - this.at) / 2)) {
            const t = tiles[i];
            const cmd = this.deps.walk({kind: "tile", x: t.x, z: t.z});
            if (cmd) {
                this.deps.send(cmd);
                return i;
            }
        }
        return -1;
    }

    private openDoor(view: WalkView, pos: Tile, door: Door, tries: number): void {
        const clicks = (this.doorClicks.get(door.key) ?? 0) + 1;
        this.doorClicks.set(door.key, clicks);
        if (clicks > DOOR_TRIES * 2) {
            this.stop("a door keeps closing");
            return;
        }
        const walk = this.deps.walk(door.target);
        if (!walk) {
            this.replan(view, pos, "blocked");
            return;
        }
        this.deps.send(walk);
        this.deps.send(door.open);
        this.phase = {kind: "opening", door, waited: 0, tries};
        this.waypoint = -1;
        this.emit();
    }

    private startCrossing(view: WalkView, pos: Tile, hop: Hop, tries: number): void {
        this.phase = {
            kind: "crossing",
            hop,
            from: pos,
            waited: 0,
            tries,
            clicked: false,
            started: this.now,
            answered: null,
            answers: 0,
        };
        this.crossing(view, pos, this.phase);
        this.emit();
    }

    /**
     * A crossing, from its entry: what it checks is worn put on, then its click, then its conversation answered from its
     * keywords (Crossing.step). It is over on its landing; elsewhere, once its conversation has been quiet for
     * {@link CROSS_TICKS}, or without one, once that long has passed since the click.
     */
    private crossing(view: WalkView, pos: Tile, p: Crossing): void {
        const name = p.hop.name;
        if (same(pos, p.hop.landing)) {
            this.leg++;
            this.at = 0;
            this.waypoint = -1;
            this.replans = 0;
            this.phase = {kind: "walking"};
            this.walking(view, pos);
            return;
        }
        const known = this.loaded;
        const t = known?.transports.get(name);
        if (!known || !t) {
            this.stop(`can't take ${name}`);
            return;
        }
        const spec = this.specOf(name);
        if (!p.clicked) {
            if (++p.waited > CROSS_TICKS) {
                this.stop(`can't take ${name}: nothing to click`);
                return;
            }
            const wear = wearFor(view, p.hop.wears);
            if (wear) {
                this.deps.send(wear);
                return;
            }
            const unwear = unwearFor(t, spec, known.file, view, p.hop.wears);
            if (typeof unwear === "string") {
                this.stop(unwear);
                return;
            }
            if (unwear) {
                this.deps.send(unwear);
                return;
            }
            const cmds = crossingCommands(t, spec, known.file, view, pos, this.deps);
            if (cmds === null) return;
            if (typeof cmds === "string") {
                this.stop(cmds);
                return;
            }
            for (const c of cmds) this.deps.send(c);
            p.clicked = true;
            p.waited = 0;
            p.started = this.now;
            return;
        }
        if (chebyshev(pos, p.from) > JUMP) {
            this.missedCrossing(view, pos, name);
            return;
        }
        if (spec?.awaits) {
            const menu = view.client.menu;
            if (menu && menu !== p.answered) {
                const option = optionFor(menu, groupsFor(spec, p.answers));
                if (option < 0) {
                    this.stop(`${name} asks ${menu.join(", ")}, and the crossing names none of them`);
                    return;
                }
                p.answered = menu;
                p.answers++;
                this.deps.send({kind: "answer", option});
                return;
            }
            if (this.now - Math.max(p.started, this.lastActivity) > CROSS_TICKS) this.missedCrossing(view, pos, name);
            return;
        }
        if (++p.waited < CROSS_TICKS) return;
        if (p.tries >= CROSS_TRIES) {
            this.stop(`${name} did not take the character across`);
            return;
        }
        this.startCrossing(view, pos, p.hop, p.tries + 1);
    }

    /** A crossing over but not on its landing: planned on from where it left the character, unless it failed before. */
    private missedCrossing(view: WalkView, pos: Tile, name: string): void {
        if (this.missed.has(name)) {
            this.stop(`${name} did not take the character across`);
            return;
        }
        this.missed.add(name);
        this.replan(view, pos, null);
    }

    private startBank(view: WalkView, pos: Tile, bank: Bank): void {
        const notes: Record<number, number> = {};
        const later = this.legs
            .slice(this.leg + 1)
            .map((l) => (l.stop?.kind === "hop" ? this.specOf(l.stop.name) : undefined));
        if (this.loaded) for (const id of refusedNotes(view, later, this.loaded.file)) notes[id] = 0;
        const key = `${bank.tile.x},${bank.tile.z} ${JSON.stringify(bank.withdraw)}${JSON.stringify(bank.deposit)}${JSON.stringify(notes)}`;
        // A stop planned again as it was made did not settle the pack as planned, and would be made forever.
        if (this.stopsMade.has(key)) {
            this.stop("the bank stop did not leave the pack as planned");
            return;
        }
        this.stopsMade.add(key);
        this.phase = {
            kind: "banking",
            bank,
            notes,
            ticks: 0,
            openedAt: -Infinity,
            answered: null,
            movedFrom: null,
            movedAt: 0,
        };
        this.banking(view, pos, this.phase);
        this.emit();
    }

    /**
     * A bank stop on the bank's tile (BankVisit.step): its banker talked to (or its chest opened, or `::b`), the bank
     * option of the menu taken, the pack settled, the bank closed; then the trip is planned on from what the pack holds.
     */
    private banking(view: WalkView, pos: Tile, p: Banking): void {
        const bank = this.loaded?.file.banks.find((b) => b.x === p.bank.tile.x && b.z === p.bank.tile.z) ?? null;
        const {menu} = view.client;
        if (++p.ticks > BANK_TICKS) {
            this.stop(
                view.client.bank.open
                    ? "the bank stop did not settle the pack"
                    : bankOpener(bank, view, pos)
                      ? "the bank did not open"
                      : "no banker in view",
            );
            return;
        }
        if (view.client.bank.open) {
            const moves = bankMoves(view, p.bank.withdraw, p.bank.deposit, p.notes);
            if (moves.length === 0) {
                this.deps.send({kind: "bank_close"});
                this.replan(view, pos, null);
                return;
            }
            const held = heldOf(view, p.bank.withdraw, p.bank.deposit, p.notes);
            if (p.movedFrom === held && this.now - p.movedAt < ANSWER_TICKS) return;
            if (p.movedFrom === held) {
                this.stop("the bank refused to move items");
                return;
            }
            p.movedFrom = held;
            p.movedAt = this.now;
            for (const m of moves) this.deps.send(m);
            return;
        }
        if (menu && menu !== p.answered) {
            const option = optionFor(menu, BANK_OPTION);
            if (option < 0) {
                this.stop("the banker's menu has no bank option");
                return;
            }
            p.answered = menu;
            this.deps.send({kind: "answer", option});
            return;
        }
        if (this.now - this.lastActivity <= DIALOG_GAP || this.now - p.openedAt < ANSWER_TICKS) return;
        // The NPCs in view come a tick after the character lands on the tile, and a banker may have wandered out of it.
        const open = bankOpener(bank, view, pos);
        if (!open) {
            if (!bank) this.stop("no banker in view");
            return;
        }
        p.openedAt = this.now;
        this.deps.send(open);
    }

    /** The nearest of the leg's tiles to `pos`, near where the character last stood on it; the later of a tie. */
    private locate(tiles: Tile[], pos: Tile): {index: number; distance: number} {
        let index = this.at;
        let distance = Infinity;
        const from = Math.max(0, this.at - OFF_ROUTE);
        const to = Math.min(tiles.length - 1, this.at + LOOK + OFF_ROUTE);
        for (let i = from; i <= to; i++) {
            const d = chebyshev(tiles[i], pos);
            if (d <= distance) {
                distance = d;
                index = i;
            }
        }
        return {index, distance};
    }

    /** The first closed door or gate on the leg's next steps, from where the character stands (DoorOps.ahead). */
    private doorAhead(view: WalkView, tiles: Tile[]): Door | null {
        const end = Math.min(tiles.length - 1, this.at + LOOK);
        for (let i = this.at; i < end; i++) {
            const d = closedDoor(view, tiles[i], tiles[i + 1], this.deps.objectSize);
            if (d) return {...d, edge: i};
        }
        return null;
    }

    private replan(view: WalkView, pos: Tile, why: string | null): void {
        if (why !== null && ++this.replans > REPLANS) {
            this.stop(why);
            return;
        }
        const generation = ++this.generation;
        this.planning = true;
        this.phase = {kind: "planning"};
        this.emit();
        const base: PlanRequest = {
            from: pos,
            to: this.target,
            as: null,
            account: accountOf(view.client),
            loadout: {keepEverythingElse: true, bankWhenFull: false, wants: []},
            policy: this.deps.policy,
        };
        this.prohibited ??= this.ruledOut(base);
        void Promise.all([this.prohibited, this.crossings()])
            .then(async ([ruled, known]) => {
                const req = {
                    ...base,
                    policy: {...base.policy, costOverrides: {...base.policy.costOverrides, ...ruled}},
                };
                const first = await this.deps.planner.preview(req);
                const unbanked = first.found ? this.unbankedNotes(view, first, known.file) : [];
                if (unbanked.length === 0) return {r: first, unbanked};
                // The planner sees only the pack's items: each item whose notes a crossing past no bank stop refuses is
                // shown to it as one of the item, which that crossing refuses as it would the notes, so the plan banks
                // it at a stop before it, where the stop banks its notes too.
                const inventory = {...req.account.inventory};
                for (const id of unbanked) inventory[id] = (inventory[id] ?? 0) + 1;
                const again = await this.deps.planner.preview({...req, account: {...req.account, inventory}});
                return {r: again, unbanked: again.found ? this.unbankedNotes(view, again, known.file) : []};
            })
            .then(
                ({r, unbanked}) => {
                    if (generation !== this.generation) return;
                    this.planning = false;
                    if (unbanked.length > 0) {
                        this.stop(
                            `no bank stop before a crossing that refuses the notes of item ${unbanked.join(", ")}`,
                        );
                        return;
                    }
                    this.planned(r, pos);
                },
                (err: unknown) => {
                    if (generation !== this.generation) return;
                    this.planning = false;
                    this.stop(err instanceof Error ? `can't plan: ${err.message}` : "can't plan");
                },
            );
    }

    private planned(r: PlanResponse, from: Tile): void {
        if (!r.found) {
            this.stop("no route");
            return;
        }
        this.legs = legsOf(r.steps);
        this.plan = r.plan ?? null;
        this.planFrom = from;
        this.leg = 0;
        this.at = 0;
        this.walked = 0;
        this.waypoint = -1;
        this.still = 0;
        this.phase = {kind: "walking"};
        this.emit();
    }

    /**
     * Every transport the account may take that the walk cannot, at nav's never-take cost: those nav-web does not list,
     * the ones a hand-written script drives, as the session proxy's routing rules them out (ProxyRouting.limit).
     */
    private ruledOut(req: PlanRequest): Promise<Record<string, number>> {
        return Promise.all([this.deps.planner.account(req), this.crossings()]).then(([account, known]) => {
            const out: Record<string, number> = {};
            for (const o of account.usable) if (!known.transports.has(o.name)) out[o.name] = PROHIBITIVE;
            return out;
        });
    }

    /** The items whose notes the pack holds and a crossing of the plan refuses with no bank stop before it. */
    private unbankedNotes(view: WalkView, r: PlanResponse, file: CrossingsFile): number[] {
        const out = new Set<number>();
        for (const leg of legsOf(r.steps)) {
            if (leg.stop?.kind === "bank") break;
            if (leg.stop?.kind === "hop")
                for (const id of refusedNotes(view, [this.specOf(leg.stop.name)], file)) out.add(id);
        }
        return [...out];
    }

    private specOf(name: string): CrossingSpec | undefined {
        const file = this.loaded?.file;
        return file && name in file.crossings ? file.crossings[name] : undefined;
    }

    private crossings(): Promise<Known> {
        this.known ??= Promise.all([this.deps.planner.serverTransports(), this.deps.planner.crossings()]).then(
            ([all, file]) => {
                this.loaded = {transports: new Map(all.map((t) => [t.id, t])), file};
                return this.loaded;
            },
        );
        return this.known;
    }

    private finish(): void {
        this.phase = {kind: "done"};
        this.generation++;
        this.snapshot = {...this.snapshot, state: "arrived", reason: null, route: null};
        this.notify();
    }

    private stop(reason: string): void {
        this.phase = {kind: "done"};
        this.generation++;
        this.planning = false;
        this.snapshot = {...this.snapshot, state: "stopped", reason, route: null};
        this.notify();
    }

    private emit(): void {
        if (this.phase.kind === "done") return;
        this.snapshot = {
            target: this.target,
            state: this.phase.kind,
            reason: null,
            route: this.remaining(),
            plan: this.plan,
            planFrom: this.planFrom,
        };
        this.notify();
    }

    private remaining(): WalkToStatus["route"] {
        if (this.legs.length === 0) return null;
        const out: {x: number; z: number; hop: boolean}[] = [];
        if (this.last) out.push({...this.last, hop: false});
        this.legs.forEach((leg, i) => {
            if (i < this.leg) return;
            const from = i === this.leg ? this.at + 1 : 0;
            const landing = i > this.leg && this.legs[i - 1].stop?.kind === "hop";
            leg.tiles.forEach((t, j) => {
                if (j >= from) out.push({x: t.x, z: t.z, hop: landing && j === 0});
            });
        });
        return out;
    }

    private notify(): void {
        for (const l of this.listeners) l();
    }
}

/** What the doors are read from: a view's scenery and boundaries. */
export type DoorView = Pick<WalkView, "scenery" | "boundaries">;

/**
 * The closed door or gate on the step from `a` to the adjacent `b`, a diagonal step's edges included, with the click
 * that opens it (DoorOps.open). A gate's footprint is its definition's, turned by its direction, as the client's own
 * collision places it (clientWorld.ts).
 */
export function closedDoor(
    view: DoorView,
    a: Tile,
    b: Tile,
    objectSize: WalkToDeps["objectSize"],
): Omit<Door, "edge"> | null {
    const dx = b.x - a.x;
    const dz = b.z - a.z;
    if ((dx === 0 && dz === 0) || Math.abs(dx) > 1 || Math.abs(dz) > 1) return null;
    const edges: [number, number, number, number][] =
        dx === 0 || dz === 0
            ? [[a.x, a.z, b.x, b.z]]
            : [
                  [a.x, a.z, a.x + dx, a.z],
                  [a.x, a.z, a.x, a.z + dz],
                  [a.x, a.z + dz, b.x, b.z],
                  [a.x + dx, a.z, b.x, b.z],
              ];
    for (const [ax, az, bx, bz] of edges) {
        const d = onEdge(view, ax, az, bx, bz, objectSize);
        if (d) return d;
    }
    const diagonals = dx !== 0 && dz !== 0 ? [b, {x: a.x + dx, z: a.z}, {x: a.x, z: a.z + dz}] : [b];
    for (const t of diagonals) {
        const d = diagonalDoorOn(view, t.x, t.z, objectSize);
        if (d) return d;
    }
    return null;
}

/**
 * False only where `closedDoor` finds no door: for a step from `a` to `b` none of whose tiles, nor those beside them,
 * has a free door's boundary or lies under a free gate. Made for the view as it is, with one pass over its scenery, it
 * spares `closedDoor`'s scenery scans on steps away from any door.
 */
export function doorsNear(view: DoorView, objectSize: WalkToDeps["objectSize"]): (a: Tile, b: Tile) => boolean {
    const gated = new Set<number>();
    for (const t of view.scenery.values()) {
        if (!FREE_GATES.has(t.id)) continue;
        const {w, h} = placed(objectSize(t.id), t.dir ?? 0);
        for (let x = t.x; x < t.x + w; x++) for (let z = t.y; z < t.y + h; z++) gated.add(tileKey(x, z));
    }
    return (a, b) => {
        for (let x = Math.min(a.x, b.x) - 1; x <= Math.max(a.x, b.x) + 1; x++) {
            for (let z = Math.min(a.z, b.z) - 1; z <= Math.max(a.z, b.z) + 1; z++) {
                if (gated.has(tileKey(x, z))) return true;
                for (let dir = 0; dir < 4; dir++) {
                    const wall = view.boundaries.get(tileKey(x, z) * 4 + dir);
                    if (wall && FREE_DOORS.has(wall.id)) return true;
                }
            }
        }
        return false;
    };
}

function onEdge(
    view: DoorView,
    ax: number,
    az: number,
    bx: number,
    bz: number,
    objectSize: WalkToDeps["objectSize"],
): Omit<Door, "edge"> | null {
    const wx = bx - ax === 1 ? ax + 1 : ax;
    const wz = bz - az === 1 ? az + 1 : az;
    const wdir = bz !== az ? 0 : 1;
    const wall = view.boundaries.get(tileKey(wx, wz) * 4 + wdir);
    if (wall && FREE_DOORS.has(wall.id)) return wallDoor(wall, wdir);
    const gate = gateOnEdge(view, wx, wz, wdir, objectSize);
    return gate ? gateDoor(gate, objectSize) : null;
}

function diagonalDoorOn(
    view: DoorView,
    x: number,
    z: number,
    objectSize: WalkToDeps["objectSize"],
): Omit<Door, "edge"> | null {
    for (let dir = 2; dir <= 3; dir++) {
        const wall = view.boundaries.get(tileKey(x, z) * 4 + dir);
        if (wall && FREE_DOORS.has(wall.id)) return wallDoor(wall, dir);
    }
    const gate = covering(view, x, z, objectSize);
    return gate && FREE_GATES.has(gate.id) && ((gate.dir ?? 0) & 1) === 1 ? gateDoor(gate, objectSize) : null;
}

function gateOnEdge(
    view: DoorView,
    wx: number,
    wz: number,
    wdir: number,
    objectSize: WalkToDeps["objectSize"],
): Thing | null {
    const free = (t: Thing | null) => (t && FREE_GATES.has(t.id) ? t : null);
    if (wdir === 1) {
        const east = free(covering(view, wx, wz, objectSize));
        if (east?.dir === 0) return east;
        const west = free(covering(view, wx - 1, wz, objectSize));
        return west?.dir === 4 ? west : null;
    }
    const north = free(covering(view, wx, wz, objectSize));
    if (north?.dir === 6) return north;
    const south = free(covering(view, wx, wz - 1, objectSize));
    return south?.dir === 2 ? south : null;
}

/** The scenery whose footprint covers the tile. */
function covering(view: DoorView, x: number, z: number, objectSize: WalkToDeps["objectSize"]): Thing | null {
    const anchored = view.scenery.get(tileKey(x, z));
    if (anchored) return anchored;
    for (const t of view.scenery.values()) {
        const {w, h} = placed(objectSize(t.id), t.dir ?? 0);
        if (x >= t.x && x < t.x + w && z >= t.y && z < t.y + h) return t;
    }
    return null;
}

function wallDoor(wall: Thing, dir: number): Omit<Door, "edge"> {
    return {
        key: `w${wall.x},${wall.y},${dir}`,
        target: {kind: "boundary", x: wall.x, z: wall.y, dir, id: wall.id},
        open: {kind: "boundary_command1", x: wall.x, z: wall.y, dir},
    };
}

function gateDoor(gate: Thing, objectSize: WalkToDeps["objectSize"]): Omit<Door, "edge"> {
    const dir = gate.dir ?? 0;
    return {
        key: `o${gate.x},${gate.y}`,
        target: {kind: "object", x: gate.x, z: gate.y, dir, id: gate.id, ...placed(objectSize(gate.id), dir)},
        open: {kind: "object_command1", x: gate.x, z: gate.y},
    };
}

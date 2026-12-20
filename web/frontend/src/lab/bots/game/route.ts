// `bot.route(x, y)`: the next step of the cheapest route to a tile, as the bot sees the world this tick, for
// `@fastrsc/library`'s walkTo to take; and an action's commands this tick, for the bot's commands on what it acts on
// (lab.ts). Both are the walker's step (walker.ts `step`, the walker's step.rs), as headless-bot-java's hosted bots walk
// and act: a navigator per bot, fed what its client sees each tick (stepView.ts), answering the commands to send: the
// walk with the door ahead clicked behind it, the crossing to take, the NPC blocking the way, a wait; for an action,
// the action itself where it goes (EngageOps.engageClick). The walker takes the route's crossings itself (cross.rs):
// each of its commands is one of the steps here, and a crossing whose tries keep ending the same way is no route that
// tick, which the script sees.
//
// A step is data: the script returns the command it names, or not. What the bot did is read back from its session
// (Followed): the last thing it acted on and when, the last menu it answered.
//
// `bot.route` keeps a navigator, its plan with it, for each of the last `ROUTES_KEPT` tiles asked. A kept tile asked
// again goes on along its plan, which the walker plans again itself where the bot leaves it; what it depends on
// changed (what the account's plans read, `Walker.key`; for "no route", the bot's tile) is a new plan. A tick makes one
// new plan at most: a tile asked after another's plan was bought that tick, whose step would plan too, is answered as
// a plan its price does not cover, a wait, and planned on a later tick. The walker's file is the world's, the same all
// its life.
//
// Where a lab bot's walking differs from a hosted bot's:
// - The view it is fed has no retreat (the server's "retreat" sound, which the lab's client does not read) and no
//   dialog flag.
// - The lab has no trade command, and no relog when its NPC view falls out of step with the server's.

import type {Npc} from "../../../world/own/view.ts";
import type {CrossingView} from "../../../world/play/crossings.ts";
import type {DoorView} from "../../../world/play/walkTo.ts";
import {CALL_NODE, HOST_COSTS, nearestUnits, ROUTE_PLAN, ROUTES_KEPT, walkerAllowance} from "../lang/costs.ts";
import {walkClear, walkFollows, type Flight} from "../lang/machine.ts";
import type {Realm} from "../lang/api.ts";
import type {Ref} from "../world.ts";
import {
    UNBOUNDED,
    type Account,
    type CrossAct,
    type CrossItem,
    type Door,
    type Engage,
    type StepCommand,
    type StepDoors,
    type WalkNpcs,
    type Walker,
} from "./walker.ts";

export interface Tile {
    x: number;
    y: number;
}

/** The click a crossing's command after a walk is, where it rides the walk: a scenery's or a boundary's command. */
function rides(c: StepCommand | undefined): {door: Door; op: 1 | 2} | null {
    if (c?.k !== "cross") return null;
    const a = c.act;
    if (a.k === "wall") return {door: {kind: "wall", x: a.x, y: a.y, dir: a.dir}, op: a.op};
    if (a.k === "scenery") return {door: {kind: "scenery", x: a.x, y: a.y}, op: a.op};
    return null;
}

/** A door's ref, and its command `op` by its def, "" where it is not in view. */
function clicked(v: RouteView, door: Door, op: 1 | 2): {target: Ref; command: string} {
    if (door.kind === "wall") {
        const t = v.view.boundaries.get(tileKey(door.x, door.y) * 4 + (door.dir & 3));
        return {target: v.ref.wall(door.x, door.y, door.dir), command: t ? v.command("wall", t.id, op) : ""};
    }
    const t = v.view.scenery.get(tileKey(door.x, door.y));
    return {target: v.ref.scenery(door.x, door.y), command: t ? v.command("scenery", t.id, op) : ""};
}

/** A crossing's command as a route's step. */
function crossStep(v: RouteView, a: CrossAct): Step {
    const item = (i: CrossItem) => (i.worn ? v.ref.worn(i.slot) : v.ref.slot(i.slot));
    const npcId = (index: number) => {
        const n = v.view.npcs.find((m) => m.index === index);
        if (n === undefined)
            throw new Error(`a crossing's command on NPC ${String(index)}, which the bot does not see`);
        return n.id;
    };
    switch (a.k) {
        case "wall":
            return {kind: "interact", ...clicked(v, {kind: "wall", x: a.x, y: a.y, dir: a.dir}, a.op), op: a.op};
        case "scenery":
            return {kind: "interact", ...clicked(v, {kind: "scenery", x: a.x, y: a.y}, a.op), op: a.op};
        case "useOnWall":
            return {kind: "use", item: item(a.item), on: v.ref.wall(a.x, a.y, a.dir)};
        case "useOnScenery":
            return {kind: "use", item: item(a.item), on: v.ref.scenery(a.x, a.y)};
        case "useOnNpc":
            return {kind: "use", item: item(a.item), on: v.ref.npc(a.npc)};
        case "npcCommand":
            return {
                kind: "interact",
                target: v.ref.npc(a.npc),
                command: v.command("npc", npcId(a.npc), a.op),
                op: a.op,
            };
        case "talk":
            return {kind: "talk", npc: v.ref.npc(a.npc)};
        case "answer":
            return {kind: "answer", option: a.option};
        case "wear":
            return {kind: "equip", item: v.ref.slot(a.slot)};
        case "unwear":
            return {kind: "unequip", item: item(a.item)};
        case "castSelf":
            return {kind: "cast", spell: a.spell, on: null};
        case "castScenery":
            return {kind: "cast", spell: a.spell, on: v.ref.scenery(a.x, a.y)};
        case "itemCommand": {
            const r = item(a.item);
            const held = a.item.worn
                ? v.view.client.equipment.get(a.item.slot)
                : v.view.client.inventory.at(a.item.slot);
            if (held === undefined) throw new Error(`a crossing's command of item slot ${String(a.item.slot)}, empty`);
            return {kind: "itemCommand", item: r, command: v.command("item", held.id, 1), n: 0};
        }
    }
}

/**
 * A route the bot cannot follow, which is its script's to deal with: the script stops on it, saying why (LabBot.step).
 * Nothing falls back to another planner.
 */
export class RouteError extends Error {}

/** What a world's bots route with: the realm's walker; else why there is none. */
export type RouteSource = {planner: Walker} | string;

/** A world's without a walker of its own given. */
export const NO_ROUTES = "no walker in this world";

/** A step of a route: the command that takes it, or `wait`. `op` is the command's number, 1 or 2. */
export type Step =
    /** The tiles walked, and the door ahead clicked with the walk. */
    | {kind: "walk"; tiles: Tile[]; door: Ref | null; command: string; op: 1 | 2}
    /** An NPC holds the walk's next tile, with no way round: the bot sends nothing. `id` its def's. */
    | {kind: "npcBlocking"; npc: Ref; id: number}
    | {kind: "interact"; target: Ref; command: string; op: 1 | 2}
    | {kind: "talk"; npc: Ref}
    | {kind: "use"; item: Ref; on: Ref}
    | {kind: "equip"; item: Ref}
    | {kind: "unequip"; item: Ref}
    /** A spell cast on the bot itself (`on` null) or on scenery. */
    | {kind: "cast"; spell: number; on: Ref | null}
    /** The item's `n`th command, from 0, named `command`. */
    | {kind: "itemCommand"; item: Ref; command: string; n: number}
    | {kind: "answer"; option: number}
    | {kind: "wait"};

/** An action's commands this tick: the route's steps toward where it is taken, and the action itself (`fire`). */
export type Engaged = Step | {kind: "fire"};

/**
 * The walker's navigators a bot keeps for actions, each its own route: taking an action, and taking a crossing's own
 * action on the way to another's. `bot.route`'s tiles have theirs (`Navigator.route`).
 */
export type Purpose = "act" | "cross";

/** What the route reads of the bot's session beyond its client. */
export interface Acted {
    /** What it last acted on, and the tick. */
    acted: Ref | null;
    actedAt: number;
    /** The last menu it answered, and the tick. */
    answered: {menu: readonly string[]; at: number} | null;
}

/** What the route reads of the bot this tick. */
export interface RouteView {
    tick: number;
    realm: Realm;
    self: Tile;
    view: DoorView & CrossingView & {readonly npcs: readonly Npc[]};
    menu: readonly string[] | null;
    followed: Acted;
    /** The world's tick, in ms. */
    tickMs: number;
    /** The script's walk in flight, and whether the bot took a step this tick (machine.ts `walkCut`). */
    flight: Flight | null;
    walking: boolean;
    /**
     * Whether it fights; and the shut doors and gates in view (x, y, width, height each) and the tiles of the NPCs
     * that block the bot, by `blocks` of its base levels.
     */
    fighting: boolean;
    ahead: (
        doors: StepDoors,
        blocks: (base: readonly number[]) => (id: number) => boolean,
    ) => {doors: Int32Array; bodies: Int32Array};
    account: () => Account;
    /** What the walker reads of the bot this tick, its view's bytes (stepView.ts). */
    seen: () => Uint8Array;
    /** What the walker reads of the world's NPCs. */
    npcs: WalkNpcs;
    /** A scenery's, a wall's, an NPC's or an item's command `n`, from 1, by its def. */
    command: (kind: "scenery" | "wall" | "npc" | "item", id: number, n: number) => string;
    ref: {
        scenery: (x: number, y: number) => Ref;
        wall: (x: number, y: number, dir: number) => Ref;
        npc: (index: number) => Ref;
        slot: (slot: number) => Ref;
        worn: (slot: number) => Ref;
    };
}

const same = (a: Tile, b: Tile) => a.x === b.x && a.y === b.y;
/** A tile's key among `bot.route`'s goals. */
const goalOf = (t: Tile) => `${String(t.x)},${String(t.y)}`;
const tileKey = (x: number, y: number) => x * 65536 + y;

/**
 * A purpose's navigator in the walker (0 until made), its last answer, by tick and goal, with its route's ticks, and
 * the crossings it has said are stuck on its walk.
 */
interface Kept {
    bot: number;
    memo: {tick: number; goal: string; answer: Engaged[] | null; ticks: number} | null;
    stuck: Set<string>;
}

/**
 * A tile's navigator for `bot.route`, and what its plan was made for: the account's key, and for none the bot's tile.
 * Where its last step answered a walk along the stretch its walk holds and no more, `held`: the stretch (walker.ts
 * `path`), the step answered, which walks all of it, and the tick.
 */
interface Goal extends Kept {
    key: string;
    none: string | null;
    /** What its no route lacks (`Walker.lacking`), kept with it. */
    lacks: string | null;
    held: {serial: number; at: number; tiles: Int32Array; step: Step; tick: number} | null;
}

/**
 * `bot.route`'s answer: the step, null for no route; whether a navigator stepped, which the host charges with the
 * walker's `work` in the step (costs.ts `routeStepUnits`), unless the step `bought` a new plan, whose flat price is all
 * the call costs; whether the step is a stretch `held`, answered again with no step while the bot follows it
 * (`stretchKey`).
 */
export interface Routed {
    step: Step | null;
    /** What a no route lacks, where a gate decided it: the way it needs, named. */
    lacks: string | null;
    stepped: boolean;
    bought: boolean;
    held: boolean;
    work: number;
}

/** A new "no route" of `bot.route`'s: the tick, the ends, and the account planned for with its plans' key. */
export interface NoRoute {
    tick: number;
    /** What it lacks (`Routed.lacks`). */
    lacks: string | null;
    from: Tile;
    to: Tile;
    key: string;
    account: Account;
}

/**
 * The walker's work a bot may spend this tick (budget.ts): `allow` before each step, what its tick has left; after it
 * `spent`, the new plans' flat prices the step took of that, and whether it left a plan waiting for its price.
 */
export interface WorkBudget {
    allow(): number;
    spent(priced: number, waiting: boolean): void;
}

/** A bot's routes: its walker's navigators (`Purpose`), made on first use. Freed by `close`. */
export class Navigator {
    readonly walker: Walker;
    /** The work its navigators' steps spend together this tick; null for each its own share (ffi.rs BOT_SHARE). */
    budget: WorkBudget | null = null;
    /** Where it says what the bot's log shows: a crossing stuck. */
    say: (text: string) => void = () => undefined;
    /**
     * Told of each new "no route" `route` answers, for the lab's hint (lab.ts `RouteHint`): what it was planned for. It
     * reads what the step read, charges nothing and answers nothing.
     */
    noRoute: (failed: NoRoute) => void = () => undefined;
    private readonly kept = new Map<Purpose, Kept>();
    /** `bot.route`'s tiles' navigators, the least recently asked first. */
    private readonly goals = new Map<string, Goal>();
    /** For a test: a tick a stretch is followed steps its navigator too, which must walk on along it; how many did. */
    check = false;
    followedChecked = 0;
    revised = 0;
    /** The steps that found a blocking body on the walk ahead, those that walked round it, and those that named it. */
    readonly bodies = {ahead: 0, detours: 0, named: 0};
    /** The steps that bought a new plan. */
    private priced = 0;
    /** The last tick a step of `bot.route`'s bought a new plan in. */
    private boughtAt = -1;

    constructor(walker: Walker) {
        this.walker = walker;
    }

    close(): void {
        for (const k of [...this.kept.values(), ...this.goals.values()]) if (k.bot !== 0) this.walker.freeBot(k.bot);
        this.kept.clear();
        this.goals.clear();
    }

    /**
     * What a tile's "no route" stands on, with the bot's tile: while both are as they were, `route` answers it again
     * without a step. Nothing here changes but in `route`.
     */
    plansKey(v: RouteView): string {
        return this.walker.key(v.account());
    }

    /**
     * The next step to `to` this tick, the same however often asked in it; null for no route. Once a step bought a new
     * plan this tick, another tile's that would plan too waits (`stepped`'s `oneBought`).
     */
    route(v: RouteView, to: Tile): Routed {
        const goal = goalOf(to);
        let g = this.goals.get(goal);
        if (g !== undefined) {
            // The most recently asked last.
            this.goals.delete(goal);
            this.goals.set(goal, g);
        }
        if (g?.memo?.tick === v.tick) {
            const step = this.only(g.memo.answer);
            const lacks = step === null ? g.lacks : null;
            return {step, lacks, stepped: false, bought: false, held: g.held !== null, work: 0};
        }
        const account = v.account();
        const key = this.walker.key(account);
        const at = `${String(v.self.x)},${String(v.self.y)}`;
        if (g?.key === key && g.none === at)
            return {step: null, lacks: g.lacks, stepped: false, bought: false, held: false, work: 0};
        // The stretch its last step answered, the bot following it: the same step, and no step of the navigator.
        if (g?.held && g.key === key && this.following(g.held, v)) {
            if (this.check) this.checked(g, v, to);
            return {step: g.held.step, lacks: null, stepped: false, bought: false, held: true, work: 0};
        }
        if (g === undefined) {
            const oldest = this.goals.size >= ROUTES_KEPT ? this.goals.entries().next().value : undefined;
            if (oldest !== undefined) {
                if (oldest[1].bot !== 0) this.walker.freeBot(oldest[1].bot);
                this.goals.delete(oldest[0]);
            }
            g = {bot: 0, memo: null, stuck: new Set(), key, none: null, lacks: null, held: null};
            this.goals.set(goal, g);
        }
        if (g.key !== key) g.stuck.clear();
        g.key = key;
        // The call's own cost is charged already (costs.ts `CALL_NODE`, `HOST_COSTS.route`): a new plan's price is the
        // call's all.
        const before = this.priced;
        const work0 = this.walker.work();
        const answer = this.stepped(g, v, goal, {tile: to}, CALL_NODE + HOST_COSTS.route, this.boughtAt === v.tick);
        const work = this.walker.work() - work0;
        if (this.priced > before) this.boughtAt = v.tick;
        g.none = answer === null ? at : null;
        g.lacks = answer === null ? this.walker.lacking(g.bot, account, v.realm) : null;
        if (answer === null) this.noRoute({tick: v.tick, from: {...v.self}, to: {...to}, key, account, lacks: g.lacks});
        g.held = this.stretch(g, answer, v.tick);
        if (g.held && g.memo) g.memo.answer = [g.held.step];
        return {
            step: g.held?.step ?? this.only(answer),
            lacks: g.lacks,
            stepped: true,
            bought: this.priced > before,
            held: g.held !== null,
            work,
        };
    }

    /**
     * The stretch `g`'s walk holds, where `answer`, its step's, is a walk along it from the bot's place on it and no
     * more: answered as a walk of the whole stretch, which a walk command goes on along from where the bot stands
     * (machine.ts `walkCut`), so the answer stays the same while the stretch does.
     */
    private stretch(g: Goal, answer: Engaged[] | null, tick: number): Goal["held"] {
        const [s] = answer ?? [];
        if (answer?.length !== 1 || s.kind !== "walk" || s.door !== null || s.tiles.length === 0) return null;
        const path = this.walker.path(g.bot);
        if (path === null) return null;
        const from = path.at + 1;
        if (2 * (from + s.tiles.length) > path.tiles.length) return null;
        for (let i = 0; i < s.tiles.length; i++) {
            if (path.tiles[2 * (from + i)] !== s.tiles[i].x || path.tiles[2 * (from + i) + 1] !== s.tiles[i].y) {
                return null;
            }
        }
        const tiles: Tile[] = [];
        for (let i = 0; i < path.tiles.length; i += 2) tiles.push({x: path.tiles[i], y: path.tiles[i + 1]});
        return {...path, step: {kind: "walk", tiles, door: null, command: "", op: 1}, tick};
    }

    /**
     * Whether the bot follows the stretch, and its navigator's step would walk on along it: nothing it acts on lies
     * ahead (a shut door by its next steps, an NPC on the walk it sent), and the bot does not fight, which it yields in.
     */
    private following(held: NonNullable<Goal["held"]>, v: RouteView): boolean {
        if (v.fighting || !walkFollows(held.tiles, held.at, v.self.x, v.self.y, v.flight, v.walking)) return false;
        const {doors, bodies} = v.ahead(this.walker.doorsOf, (base) => this.walker.blocks(v.npcs, base));
        return walkClear(held.tiles, v.self.x, v.self.y, doors, bodies);
    }

    /**
     * What the answer to `to` stands on, where it is a stretch held: the stretch, while it was answered this tick or
     * the bot follows it, so that `route` answers it again; else the tick, each tick's answer its own.
     */
    stretchKey(v: RouteView, to: Tile): unknown {
        const goal = goalOf(to);
        const g = this.goals.get(goal);
        const h = g?.held;
        if (!g || !h || g.key !== this.walker.key(v.account())) return v.tick;
        if (h.tick !== v.tick && !this.following(h, v)) return v.tick;
        return [goal, g.key, g.bot, h.serial];
    }

    /**
     * The navigator stepped all the same on a tick its stretch is followed: its step must be a walk along the stretch
     * it holds and no more, as the step followed was. Counted apart where that walk's tiles are others than the walk
     * in flight's from the bot's next tile on (`revised`): the navigator reads its stretch again as it passes its
     * route's points, which only its own step knows.
     */
    private checked(g: Goal, v: RouteView, to: Tile): void {
        const held = g.held;
        const flight = v.flight;
        // A copy of the goal's navigator steps (walker.ts `cloneBot`), its own as the run left it: the check observes,
        // charging nothing and changing nothing.
        const copy: Goal = {...g, bot: this.walker.cloneBot(g.bot), stuck: new Set(g.stuck)};
        let answer: Engaged[] | null;
        let now: Goal["held"];
        try {
            answer = this.stepsOf(v, copy, this.walker.step(copy.bot, v.account(), v.seen(), v.npcs, {tile: to}));
            now = this.stretch(copy, answer, v.tick);
        } finally {
            this.walker.freeBot(copy.bot);
        }
        if (!held || !flight || !now) {
            const at = `${String(v.self.x)},${String(v.self.y)}`;
            throw new Error(`followed at ${at}, where the navigator's step is ${JSON.stringify(answer).slice(0, 300)}`);
        }
        let at = held.at;
        while (held.tiles[2 * at] !== v.self.x || held.tiles[2 * at + 1] !== v.self.y) at++;
        const end = flight.from + flight.tiles.length / 2;
        let same = true;
        for (let i = at + 1; i < end && same; i++) {
            const k = 2 * (now.at + i - at);
            same = now.tiles[k] === held.tiles[2 * i] && now.tiles[k + 1] === held.tiles[2 * i + 1];
        }
        this.followedChecked++;
        if (!same) this.revised++;
    }

    private only(steps: Engaged[] | null): Step | null {
        if (steps === null) return null;
        const [s] = steps;
        if (steps.length !== 1 || s.kind === "fire") throw new Error(`a route's step of ${JSON.stringify(steps)}`);
        return s;
    }

    /**
     * The commands that take the action `e` this tick (the walker's engage), the same however often asked in it, on
     * `purpose`'s navigator: the route's steps toward where it is taken, and the action where it goes; null for no
     * route, or the target not in view.
     */
    engage(v: RouteView, e: Engage, purpose: "act" | "cross" = "act"): Engaged[] | null {
        return this.asked(v, purpose, JSON.stringify(e), {engage: e});
    }

    private asked(v: RouteView, purpose: Purpose, goal: string, ask: {engage: Engage}): Engaged[] | null {
        let k = this.kept.get(purpose);
        if (k === undefined) {
            k = {bot: 0, memo: null, stuck: new Set()};
            this.kept.set(purpose, k);
        }
        if (k.memo?.tick === v.tick && k.memo.goal === goal) return k.memo.answer;
        if (k.memo?.goal !== goal) k.stuck.clear();
        return this.stepped(k, v, goal, ask);
    }

    /**
     * `k`'s navigator's step this tick toward `goal`, kept as its last answer. `oneBought`: a new plan was bought this
     * tick already, so that this step plans none, and waits where it would.
     */
    private stepped(
        k: Kept,
        v: RouteView,
        goal: string,
        ask: {tile: Tile} | {engage: Engage},
        /** What the bot has paid toward a new plan's price already. */
        paid = 0,
        oneBought = false,
    ): Engaged[] | null {
        if (k.bot === 0) k.bot = this.walker.bot(v.tickMs);
        const budget = this.budget;
        // An allowance below a new plan's price plans nothing.
        const cap = oneBought ? ROUTE_PLAN - 1 : UNBOUNDED - 1;
        if (budget) this.walker.allow(k.bot, walkerAllowance(Math.min(cap, Math.floor(budget.allow()) + paid)));
        else if (oneBought) this.walker.allow(k.bot, walkerAllowance(cap));
        const before = this.walker.bodies(k.bot);
        const commands = this.walker.step(k.bot, v.account(), v.seen(), v.npcs, ask);
        const after = this.walker.bodies(k.bot);
        this.bodies.ahead += after.ahead - before.ahead;
        this.bodies.detours += after.detours - before.detours;
        if (commands.some((c) => c.k === "npcBlocking")) this.bodies.named++;
        if (!budget && oneBought) this.walker.allow(k.bot, UNBOUNDED);
        if (budget) {
            const priced = nearestUnits(this.walker.spent(k.bot));
            if (priced > 0) this.priced++;
            budget.spent(Math.max(0, priced - paid), this.walker.pending(k.bot) && !oneBought);
        }
        const answer = this.stepsOf(v, k, commands);
        k.memo = {tick: v.tick, goal, answer, ticks: this.walker.ticks(k.bot)};
        return answer;
    }

    /**
     * The steps the walker's commands `cs` name: a walk and the door clicked behind it one step, as a crossing's click
     * behind its walk; a crossing's command alone where it goes behind no walk, or on an NPC, which the bot's action
     * walks to itself; null for no route. A crossing stuck, which the walker tries on, is a wait, said once a walk.
     */
    private stepsOf(v: RouteView, k: Kept, cs: StepCommand[]): Engaged[] | null {
        const out: Engaged[] = [];
        for (let i = 0; i < cs.length; i++) {
            const c = cs[i];
            switch (c.k) {
                case "walk": {
                    const next = cs.at(i + 1);
                    const door = next?.k === "click" ? {door: next.door, op: 1 as const} : rides(next);
                    if (door) i++;
                    if (door || next?.k !== "cross") {
                        out.push(this.walked(v, c.tiles, door?.door ?? null, door?.op ?? 1));
                    }
                    break;
                }
                case "click":
                    out.push(this.walked(v, [], c.door, 1));
                    break;
                case "fire":
                    out.push({kind: "fire"});
                    break;
                case "cross":
                    out.push(crossStep(v, c.act));
                    break;
                case "take":
                    // One of the few the walker's step does not take itself (cross.rs: bespoke, or its own code).
                    throw new RouteError(
                        `the route goes through ${c.transport.name}, which bots cannot take yet: walk to it and cross it in the script`,
                    );
                case "stuck":
                    if (!k.stuck.has(c.transport.name)) {
                        k.stuck.add(c.transport.name);
                        this.say(`${c.transport.name}: stuck, tried on: ${c.why}.`);
                    }
                    out.push({kind: "wait"});
                    break;
                case "noRoute":
                    return null;
                case "npcBlocking":
                    out.push({kind: "npcBlocking", npc: v.ref.npc(c.npc), id: c.id});
                    break;
                case "wait":
                    out.push({kind: "wait"});
                    break;
                case "arrived":
                    out.push({kind: "walk", tiles: [{...v.self}], door: null, command: "", op: 1});
                    break;
            }
        }
        return out;
    }

    /**
     * A walk of the step's: its tiles, its door clicked behind it by its command `op`; a click alone with no tiles, a
     * wait with neither.
     */
    private walked(v: RouteView, tiles: Tile[], door: Door | null, op: 1 | 2): Step {
        if (door === null) {
            return tiles.length === 0 ? {kind: "wait"} : {kind: "walk", tiles, door: null, command: "", op};
        }
        const {target, command} = clicked(v, door, op);
        return tiles.length === 0
            ? {kind: "interact", target, command, op}
            : {kind: "walk", tiles, door: target, command, op};
    }

    /**
     * The route's ticks from where the bot stands to `to`, walking a tile a tick, its transports' times added: of the
     * route its step this tick walks (ffi.rs walk_bot_ticks), planned within the bot's allowance; NaN while it is
     * planned, or for no route.
     */
    ticks(v: RouteView, to: Tile): number {
        if (same(v.self, to)) return 0;
        const r = this.route(v, to);
        if (r.step === null) return NaN;
        const g = this.goals.get(goalOf(to));
        const ticks = g?.memo?.ticks ?? NaN;
        if (!g?.held || g.memo?.tick === v.tick) return ticks;
        // Following the stretch since its step: a tile a tick walked of it.
        let at = g.held.at;
        while (
            2 * at < g.held.tiles.length &&
            (g.held.tiles[2 * at] !== v.self.x || g.held.tiles[2 * at + 1] !== v.self.y)
        )
            at++;
        return ticks - (at - g.held.at);
    }
}

// The lab's world: the real game's world (module.ts) with its lab bots, each a real session (client.ts) whose script
// runs on what its client knows (facts.ts) and whose commands go to the world as the stock client's packets. A tick:
// each script runs and its packets are sent, the world ticks, and each client reads what the world wrote to it.
import {ViewTables} from "./viewTables.ts";
import type {Thing} from "../../../world/own/view.ts";
import type {Collision} from "../../../world/play/collision.ts";
import {HEARTBEAT_MS, heartbeatPacket} from "../../../world/play/encode.ts";
import type {ClientFlags, Command} from "../../../world/stock/model.ts";
import {itemId} from "../gamedata/index.ts";
import {hostOf} from "../lang/host.ts";
import type {Realm} from "../lang/api.ts";
import {BUDGET} from "../lang/costs.ts";
import type {Compiled} from "../lang/ir.ts";
import type {StaffEdit} from "../../../staff/api.ts";
import {aside, changed, profiled, tick, Trapped, walkCut, type Changed, type Flight} from "../lang/machine.ts";
import type {Host, Meter, State, TickResult} from "../lang/value.ts";
import type {Packet, Ref} from "../world.ts";
import {LabClient, loginFrame} from "./client.ts";
import {clientView, Refs, routeViewOf, type Followed} from "./facts.ts";
import {
    Navigator,
    NO_ROUTES,
    RouteError,
    type NoRoute,
    type RouteSource,
    type Step,
    type Tile,
    type WorkBudget,
} from "./route.ts";
import {Budget, cpuText, spentIn, TICK_LIMIT, USE_KEPT, type TickUse} from "./budget.ts";
import {rangedRadius} from "./ranged.ts";
import {stateOf, type AccountState, type Act, type Engage, type Target} from "./walker.ts";
import type {ServerTraits, WorldExports} from "./module.ts";
import type {Respawning} from "./protocol.ts";

/** A game tick, ms. */
export const TICK_MS = 640;

/** A character the lab sets up before its login (the sandbox's `Character`): where it stands, its levels and items. */
export interface Setup {
    name: string;
    password?: string;
    /** The group: 10 a player's, 1 an admin's. */
    group?: number;
    x: number;
    y: number;
    /** By skill index. */
    levels?: Record<number, number>;
    /** Item ids and amounts, an inventory item worn when `w`: in the equipment tab of a world with one. */
    inventory?: {id: number; amount: number; w?: boolean}[];
    bank?: {id: number; amount: number}[];
}

function characterText(s: Setup, password: string): string {
    const items = (xs: {id: number; amount: number; w?: boolean}[]) =>
        xs.map((i) => `${i.id}:${i.amount}${i.w ? ":w" : ""}`).join(",");
    return [
        `username=${s.name}`,
        `password=${password}`,
        `group=${s.group ?? 10}`,
        `x=${s.x}`,
        `y=${s.y}`,
        `level=${Object.entries(s.levels ?? {})
            .map(([k, v]) => `${k}:${v}`)
            .join(",")}`,
        `inventory=${items(s.inventory ?? [])}`,
        `bank=${items(s.bank ?? [])}`,
    ].join("\n");
}

/**
 * A bot script, compiled, with its state: its top-level variables, which it changes as it runs. The runtime holds them
 * (lang/machine.ts); `state` and `consts` are what they read as.
 */
export interface Script {
    program: Compiled;
    state: State;
    consts: State;
}

/**
 * The read that makes a tick run its script again (machine.ts `changed`), in words: a fact by its name, "x of a npc"
 * for one of something seen; a command by its name; null for none.
 */
function changedRead(c: Changed | null): string | null {
    if (c === null) return null;
    if (c === "inputs") return "too many reads";
    if ("command" in c) return words(c.command);
    const fact = words(c.fact.replace(/\..*$/, ""));
    return c.on === null ? fact : `${fact} of a ${c.on === "ground" ? "ground item" : c.on}`;
}

const words = (name: string): string => name.replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase();

/** What a bot's log and its code say of a tick stopped at its limit. */
export const OUT_OF_CPU = `Out of CPU: resumes at ${cpuText(TICK_LIMIT)}`;
/** The ticks between two lines of a bot's log saying its ticks are skipped. */
const SKIP_SAID = 100;
/** The route hints a bot keeps, the latest; and the goals whose last hint it remembers. */
const HINTS_KEPT = 64;

/**
 * What a "no route" of `bot.route`'s was answered for, kept for the lab's Route panel to plan again (its hint in the
 * log): the tick, the ends, and the account the walker read then.
 */
export interface RouteHint {
    tick: number;
    from: Tile;
    to: Tile;
    state: AccountState;
}

const at = (t: Tile) => `(${String(t.x)}, ${String(t.y)})`;

export interface LogLine {
    tick: number;
    /** Its place among every line logged. */
    n: number;
    text: string;
    /** A server message the client shows; else the lab's own note. */
    server: boolean;
    /** A "no route" whose hint the bot keeps by this line's `n` (`LabBot.hints`): its ends. */
    hint?: {from: Tile; to: Tile};
}

/** One character in the lab's world, its client and what the lab follows of it. */
export class LabBot {
    readonly client: LabClient;
    readonly refs = new Refs();
    readonly followed: Followed;
    log: LogLine[] = [];
    logged = 0;
    /** The route hints of its log's lines, by line (`LogLine.hint`), the oldest first. */
    readonly hints = new Map<number, RouteHint>();
    /** By goal, what its last hint was answered on: the bot's tile and the account's plans' key. */
    private readonly hinted = new Map<string, string>();
    /** Run every tick, not only when something read changed: for checking the two agree. */
    always = false;
    /**
     * Recent ticks, `USE_KEPT` as `uses`: what changed to evaluate again, or null when nothing did and the tick was
     * skipped; `out` for one passed over for want of CPU (budget.ts).
     */
    evals: {tick: number; why: string | null; out?: true}[] = [];
    /** The latest click the bot made on the world: on a tile to walk there, or on something to act on it. */
    click: {x: number; y: number; kind: "walk" | "act"; seq: number} | null = null;
    warnings: string[] = [];
    /** What its last ticks took of the world's bucket (budget.ts), the latest last, `USE_KEPT` at most. */
    uses: TickUse[] = [];
    /** The tick its log last said a tick was skipped for want of anything in the bucket: said once in `SKIP_SAID` ticks. */
    private starved = -Infinity;
    run: TickResult | null = null;
    /** The profile of `run` (machine.ts `profiled`), while ticks keep one. */
    profile: Uint8Array | null = null;
    runFor: Script | null = null;
    stopped: string | null = null;
    /** Resumed since its stop, or its last tick undone: its next tick runs the script, whatever it read. */
    private resumed = false;
    /** What the tick under way has left of its limit once its script has run or been passed over; null until then. */
    left: number | null = null;
    /** Sitting out since a tick stopped at its limit, until its bucket holds a whole tick's again (budget.ts). */
    out = false;
    /** The commands of the run, sent again each tick nothing it read changed. */
    private sending: Packet[] = [];
    private lastAt: {x: number; y: number} | null = null;
    /** The script's walk command made last, and what of its tiles it holds: its flight once sent. */
    private cut: {command: Command; flight: Flight} | null = null;
    private still = 0;
    private damageTick = -1;

    constructor(client: LabClient, routes: RouteSource = NO_ROUTES) {
        this.client = client;
        this.followed = {
            rounds: 0,
            walkingTo: null,
            movedAt: 0,
            acted: null,
            actedAt: -Infinity,
            answered: null,
            walkSent: null,
            attackSentAt: -1,
            flight: null,
            steppedAt: -1,
            routes: typeof routes === "string" ? routes : new Navigator(routes.planner),
        };
        if (typeof this.followed.routes !== "string") {
            this.followed.routes.say = (text) => this.note(text);
            this.followed.routes.noRoute = (r) => this.noRoute(r);
        }
    }

    /** A "no route" logged with its hint, once for its ends and the account's key while they stay. */
    private noRoute(r: NoRoute): void {
        const goal = `${String(r.to.x)},${String(r.to.y)}`;
        const on = `${String(r.from.x)},${String(r.from.y)} ${r.key}`;
        if (this.hinted.get(goal) === on) return;
        this.hinted.delete(goal);
        this.hinted.set(goal, on);
        this.hints.set(this.logged, {tick: r.tick, from: r.from, to: r.to, state: stateOf(r.account)});
        for (const m of [this.hinted, this.hints] as Map<unknown, unknown>[])
            for (const k of m.keys()) {
                if (m.size <= HINTS_KEPT) break;
                m.delete(k);
            }
        const lacks = r.lacks === null ? "" : `: lacks ${r.lacks}`;
        this.note(`No route from ${at(r.from)} to ${at(r.to)}${lacks}`, false, {from: r.from, to: r.to});
    }

    get tick(): number {
        return this.client.tick;
    }

    /** The bot gone: its walker's navigators freed. */
    close(): void {
        if (typeof this.followed.routes !== "string") this.followed.routes.close();
    }

    /** The walker's work its routes may spend this tick, together; null for each navigator its own share. */
    budget(b: WorkBudget | null): void {
        if (typeof this.followed.routes !== "string") this.followed.routes.budget = b;
    }

    note(text: string, server = false, hint?: LogLine["hint"]): void {
        const line: LogLine = {tick: this.client.tick, n: this.logged++, text, server};
        if (hint) line.hint = hint;
        this.log.push(line);
        if (this.log.length > 400) this.log.splice(0, this.log.length - 400);
    }

    /**
     * What the client read last, followed: its messages, its walk and its fight; read `between` ticks, only a move
     * counts, as no tick passed standing still or fighting.
     */
    heard(between = false): void {
        const c = this.client;
        for (const h of c.heardLast) this.note(h.from === null ? h.text : `${h.from}: ${h.text}`, true);
        const v = c.view;
        if (v === null) return;
        const me = v.self;
        const moved = this.lastAt?.x !== me.x || this.lastAt.y !== me.y;
        if (between && !moved) return;
        if (moved && this.lastAt && Math.max(Math.abs(this.lastAt.x - me.x), Math.abs(this.lastAt.y - me.y)) === 1)
            this.followed.steppedAt = c.tick;
        this.lastAt = {x: me.x, y: me.y};
        this.still = moved ? 0 : this.still + 1;
        const to = this.followed.walkingTo;
        if (to && ((to.x === me.x && to.y === me.y) || this.still >= 2)) this.followed.walkingTo = null;
        const hit = v.playerMarks.get(me.index)?.damage;
        if (moved) this.followed.movedAt = c.tick;
        if (me.sprite < 8) this.followed.rounds = 0;
        else if (hit && hit.tick !== this.damageTick && hit.tick === v.tick) this.followed.rounds++;
        if (hit) this.damageTick = hit.tick;
    }

    private evaluated(e: LabBot["evals"][number]): void {
        this.evals.push(e);
        if (this.evals.length > USE_KEPT) this.evals.splice(0, this.evals.length - USE_KEPT);
    }

    /** A tick's use of the budget, kept. */
    used(u: TickUse): void {
        // A tick passed over for want of CPU is among the recent ticks as one the script ran in is.
        if (u.skipped) this.evaluated({tick: u.tick, why: null, out: true});
        this.uses.push(u);
        if (this.uses.length > USE_KEPT) this.uses.splice(0, this.uses.length - USE_KEPT);
        if (u.skipped && !u.out && u.tick - this.starved >= SKIP_SAID) {
            this.starved = u.tick;
            this.note("⚠ Bucket empty: ticks skipped until it refills");
        }
    }

    /** Whether a tick of its script would do anything: logged in and not stopped. */
    get stepping(): boolean {
        return !this.stopped && this.client.loggedIn;
    }

    /**
     * The script's tick: it runs if something it read or a variable it keeps changed, else its last run's commands.
     * The run, when it ran.
     */
    step(
        script: Script,
        send: (bytes: Uint8Array) => void,
        host: (h: Host) => Host = (h) => h,
        /** What the tick may take (budget.ts), and whether one that would take more stops the script for good. */
        limit = BUDGET,
        last = true,
    ): TickResult | null {
        this.left = null;
        try {
            return this.stepped(script, send, host, limit, last);
        } catch (e) {
            // A route the bot cannot follow stops its script as a fault of its own does; anything else is the lab's.
            if (!(e instanceof RouteError)) throw e;
            this.stopped = `Error: ${e.message}`;
            this.note(this.stopped);
            return null;
        }
    }

    private stepped(
        script: Script,
        send: (bytes: Uint8Array) => void,
        host: (h: Host) => Host,
        limit: number,
        last: boolean,
    ): TickResult | null {
        if (this.stopped || !this.client.loggedIn) return null;
        const c = this.client;
        const v = clientView(c, this.refs, this.followed);
        let why: string | null;
        if (!this.run) why = "start";
        else if (this.resumed) why = "resumed";
        else if (this.runFor !== script) why = "program";
        else if (this.run.changed) why = "variables";
        else why = changedRead(changed(script.state, hostOf(v, c.realm), limit)) ?? (this.always ? "every tick" : null);
        this.resumed = false;
        this.evaluated({tick: c.tick, why});
        let ran: TickResult | null = null;
        if (why !== null) {
            let r: TickResult;
            try {
                r = tick(script.program, script.state, script.consts, host(hostOf(v, c.realm)), limit);
            } catch (e) {
                // The runtime's own failure, no script's: the bot stops, and its script starts afresh if it runs on.
                if (!(e instanceof Trapped)) throw e;
                this.run = null;
                this.stopped = `Error: ${e.message}`;
                this.note(this.stopped);
                return null;
            }
            this.profile = profiled();
            this.left = limit - r.work - r.aside;
            if (r.over && !last && r.error) {
                // Stopped at its limit and undone: it sends nothing, and runs again when its bucket lets it.
                r.error.message = OUT_OF_CPU;
                this.run = r;
                this.runFor = script;
                this.sending = [];
                this.resumed = true;
                return r;
            }
            this.run = r;
            ran = r;
            this.runFor = script;
            const warnings: string[] = [];
            for (const m of r.marks) {
                if (m.k !== "step" || m.state !== "warn" || !m.source) continue;
                const key = `${m.at}:${m.why}`;
                warnings.push(key);
                if (!this.warnings.includes(key)) this.note(`⚠ ${m.fn}: ${m.why}`);
            }
            this.warnings = warnings;
            if (r.error) {
                this.stopped = `Error: ${r.error.message}`;
                this.note(this.stopped);
                return ran;
            }
            this.sending = r.sent.map((x) => x.packet);
        }
        this.left ??= limit;
        let walked = false;
        for (const p of this.sending) {
            if (this.stopped) return ran;
            if (p.k === "stop") {
                this.stopped = p.why;
                this.note(`Stopped: ${p.why}`);
                return ran;
            }
            const out = this.commands(p, v.of, walked ? "rides" : "act");
            walked = p.k === "walk";
            if (typeof out === "string") continue;
            for (const cmd of out) {
                const bytes = c.encode(cmd);
                if (bytes === null) continue;
                send(bytes);
                c.sent(cmd);
                // The script's walk is in flight until anything else is sent.
                this.followed.flight = cmd === this.cut?.command ? this.cut.flight : null;
                if (cmd.kind === "walk_waypoints" || cmd.kind === "walk") {
                    const tiles = [{x: cmd.x, y: cmd.z}, ...cmd.steps.map((s) => ({x: cmd.x + s.dx, y: cmd.z + s.dz}))];
                    this.followed.walkSent = {tick: c.tick, tiles};
                } else if (cmd.kind === "npc_attack") this.followed.attackSentAt = c.tick;
            }
        }
        return ran;
    }

    /** The script stopped runs on from its next tick, as from a pause, its variables kept. */
    resume(): void {
        if (this.stopped === null) return;
        this.stopped = null;
        this.resumed = true;
        this.note("Resumed");
    }

    /** A walk over `tiles` as the client sends it, followed. */
    private walkOf(tiles: readonly {x: number; y: number}[]): Command {
        const last = tiles[tiles.length - 1];
        this.followed.walkingTo = {x: last.x, y: last.y};
        this.click = {x: last.x, y: last.y, kind: "walk", seq: (this.click?.seq ?? 0) + 1};
        return waypointsWalk(tiles);
    }

    /** A route's step as the commands that take it; why not, where its target is gone. */
    private routeCommands(
        step: Step,
        of: (r: Ref, name: string, args: unknown[] | null) => unknown,
        how: Sending,
    ): Command[] | string {
        const packet = (q: Packet): Command[] | string => this.commands(q, of, how);
        switch (step.kind) {
            case "walk": {
                const walk = [this.walkOf(step.tiles)];
                if (step.door === null) return walk;
                const door = this.commands({k: "interact", ref: step.door, op: step.op}, of, "rides");
                return typeof door === "string" ? walk : [...walk, ...door];
            }
            case "npcBlocking":
                return [];
            case "interact":
                return packet({k: "interact", ref: step.target, op: step.op});
            case "talk":
                return packet({k: "talkTo", ref: step.npc});
            case "use":
                return step.item.kind === "worn"
                    ? packet({k: "useWorn", slot: step.item.id, on: step.on})
                    : packet({k: "use", slot: step.item.id, on: step.on});
            case "equip":
                return packet({k: "equip", slot: step.item.id});
            case "unequip":
                return packet(
                    step.item.kind === "worn" ? {k: "remove", slot: step.item.id} : {k: "unequip", slot: step.item.id},
                );
            case "answer":
                return packet({k: "answer", option: step.option});
            case "cast":
                return packet({k: "cast", spell: step.spell, on: step.on});
            case "itemCommand":
                return packet(
                    step.item.kind === "worn"
                        ? {k: "wornCommand", slot: step.item.id, command: step.n}
                        : {k: "itemCommand", slot: step.item.id, command: step.n},
                );
            case "wait":
                return [];
        }
    }

    /** `cmds`, sent as the bot's action on `r` at (x, y): followed as what it last acted on, and shown as its click. */
    private acted(r: Ref, x: number, y: number, cmds: Command[]): Command[] {
        this.click = {x, y, kind: "act", seq: (this.click?.seq ?? 0) + 1};
        this.followed.acted = r;
        this.followed.actedAt = this.client.tick;
        return cmds;
    }

    /**
     * The action `cmd` on `r`, at (x, y), as headless-bot-java's hosted bots take one (EngageOps.engageClick): the
     * walker's engage `e` on `purpose`'s navigator says what goes with it this tick, and whether it goes at all, the
     * route's steps toward where it is taken sent as `routeCommands` sends them. With no walker in the world, the action
     * alone.
     */
    private engaged(
        r: Ref,
        x: number,
        y: number,
        cmd: Command,
        e: Engage,
        of: (r: Ref, name: string, args: unknown[] | null) => unknown,
        purpose: "act" | "cross",
    ): Command[] | string {
        const nav = this.followed.routes;
        if (typeof nav === "string") return this.acted(r, x, y, [cmd]);
        const steps = nav.engage(routeViewOf(this.client, this.refs, this.followed), e, purpose);
        if (steps === null) return "no route to the target";
        const out: Command[] = [];
        let fired = false;
        for (const s of steps) {
            if (s.kind === "fire") {
                out.push(cmd);
                fired = true;
                continue;
            }
            // An action on the way to this one, a crossing's or an attack on an NPC in the way, keeps a navigator of
            // its own.
            const c = this.routeCommands(s, of, "cross");
            if (typeof c === "string") return c;
            out.push(...c);
        }
        return fired ? this.acted(r, x, y, out) : out;
    }

    /** The tiles the bot's attack reaches with the ranged weapon it wears (ranged.ts); null for none. */
    private rangedRadius(): number | null {
        const v = this.client.view;
        if (v === null) return null;
        const worn = this.client.flags.equipmentTab
            ? [...v.client.equipment.values()]
            : v.client.inventory.filter((i) => i.wielded);
        return rangedRadius(worn.map((i) => i.id));
    }

    /**
     * A script's packet as the stock client's commands; why not, if it cannot. An action on what the bot sees goes by
     * the walker's engage (`engaged`), on the navigator `how` names; but a click on scenery, a wall or a ground item
     * sent behind a walk in the same tick (`how` "rides") goes alone, riding that walk, as the library's walkTo sends a
     * route's door click behind the route's walk.
     */
    commands(
        p: Packet,
        of: (r: Ref, name: string, args: unknown[] | null) => unknown,
        how: Sending = "act",
    ): Command[] | string {
        const c = this.client;
        const v = c.view;
        if (v === null || c.world === null) return "not logged in";
        const thingOf = (r: Ref): {kind: string; t?: Thing; index?: number; x: number; y: number} | null => {
            if (of(r, "present", null) !== true) return null;
            const x = Number(of(r, "x", null));
            const y = Number(of(r, "y", null));
            const key = this.refs.key(r.id) ?? "";
            if (r.kind === "npc" || r.kind === "player") return {kind: r.kind, index: Number(key.slice(1)), x, y};
            if (r.kind === "scenery") return {kind: r.kind, t: v.sceneryOn(x, y) ?? undefined, x, y};
            if (r.kind === "wall") {
                const dir = Number(key.split(",")[2]);
                return {
                    kind: r.kind,
                    t: [...v.boundaries.values()].find((b) => b.x === x && b.y === y && b.dir === dir),
                    x,
                    y,
                };
            }
            if (r.kind === "ground") {
                const id = Number(key.split(",")[2]);
                return {kind: r.kind, t: v.items.find((g) => g.x === x && g.y === y && g.id === id), x, y};
            }
            return null;
        };
        const targetOf = (t: NonNullable<ReturnType<typeof thingOf>>): Target | null => {
            switch (t.kind) {
                case "npc":
                case "player":
                    return {kind: t.kind, index: t.index ?? -1};
                case "scenery":
                case "wall":
                    return t.t ? {kind: t.kind, x: t.x, y: t.y, id: t.t.id, dir: t.t.dir ?? 0} : null;
                case "ground":
                    return t.t ? {kind: "ground", x: t.x, y: t.y, id: t.t.id} : null;
            }
            return null;
        };
        /** The action `cmd` on `r`, the thing `t`, by the reach `act` names. */
        const engage = (
            r: Ref,
            t: {x: number; y: number},
            cmd: Command,
            target: Target,
            act: Act,
            breaksOff: boolean,
        ): Command[] | string => {
            if (how === "rides" && target.kind !== "npc" && target.kind !== "player")
                return this.acted(r, t.x, t.y, [cmd]);
            return this.engaged(r, t.x, t.y, cmd, {target, act, breaksOff}, of, how === "cross" ? "cross" : "act");
        };
        const slotId = (slot: number) => v.client.inventory.at(slot)?.id ?? -1;
        switch (p.k) {
            case "walk": {
                // On from where the bot stands on the tiles, and not again while it walks the walk in flight.
                const flat = new Int32Array(2 * p.tiles.length);
                p.tiles.forEach((t, i) => flat.set([t.x, t.y], 2 * i));
                const f = this.followed;
                const cut = walkCut(flat, v.self.x, v.self.y, f.flight, f.steppedAt === c.tick);
                if (!cut.send) return [];
                const command = this.walkOf(p.tiles.slice(cut.from, cut.to));
                this.cut = {command, flight: {tiles: flat.slice(2 * cut.from, 2 * cut.to), from: cut.from}};
                return [command];
            }
            case "interact":
            case "talkTo":
            case "attack":
            case "take": {
                const t = thingOf(p.ref);
                const target = t && targetOf(t);
                if (!t || !target) return "the target is gone";
                const op = p.k === "interact" ? p.op : 1;
                switch (target.kind) {
                    case "npc": {
                        const index = target.index;
                        let cmd: Command;
                        if (p.k === "talkTo") {
                            cmd = {kind: "npc_talk", index};
                            this.client.talkedTo = v.npcs.find((n) => n.index === index)?.id ?? null;
                        } else if (p.k === "attack") cmd = {kind: "npc_attack", index};
                        else cmd = {kind: op === 1 ? "npc_command1" : "npc_command2", index};
                        const radius = p.k === "attack" ? this.rangedRadius() : null;
                        return engage(p.ref, t, cmd, target, radius === null ? MELEE : {kind: "range", radius}, true);
                    }
                    case "scenery": {
                        const cmd: Command = {kind: op === 1 ? "object_command1" : "object_command2", x: t.x, z: t.y};
                        return engage(p.ref, t, cmd, target, OBJECT, true);
                    }
                    case "wall": {
                        const kind = op === 1 ? "boundary_command1" : "boundary_command2";
                        return engage(p.ref, t, {kind, x: t.x, z: t.y, dir: target.dir}, target, OBJECT, true);
                    }
                    case "ground": {
                        const cmd: Command = {kind: "ground_take", x: t.x, z: t.y, id: target.id};
                        return engage(p.ref, t, cmd, target, TAKE, true);
                    }
                }
                return "no such target";
            }
            case "use": {
                if (p.on.kind === "slot") return [{kind: "use_on_item", slot: p.slot, target: p.on.id}];
                const t = thingOf(p.on);
                const target = t && targetOf(t);
                if (!t || !target) return "the target is gone";
                const slot = p.slot;
                switch (target.kind) {
                    case "npc":
                        return engage(p.on, t, {kind: "use_on_npc", slot, index: target.index}, target, MELEE, true);
                    // EngageOps.useOn(item, player) breaks no fight off.
                    case "player":
                        return engage(
                            p.on,
                            t,
                            {kind: "use_on_player", slot, index: target.index},
                            target,
                            MELEE,
                            false,
                        );
                    case "scenery":
                        return engage(p.on, t, {kind: "use_on_object", slot, x: t.x, z: t.y}, target, OBJECT, true);
                    case "wall": {
                        const cmd: Command = {
                            kind: "use_on_boundary",
                            slot,
                            x: t.x,
                            z: t.y,
                            dir: target.dir,
                            id: target.id,
                        };
                        return engage(p.on, t, cmd, target, OBJECT, true);
                    }
                    case "ground": {
                        const act: Act = {kind: slotId(slot) === TINDERBOX ? "tinderbox" : "useOnGround"};
                        const cmd: Command = {kind: "use_on_ground", slot, x: t.x, z: t.y, id: target.id};
                        return engage(p.on, t, cmd, target, act, true);
                    }
                }
                return "no such target";
            }
            case "cast": {
                const spell = p.spell;
                if (p.on === null) return [{kind: "cast_self", spell}];
                if (p.on.kind === "slot") return [{kind: "cast_item", spell, slot: p.on.id}];
                const t = thingOf(p.on);
                const target = t && targetOf(t);
                if (!t || !target) return "the target is gone";
                switch (target.kind) {
                    case "npc":
                        return engage(p.on, t, {kind: "cast_npc", spell, index: target.index}, target, CAST, false);
                    case "player":
                        return engage(p.on, t, {kind: "cast_player", spell, index: target.index}, target, CAST, false);
                    case "scenery":
                        return engage(
                            p.on,
                            t,
                            {kind: "cast_object", spell, x: t.x, z: t.y},
                            target,
                            CAST_ON_SCENERY,
                            false,
                        );
                    case "ground": {
                        const cmd: Command = {kind: "cast_ground", spell, x: t.x, z: t.y, id: target.id};
                        return engage(p.on, t, cmd, target, CAST, false);
                    }
                }
                return "no such target";
            }
            case "prayer":
                return [{kind: "prayer", prayer: p.prayer, on: p.on}];
            case "combatStyle":
                return [{kind: "combat_style", style: p.style}];
            case "itemCommand":
                return slotId(p.slot) < 0 ? "no such item" : [{kind: "inv_command", slot: p.slot, command: p.command}];
            case "equip":
                return [{kind: "inv_equip", slot: p.slot}];
            case "unequip":
                return [{kind: "inv_unequip", slot: p.slot}];
            case "remove":
                return [{kind: "equipment_remove", slot: p.slot}];
            case "dropWorn":
                return [{kind: "equipment_drop", slot: p.slot}];
            case "wornCommand":
                return [{kind: "equipment_command", slot: p.slot, command: p.command}];
            case "useWorn": {
                const t = thingOf(p.on);
                const target = t && targetOf(t);
                const worn = v.client.equipment.get(p.slot);
                if (!t || !target || !worn) return "the target is gone";
                if (target.kind !== "wall") return "no such target";
                const cmd: Command = {kind: "use_on_boundary", slot: -1, x: t.x, z: t.y, dir: target.dir, id: worn.id};
                return engage(p.on, t, cmd, target, OBJECT, true);
            }
            case "depositWorn":
                if (!this.client.flags.equipmentTab) return "no equipment tab on this world";
                return [
                    p.slot === null
                        ? {kind: "bank_deposit_all", from: "equipment"}
                        : {kind: "bank_unequip", slot: p.slot},
                ];
            case "equipFromBank": {
                if (!this.client.flags.equipmentTab) return "no equipment tab on this world";
                const index = v.client.bank.items.findIndex((i) => i.id === p.item);
                return index < 0 ? "not in the bank" : [{kind: "bank_wield", index}];
            }
            case "drop":
                return [{kind: "inv_drop", slot: p.slot}];
            case "answer":
                if (v.client.menu) this.followed.answered = {menu: v.client.menu, at: c.tick};
                return [{kind: "answer", option: p.option}];
            case "withdraw":
                return [{kind: "bank_withdraw", id: p.item, amount: p.amount, noted: false}];
            case "deposit":
                return [{kind: "bank_deposit", id: p.item, amount: p.amount, uncert: false}];
            case "closeBank":
                return [{kind: "bank_close"}];
            case "buy":
                return [{kind: "shop_buy", id: p.item, amount: 1}];
            case "sell":
                return [{kind: "shop_sell", id: p.item, amount: 1}];
            case "sleepWord":
                return [{kind: "sleep_word", word: p.word}];
            case "closeShop":
                return [{kind: "shop_close"}];
            case "logout":
                return [{kind: "logout"}];
            case "idle":
            case "stop":
                return [];
        }
    }
}

/** The actions' reaches (walker.ts `Act`). */
const MELEE: Act = {kind: "melee"};
const CAST: Act = {kind: "cast"};
const CAST_ON_SCENERY: Act = {kind: "castOnScenery"};
const OBJECT: Act = {kind: "object"};
const TAKE: Act = {kind: "take"};
/** A tinderbox, which reaches an item on the ground from its tile alone (walker.ts `Act` "tinderbox"). */
const TINDERBOX = itemId("tinderbox");

/**
 * How a script's targeted packet is sent: by the walker's engage on the bot's action navigator, or on its crossing's
 * (a crossing's action on the way to another), or alone, riding a walk sent before it.
 */
type Sending = "act" | "cross" | "rides";

/** A walk packet of the waypoints: the first a tile, each later one its offset from the first. */
function waypointsWalk(tiles: readonly {x: number; y: number}[]): Command {
    const [first] = tiles;
    return {
        kind: "walk_waypoints",
        x: first.x,
        z: first.y,
        steps: tiles.slice(1).map((t) => ({dx: t.x - first.x, dz: t.y - first.y})),
    };
}

/** The client's frames a tick: `C_FPS` a second. */
const framesOf = (flags: ClientFlags) => Math.round((flags.fps * TICK_MS) / 1000);

/**
 * The ticks a client goes without writing before it sends the stock client's heartbeat: it sends one after 5 s of
 * silence (play/encode.ts), and the world drops a client silent for longer than it waits.
 */
const HEARTBEAT_TICKS = Math.ceil(HEARTBEAT_MS / TICK_MS);

/** What the world made of a lab call on a character: its line, if it has one, or why it refused it. */
export interface Made {
    line: string | null;
    refused: string | null;
}

function madeOf(json: string): Made {
    const m = JSON.parse(json) as {line?: string; refused?: string};
    return {line: m.line ?? null, refused: m.refused ?? null};
}

/** The lab's world and its characters. One world a module: the module's exports are its only way in. */
export class LabWorld {
    readonly world: WorldExports;
    readonly realm: Realm;
    readonly flags: ClientFlags;
    readonly traits: ServerTraits;
    private readonly limits: Uint8Array;
    private readonly collision: Collision;
    /** What its bots route with (`bot.route`). */
    routes: RouteSource = NO_ROUTES;
    readonly bots: LabBot[] = [];
    /** Its bots' bucket (budget.ts). */
    budget = new Budget<LabBot>();
    /** What the bots' ticks took in the tick under way. */
    private readonly uses: TickUse[] = [];
    /** The world's ticks. */
    ticks = 0;
    /** The tick each connection was last written to. */
    private readonly written = new Map<number, number>();
    /** What its bots see, as tables shared by them (viewTables.ts). */
    readonly tables: ViewTables;
    /** Counts its bots' joins and leaves. */
    private joins = 0;

    private constructor(world: WorldExports, realm: Realm, collision: Collision) {
        this.world = world;
        this.realm = realm;
        this.collision = collision;
        this.flags = JSON.parse(world.clientFlags()) as ClientFlags;
        this.traits = JSON.parse(world.serverTraits()) as ServerTraits;
        const l = world.loginLimits();
        this.limits = new Uint8Array(l.buffer, l.byteOffset, l.byteLength).slice();
        this.tables = new ViewTables(
            // A client logged out keeps the view it had: only those logged in are kept in step with the world.
            () => this.bots.flatMap((b) => (b.client.view === null || !b.client.loggedIn ? [] : [b.client.view])),
            () => {
                let received = 0;
                let logged = 0;
                for (const b of this.bots) {
                    received += b.client.received;
                    if (b.client.loggedIn) logged++;
                }
                return `${String(received)}:${String(logged)}:${String(this.joins)}`;
            },
            realm,
        );
    }

    /**
     * Boots `conf` of `bundle`, `realm`'s, in `world`, a module loaded and not yet booted, in lockstep, so that it ticks
     * when told to, its clock counting those ticks from a fixed origin, so that nothing it does reads the host's, and
     * keeping no digest of its ticks, which costs a lab world about half its tick, its NPCs far from every player asleep
     * (`npc_sleep`), caught up on their idle walking as one comes near; `collision` is its landscape's, which
     * the clients walk by; `overrides` its settings past those (`digest: "true"` for a world whose digest is read).
     */
    static async boot(
        world: WorldExports,
        realm: Realm,
        bundle: Uint8Array,
        conf: string,
        collision: Collision,
        overrides: Record<string, string> = {},
    ): Promise<LabWorld> {
        const lines = Object.entries({
            lockstep: "true",
            boot_seed: "1",
            clock_origin: "1735689600000",
            digest: "false",
            npc_sleep: "true",
            ...overrides,
        })
            .map(([k, v]) => `${k}=${v}`)
            .join("\n");
        await world.boot(new Int8Array(bundle.buffer, bundle.byteOffset, bundle.byteLength), conf, lines);
        return new LabWorld(world, realm, collision);
    }

    /** A character set up as `s` says and logged in: its login goes with the next tick. */
    join(s: Setup): LabBot {
        const password = s.password ?? "lab";
        this.world.character(characterText(s, password));
        const conn = this.world.connect();
        this.send(conn, loginFrame(s.name, password, this.limits));
        const client = new LabClient(s.name, conn, this.realm, this.flags, this.traits, this.collision);
        client.tables = this.tables;
        const bot = new LabBot(client, this.routes);
        this.bots.push(bot);
        this.joins++;
        return bot;
    }

    send(conn: number, bytes: Uint8Array): void {
        this.world.send(conn, new Int8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength));
        this.written.set(conn, this.ticks);
    }

    /**
     * The world's calls on a character from outside any client, each made at once, at this tick boundary, under the
     * test capability: `edit`, a staff edit made to the character `name` plays as the website's are made.
     */
    async edit(name: string, edit: StaffEdit): Promise<Made> {
        return madeOf(await this.world.labEdit(name, JSON.stringify(edit)));
    }

    /** The character `name` plays killed: `::kill`'s death, with no opponent, so its drops are nobody's. */
    async kill(name: string): Promise<Made> {
        return madeOf(await this.world.labKill(name));
    }

    /** NPC `id` spawned at a tile as `::spawnnpc` spawns one: wandering within `radius` of it, gone after `minutes`. */
    async spawnNpc(id: number, x: number, y: number, radius: number, minutes: number): Promise<Made> {
        return madeOf(await this.world.labSpawnNpc(id, x, y, radius, minutes));
    }

    /** The NPC at `index` killed as a killer that is no player's kills one: no drops, its respawn counting down. */
    async killNpc(index: number): Promise<Made> {
        return madeOf(await this.world.labKillNpc(index));
    }

    /** The NPC at `index`, waiting to respawn, respawned now. */
    async respawnNpc(index: number): Promise<Made> {
        return madeOf(await this.world.labRespawnNpc(index));
    }

    /** The NPCs waiting to respawn. */
    async respawns(): Promise<Respawning[]> {
        return JSON.parse(await this.world.labRespawns()) as Respawning[];
    }

    /**
     * What the calls made at this tick boundary shown to each client now, as the next tick's update would show it, and
     * each client's read of it, no tick taken (LabClient.receiveBetweenTicks).
     */
    async show(): Promise<void> {
        await this.world.labShow();
        for (const b of this.bots) {
            const d = this.world.drain(b.client.conn);
            b.client.receiveBetweenTicks(new Uint8Array(d.buffer, d.byteOffset, d.byteLength));
            b.heard(true);
        }
    }

    /** Each client's heartbeat that is due, one tick of the world, then each client's read of what it wrote. */
    async tick(): Promise<void> {
        for (const b of this.bots) {
            const conn = b.client.conn;
            const silent = this.ticks - (this.written.get(conn) ?? this.ticks);
            if (b.client.loggedIn && !this.world.closed(conn) && silent >= HEARTBEAT_TICKS)
                this.send(conn, heartbeatPacket());
        }
        await this.world.tick();
        this.ticks++;
        const all = this.uses.reduce((n, u) => n + spentIn(u), 0);
        for (const u of this.uses.splice(0)) u.all = all;
        this.budget.turn();
        const frames = framesOf(this.flags);
        for (const b of this.bots) {
            const d = this.world.drain(b.client.conn);
            b.client.receive(new Uint8Array(d.buffer, d.byteOffset, d.byteLength), frames);
            b.heard();
        }
    }

    /** Each bot's script's tick, then the world's: `scripts` by bot, a bot without one sending nothing. */
    async step(scripts: Map<LabBot, Script>): Promise<void> {
        this.run(scripts);
        await this.tick();
    }

    /**
     * Each bot's script's tick, the world's not taken: `scripts` by bot, a bot without one sending nothing. A bot's
     * tick comes off its bucket (budget.ts), its script's run and its new plans within what the bucket holds: a tick
     * that would take more is stopped and undone, and the bot sits out until its bucket holds a whole tick's; with
     * nothing in its bucket a bot's tick is skipped. What the tick's bots took together (`TickUse.all`) is known once
     * the world's tick is taken.
     */
    run(scripts: Map<LabBot, Script>): void {
        const budget = this.budget;
        for (const bot of budget.enter([...scripts.keys()].filter((b) => b.stepping))) {
            const script = scripts.get(bot);
            if (!script) throw new Error("a bot without its script");
            const limit = budget.limit(bot);
            // Sitting out since a tick stopped at its limit, a bot runs again once its bucket holds a whole tick's.
            const sits = bot.out && limit < TICK_LIMIT;
            const use: TickUse = {
                tick: bot.tick,
                interpreter: 0,
                host: 0,
                plan: 0,
                by: {},
                saved: 0,
                cap: budget.cap(),
                all: 0,
                skipped: sits || limit <= 0,
                out: sits,
                waited: false,
            };
            if (!use.skipped) {
                // What the tick has left: as its script runs, what the runtime says; then what that left.
                let meter: Meter | null = null;
                bot.budget({
                    allow: () => bot.left ?? meter?.left() ?? 0,
                    spent: (priced, waiting) => {
                        use.plan += priced;
                        use.waited ||= waiting;
                        if (bot.left !== null) bot.left -= priced;
                        // Within the tick's limit, and on the script's line that asked for the route.
                        else if (priced > 0) aside(priced);
                    },
                });
                const metered = (h: Host): Host => ({
                    ...h,
                    meter: (m) => {
                        meter = m;
                        h.meter?.(m);
                    },
                });
                try {
                    const ran = bot.step(script, (bytes) => this.send(bot.client.conn, bytes), metered, limit, bot.out);
                    if (ran) {
                        use.host = ran.host;
                        use.interpreter = ran.work - ran.host;
                        use.by = ran.by;
                        use.out = ran.over && !bot.stopped;
                    }
                    if (use.out) bot.note(`⚠ ${OUT_OF_CPU}`);
                    bot.out = use.out;
                } finally {
                    bot.budget(null);
                }
                // A tick stopped at its limit may have passed it by its last step's cost: the bucket never owes.
                budget.spend(bot, Math.min(limit, spentIn(use)));
            }
            use.saved = budget.saved(bot);
            this.uses.push(use);
            bot.used(use);
        }
    }

    /** `b` gone from the world's bots: its bucket with it. */
    forget(b: LabBot): void {
        const i = this.bots.indexOf(b);
        if (i >= 0) this.bots.splice(i, 1);
        this.joins++;
        this.budget.forget(b);
    }
}

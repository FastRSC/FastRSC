// The lab's world: the real game's world (module.ts) with its lab bots, each a real session (client.ts) whose script
// runs on what its client knows (facts.ts) and whose commands go to the world as the stock client's packets. A tick:
// each script runs and its packets are sent, the world ticks, and each client reads what the world wrote to it.
import type {Thing} from "../../../world/own/view.ts";
import type {Collision} from "../../../world/play/collision.ts";
import {HEARTBEAT_MS, heartbeatPacket} from "../../../world/play/encode.ts";
import {walkCommand} from "../../../world/play/walk.ts";
import type {ClientFlags, Command} from "../../../world/stock/model.ts";
import type {WalkTarget} from "../../../world/play/types.ts";
import {scenery as sceneryData} from "../gamedata/index.ts";
import {hostOf} from "../lang/host.ts";
import type {Realm} from "../lang/api.ts";
import type {Compiled} from "../lang/ir.ts";
import type {StaffEdit} from "../../../staff/api.ts";
import {tick, type Host, type State, type TickResult} from "../lang/run.ts";
import {changedFact, watch, type Packet, type Reads, type Ref} from "../world.ts";
import {LabClient, loginFrame} from "./client.ts";
import {clientView, Refs, type Followed} from "./facts.ts";
import type {ServerTraits, WorldExports} from "./module.ts";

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

/** A bot script, compiled, with its state: its top-level variables, which it changes as it runs. */
export interface Script {
    program: Compiled;
    library: Compiled;
    state: State;
    consts: State;
}

export interface LogLine {
    tick: number;
    /** Its place among every line logged. */
    n: number;
    text: string;
    /** A server message the client shows; else the lab's own note. */
    server: boolean;
}

/** One character in the lab's world, its client and what the lab follows of it. */
export class LabBot {
    readonly client: LabClient;
    readonly refs = new Refs();
    readonly followed: Followed = {rounds: 0, walkingTo: null, movedAt: 0, acted: null};
    log: LogLine[] = [];
    logged = 0;
    /** What the script's latest run read. */
    reads: Reads | null = null;
    /** Run every tick, not only when something read changed: for checking the two agree. */
    always = false;
    /** Recent ticks: what changed to evaluate again, or null when nothing did and the tick was skipped. */
    evals: {tick: number; why: string | null}[] = [];
    /** The latest click the bot made on the world: on a tile to walk there, or on something to act on it. */
    click: {x: number; y: number; kind: "walk" | "act"; seq: number} | null = null;
    warnings: string[] = [];
    run: TickResult | null = null;
    runFor: Script | null = null;
    stopped: string | null = null;
    /** The commands of the run, sent again each tick nothing it read changed. */
    private sending: Packet[] = [];
    private lastAt: {x: number; y: number} | null = null;
    private still = 0;
    private damageTick = -1;

    constructor(client: LabClient) {
        this.client = client;
    }

    get tick(): number {
        return this.client.tick;
    }

    note(text: string, server = false): void {
        this.log.push({tick: this.client.tick, n: this.logged++, text, server});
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

    /** The script's tick: it runs if something it read or a variable it keeps changed, else its last run's commands. */
    step(script: Script, send: (bytes: Uint8Array) => void, host: (h: Host) => Host = (h) => h): void {
        if (this.stopped || !this.client.loggedIn) return;
        const c = this.client;
        const v = clientView(c, this.refs, this.followed);
        let why: string | null;
        if (!this.reads || !this.run) why = "start";
        else if (this.runFor !== script) why = "program";
        else if (this.run.wrote) why = "variables";
        else why = changedFact(this.reads, v) ?? (this.always ? "every tick" : null);
        this.evals.push({tick: c.tick, why});
        if (this.evals.length > 64) this.evals.splice(0, this.evals.length - 64);
        if (why !== null) {
            const w = watch(v);
            const r = tick(script.program, script.library, script.state, script.consts, host(hostOf(w.view, c.realm)));
            this.run = r;
            this.reads = w.reads;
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
                return;
            }
            this.sending = r.sent.map((x) => x.packet);
        }
        for (const p of this.sending) {
            if (this.stopped) return;
            if (p.k === "stop") {
                this.stopped = p.why;
                this.note(`Stopped: ${p.why}`);
                return;
            }
            const out = this.commands(p, v.of);
            if (typeof out === "string") continue;
            for (const cmd of out) {
                const bytes = c.encode(cmd);
                if (bytes !== null) send(bytes);
            }
        }
    }

    /** A script's packet as the stock client's commands: a targeted one's walk, then its own; why not, if it cannot. */
    commands(p: Packet, of: (r: Ref, name: string, args: unknown[] | null) => unknown): Command[] | string {
        const c = this.client;
        const v = c.view;
        const w = c.world;
        if (v === null || w === null) return "not logged in";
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
        const walkTo = (target: WalkTarget): Command[] => {
            const walk = walkCommand(w, target);
            return walk ? [walk] : [];
        };
        const act = (r: Ref, x: number, y: number, cmds: Command[]) => {
            this.click = {x, y, kind: "act", seq: (this.click?.seq ?? 0) + 1};
            this.followed.acted = r;
            return cmds;
        };
        const targetOf = (t: NonNullable<ReturnType<typeof thingOf>>): WalkTarget | null => {
            switch (t.kind) {
                case "npc":
                case "player":
                    return {kind: "mob", npc: t.kind === "npc", index: t.index ?? -1};
                case "ground":
                    return {kind: "item", x: t.x, z: t.y};
                case "scenery": {
                    const id = t.t?.id ?? 0;
                    const d = sceneryData(id, this.client.realm);
                    return {kind: "object", x: t.x, z: t.y, w: d.width, h: d.height, dir: t.t?.dir ?? 0, id};
                }
                case "wall":
                    return {kind: "boundary", x: t.x, z: t.y, dir: t.t?.dir ?? 0, id: t.t?.id ?? 0};
            }
            return null;
        };
        const slotId = (slot: number) => v.client.inventory.at(slot)?.id ?? -1;
        switch (p.k) {
            case "walk": {
                const walk = walkCommand(w, {kind: "tile", x: p.x, z: p.y});
                if (!walk) return "no way there";
                this.followed.walkingTo = {x: p.x, y: p.y};
                this.click = {x: p.x, y: p.y, kind: "walk", seq: (this.click?.seq ?? 0) + 1};
                return [walk];
            }
            case "interact":
            case "talkTo":
            case "attack":
            case "take": {
                const t = thingOf(p.ref);
                const target = t && targetOf(t);
                if (!t || !target) return "the target is gone";
                const op = p.k === "interact" ? p.op : 1;
                let cmd: Command;
                if (t.kind === "npc") {
                    const index = t.index ?? -1;
                    if (p.k === "talkTo") {
                        cmd = {kind: "npc_talk", index};
                        this.client.talkedTo = v.npcs.find((n) => n.index === index)?.id ?? null;
                    } else if (p.k === "attack") cmd = {kind: "npc_attack", index};
                    else cmd = {kind: op === 1 ? "npc_command1" : "npc_command2", index};
                } else if (t.kind === "scenery") {
                    cmd = {kind: op === 1 ? "object_command1" : "object_command2", x: t.x, z: t.y};
                } else if (t.kind === "wall") {
                    cmd = {
                        kind: op === 1 ? "boundary_command1" : "boundary_command2",
                        x: t.x,
                        z: t.y,
                        dir: t.t?.dir ?? 0,
                    };
                } else if (t.kind === "ground") {
                    cmd = {kind: "ground_take", x: t.x, z: t.y, id: t.t?.id ?? -1};
                } else return "no such target";
                return act(p.ref, t.x, t.y, [...walkTo(target), cmd]);
            }
            case "use": {
                if (p.on.kind === "slot") return [{kind: "use_on_item", slot: p.slot, target: p.on.id}];
                const t = thingOf(p.on);
                const target = t && targetOf(t);
                if (!t || !target) return "the target is gone";
                let cmd: Command;
                if (t.kind === "npc" || t.kind === "player")
                    cmd = {kind: t.kind === "npc" ? "use_on_npc" : "use_on_player", slot: p.slot, index: t.index ?? -1};
                else if (t.kind === "scenery") cmd = {kind: "use_on_object", slot: p.slot, x: t.x, z: t.y};
                else if (t.kind === "wall")
                    cmd = {kind: "use_on_boundary", slot: p.slot, x: t.x, z: t.y, dir: t.t?.dir ?? 0, id: t.t?.id};
                else cmd = {kind: "use_on_ground", slot: p.slot, x: t.x, z: t.y, id: t.t?.id ?? -1};
                return act(p.on, t.x, t.y, [...walkTo(target), cmd]);
            }
            case "cast": {
                const spell = p.spell;
                if (p.on === null) return [{kind: "cast_self", spell}];
                if (p.on.kind === "slot") return [{kind: "cast_item", spell, slot: p.on.id}];
                const t = thingOf(p.on);
                const target = t && targetOf(t);
                if (!t || !target) return "the target is gone";
                let cmd: Command;
                if (t.kind === "npc" || t.kind === "player")
                    cmd = {kind: t.kind === "npc" ? "cast_npc" : "cast_player", spell, index: t.index ?? -1};
                else if (t.kind === "scenery") cmd = {kind: "cast_object", spell, x: t.x, z: t.y};
                else cmd = {kind: "cast_ground", spell, x: t.x, z: t.y, id: t.t?.id ?? -1};
                return act(p.on, t.x, t.y, [...walkTo(target), cmd]);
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
                const cmd: Command = {
                    kind: "use_on_boundary",
                    slot: -1,
                    x: t.x,
                    z: t.y,
                    dir: t.t?.dir ?? 0,
                    id: worn.id,
                };
                return act(p.on, t.x, t.y, [...walkTo(target), cmd]);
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
    readonly bots: LabBot[] = [];
    /** The world's ticks. */
    ticks = 0;
    /** The tick each connection was last written to. */
    private readonly written = new Map<number, number>();

    private constructor(world: WorldExports, realm: Realm, collision: Collision) {
        this.world = world;
        this.realm = realm;
        this.collision = collision;
        this.flags = JSON.parse(world.clientFlags()) as ClientFlags;
        this.traits = JSON.parse(world.serverTraits()) as ServerTraits;
        const l = world.loginLimits();
        this.limits = new Uint8Array(l.buffer, l.byteOffset, l.byteLength).slice();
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
        const bot = new LabBot(new LabClient(s.name, conn, this.realm, this.flags, this.traits, this.collision));
        this.bots.push(bot);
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
        const frames = framesOf(this.flags);
        for (const b of this.bots) {
            const d = this.world.drain(b.client.conn);
            b.client.receive(new Uint8Array(d.buffer, d.byteOffset, d.byteLength), frames);
            b.heard();
        }
    }

    /** Each bot's script's tick, then the world's: `scripts` by bot, a bot without one sending nothing. */
    async step(scripts: Map<LabBot, Script>): Promise<void> {
        for (const [bot, script] of scripts) bot.step(script, (bytes) => this.send(bot.client.conn, bytes));
        await this.tick();
    }
}

// A run of the lab: a world of its own booted from a seed, its bot running a script, the lab's pokes and character edits
// the world's calls on the bot (LabWorld.edit, kill, spawnNpc). What happens in it follows from its start (the seed and
// the script) and its inputs, each applied at a tick boundary and logged with its tick, and from nothing else: not the
// wall clock, nor when the page's messages come. The same start and log give the same run, tick for tick. What a call
// made is shown to the bot's client at its boundary (LabWorld.show), so a paused run shows it with no tick taken, and
// the script's next tick reads it. The bots' memory is part of the start: what the run's origin holds, and nothing the
// page keeps besides.
import type {Collision} from "../../../world/play/collision.ts";
import type {Realm} from "../lang/api.ts";
import {compileModules, type Files} from "../lang/modules.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import type {TickResult} from "../lang/value.ts";
import {
    memoryClear,
    memoryLoad,
    memoryReset,
    shown,
    start,
    worldTick,
    type MemoryKind,
    type MemoryPart,
} from "../lang/machine.ts";
import {clientView} from "./facts.ts";
import {LabWorld, type LabBot, type Script} from "./lab.ts";
import type {RouteSource} from "./route.ts";
import type {WorldExports} from "./module.ts";
import {StartRefused, startOf} from "./start.ts";
import type {QuestRow} from "../../../character/Progress.tsx";
import type {StaffEdit} from "../../../staff/api.ts";
import {LAB_BOT, type Answer, type LabCharacter, type Poke} from "./protocol.ts";
import {isSeed} from "./seed.ts";
import {TickHistory} from "./ticks.ts";

/** A mugger: an aggressive NPC (NpcDefs.json, id 21) a low-levelled character is fought by on sight. */
const MUGGER = 21;
/** How long a mugger an attack spawns stays, in minutes, fought or not. */
const MUGGER_MINUTES = 5;
/** An NPC spawned from the world view's menu, as ::spawnnpc's defaults spawn one (Admins.java:2900, :2912). */
const SPAWN_RADIUS = 1;
const SPAWN_MINUTES = 10;
/** Each part of memory, as a script names it. */
const MEMORY_NAMES: Record<MemoryKind, string> = {bot: "bot.memory", world: "memory.world", user: "memory.user"};

const BOT = LAB_BOT;

/**
 * What a run starts from: `seed`, a long as decimal text, the files, `entry` the script the bot runs, and the memory
 * its bots start with (none when not given).
 */
export interface Origin {
    seed: string;
    files: Files;
    entry: string;
    memory?: MemoryPart[];
}

/**
 * What the lab does to a run once it has started: new texts of the files, `entry` the script's path in them, a poke,
 * the page's `n`th edit of the bot's character, a stopped script resumed, or a part of memory emptied (the bot's, the
 * world's or the user's).
 */
export type Input =
    | {k: "edit"; files: Files; entry: string}
    | {k: "poke"; poke: Poke}
    | {k: "character"; n: number; edit: StaffEdit}
    | {k: "resume"}
    | {k: "forget"; kind: MemoryKind};

/** An input and the tick it was applied at: before that tick's script ran. */
export interface Logged {
    tick: number;
    input: Input;
}

/** A world booted from `seed` that no run has started on yet (LabSession.boot). */
export interface Booted {
    readonly seed: string;
    readonly digest: boolean;
    readonly world: LabWorld;
}

/**
 * What a run boots: a fresh instance of the world's module, the realm it is, its bundle and conf, and the landscape's
 * collision.
 */
export interface WorldSource {
    load(): Promise<WorldExports>;
    realm: Realm;
    bundle: Uint8Array;
    conf: string;
    collision: Collision;
    /** What its bots route with; none given, `bot.route` stops the bot saying there is no walker. */
    routes?: RouteSource;
}

export class LabSession {
    readonly origin: Origin;
    readonly world: LabWorld;
    readonly bot: LabBot;
    /** Every input applied, in order: with the origin, all a replay of the run needs. */
    readonly log: Logged[] = [];
    /** The bot's recent ticks, for looking back at one. */
    readonly ticks = new TickHistory();
    /** The script the bot runs; null while the files have not compiled, and the bot stands. */
    script: Script | null;
    /** The files the script runs from, and its path in them. */
    files: Files;
    entry: string;
    private readonly pending: Input[] = [];
    /**
     * A replay's inputs still to come, each made at its tick as the run it replays made it (`follow`); an input the lab
     * makes itself drops them, the replay going its own way from there.
     */
    private ahead: Logged[] = [];
    /** What the world made of the character's edits since they were last taken. */
    private answered: Answer[] = [];

    private constructor(origin: Origin, world: LabWorld, bot: LabBot, script: Script | null) {
        this.origin = origin;
        this.world = world;
        this.bot = bot;
        this.script = script;
        this.files = origin.files;
        this.entry = origin.entry;
    }

    /** A world of `source` booted from `seed`, no one in it yet, for a run to start on; keeping a digest when `digest`. */
    static async boot(source: WorldSource, seed: string, digest = false): Promise<Booted> {
        if (!isSeed(seed)) throw new Error(`not a seed: ${seed}`);
        const exports = await source.load();
        const world = await LabWorld.boot(exports, source.realm, source.bundle, source.conf, source.collision, {
            boot_seed: seed,
            digest: String(digest),
        });
        await exports.seed(seed);
        if (source.routes !== undefined) world.routes = source.routes;
        return {seed, digest, world};
    }

    /**
     * A run of `origin`'s script from `origin`'s seed, its bot started as the script's
     * `scriptConfig.lab` says (a script's start that does not suit the realm throws, saying why); its world keeping a
     * digest of each tick when `digest`. The world is `booted` when given, else booted now. Files that do not compile
     * start a bot with no script, where a script with no `scriptConfig.lab` starts.
     */
    static async start(
        source: WorldSource,
        origin: Origin,
        digest = false,
        booted: Booted | null = null,
    ): Promise<LabSession> {
        if (!isSeed(origin.seed)) throw new Error(`not a seed: ${origin.seed}`);
        const made = compiled(origin.files, origin.entry);
        const program = typeof made === "string" ? null : made;
        if (
            booted &&
            (booted.seed !== origin.seed || booted.digest !== digest || booted.world.realm !== source.realm)
        ) {
            throw new Error(
                `a world booted from ${booted.seed} in ${booted.world.realm}, not ${origin.seed} in ${source.realm}`,
            );
        }
        const begin = startOf(program?.config, source.realm);
        const {world} = booted ?? (await LabSession.boot(source, origin.seed, digest));

        const bot = world.join({name: BOT, ...begin.setup});
        // The login lands with the next tick; the script starts on what the tick after shows it.
        await world.tick();
        await world.tick();
        memoryReset();
        for (const part of origin.memory ?? []) {
            if (!memoryLoad(part)) bot.note(`The ${MEMORY_NAMES[part.kind]} saved could not be read: it starts empty.`);
        }
        const session = new LabSession(origin, world, bot, program && scriptOf(program, bot, null));
        await session.made(begin.quests, begin.cache);
        return session;
    }

    /** The world's ticks so far. */
    get tick(): number {
        return this.world.ticks;
    }

    /**
     * An input for the run, applied at the next tick boundary; a script that does not compile is said why. New texts the
     * same as the run's are none. A resume a replay's next input makes at this tick is that one, and keeps it following.
     */
    input(i: Input): string | null {
        if (i.k === "edit") {
            const p = compiled(i.files, i.entry);
            if (typeof p === "string") return p;
            const edits = this.pending.filter((x) => x.k === "edit");
            const last = edits.at(-1) ?? {files: this.files, entry: this.entry};
            if (last.entry === i.entry && sameFiles(last.files, i.files)) return null;
        }
        const next = this.ahead.at(0);
        if (i.k === "resume" && next?.tick === this.tick && next.input.k === "resume") return null;
        this.ahead = [];
        this.pending.push(i);
        return null;
    }

    /** A replay's inputs to come: those of `log` from this tick on, each made at its tick. */
    follow(log: readonly Logged[]): void {
        this.ahead = log.filter((l) => l.tick >= this.tick);
    }

    /** How many of a replay's inputs are still to come. */
    get following(): number {
        return this.ahead.length;
    }

    /**
     * Ticks taken until the bot's tick `to` is over, or the world's tick `end` comes, its inputs to come made at theirs
     * (`follow`), `each` told after each: as the run it replays took them, which went no further where its bot stopped
     * and no input came at that tick to resume it.
     */
    async catchUp(to: number, end: number, each?: (s: LabSession) => void): Promise<void> {
        while (this.tick < end && (this.bot.uses.at(-1)?.tick ?? -Infinity) < to) {
            if (this.bot.stopped !== null && this.ahead.at(0)?.tick !== this.tick) return;
            await this.step();
            each?.(this);
        }
    }

    /** `origin`'s run again from its seed, `log` its inputs, until the bot's tick `to` is over (`catchUp`). */
    static async replay(
        source: WorldSource,
        origin: Origin,
        log: readonly Logged[],
        to: number,
        end: number,
        digest = false,
        each?: (s: LabSession) => void,
    ): Promise<LabSession> {
        const s = await LabSession.start(source, origin, digest);
        s.follow(log);
        await s.catchUp(to, end, each);
        return s;
    }

    /** The inputs that came since the last tick, and a replay's of this tick, applied at this tick boundary. */
    async applyInputs(): Promise<void> {
        while (this.ahead.length > 0 && (this.ahead.at(0)?.tick ?? Infinity) <= this.tick) {
            const next = this.ahead.shift();
            if (next) this.pending.push(next.input);
        }
        for (const i of this.pending.splice(0)) {
            this.log.push({tick: this.tick, input: i});
            await this.apply(i);
        }
    }

    /** One tick: the inputs that came since, made at its boundary, then the script's run and the world's tick. */
    async step(): Promise<void> {
        await this.applyInputs();
        const bot = this.bot;
        await this.world.step(new Map(this.script ? [[bot, this.script]] : []));
        worldTick();
        if (bot.stopped === null && this.world.world.closed(bot.client.conn)) {
            bot.stopped = "the world logged it out";
            bot.note(`Stopped: ${bot.stopped}`);
        }
        const script = this.script;
        this.ticks.record(bot, this.run(), this.runSource(), () => (script ? shown(script.state) : {}));
    }

    /** The script's latest run, while it is of the script the bot runs. */
    run(): TickResult | null {
        return this.script !== null && this.bot.runFor === this.script ? this.bot.run : null;
    }

    /** The text of the entry the latest run ran (`run`). */
    runSource(): string | null {
        return this.run() === null ? null : (this.files.get(this.entry) ?? null);
    }

    /**
     * Whether the script may run on: not stopped, or stopped with its bot still in the world. A bot the world logged
     * out stays out: the lab logs a bot in only as a run starts.
     */
    resumable(): boolean {
        return this.bot.stopped === null || !this.world.world.closed(this.bot.client.conn);
    }

    /** The bot's character as its world holds it; null while it is in none. */
    async character(): Promise<LabCharacter | null> {
        const json = await this.world.world.labCharacter(this.bot.client.name);
        return json === "" ? null : (JSON.parse(json) as LabCharacter);
    }

    /** The start's quest stages (by quest name) and cache, made as edits of the bot's character. */
    private async made(quests: [string, number][], cache: StaffEdit[]): Promise<void> {
        const known = this.quests();
        const edits = quests.map(([name, stage]): StaffEdit => {
            const q = known.find((k) => k.name === name);
            if (!q) throw new StartRefused(`scriptConfig.lab.quests: there is no quest ${name}.`);
            return {kind: "quest", quest: q.quest, stage};
        });
        for (const e of [...edits, ...cache]) {
            const made = await this.world.edit(this.bot.client.name, e);
            if (made.refused != null) throw new StartRefused(`scriptConfig.lab: ${made.refused}`);
        }
        await this.world.show();
    }

    /** The quests a character's stages are of. */
    quests(): QuestRow[] {
        return JSON.parse(this.world.world.labQuests()) as QuestRow[];
    }

    /** What the world made of the character's edits since this was last asked. */
    answers(): Answer[] {
        return this.answered.splice(0);
    }

    private async apply(i: Input): Promise<void> {
        if (i.k === "edit") {
            const p = compiled(i.files, i.entry);
            if (typeof p !== "string") {
                this.files = i.files;
                this.entry = i.entry;
                this.script = scriptOf(p, this.bot, this.script);
            }
            return;
        }
        if (i.k === "resume") {
            if (this.resumable()) this.bot.resume();
            return;
        }
        if (i.k === "forget") {
            memoryClear(i.kind, i.kind === "bot" ? this.bot.client.name : "");
            return;
        }
        const name = this.bot.client.name;
        if (i.k === "character") {
            this.answered.push({n: i.n, ...(await this.world.edit(name, i.edit))});
            await this.world.show();
            return;
        }
        const me = this.bot.client.view?.self;
        // A bot logged out is past any poke.
        if (!me || this.world.world.closed(this.bot.client.conn)) return;
        const p = i.poke;
        switch (p.k) {
            case "die":
                await this.world.kill(name);
                break;
            case "killNpc":
                await this.world.killNpc(p.index);
                break;
            case "respawn":
                await this.world.respawnNpc(p.index);
                break;
            case "attack":
                await this.world.spawnNpc(MUGGER, me.x, me.y + 1, 1, MUGGER_MINUTES);
                break;
            case "spawnNpc":
                await this.world.spawnNpc(p.id, p.x, p.y, SPAWN_RADIUS, SPAWN_MINUTES);
                break;
        }
        await this.world.show();
    }
}

/** Whether `a` and `b` hold the same texts. */
function sameFiles(a: Files, b: Files): boolean {
    if (a.size !== b.size) return false;
    for (const [p, t] of b) if (a.get(p) !== t) return false;
    return true;
}

/** `entry` compiled with `files`; else its errors, as text. */
function compiled(files: Files, entry: string): Compiled | string {
    const r = compileModules(files, entry);
    return r.ok ? r.program : r.errors.map((e) => `${e.file}: ${e.message}`).join("; ");
}

/** A run's files of one script, named `script.ts`. */
export const oneFile = (source: string): {files: Files; entry: string} => ({
    files: new Map([["script.ts", source]]),
    entry: "script.ts",
});

/** `program` set going for the bot: its variables from `from` where it still declares them, else fresh. */
function scriptOf(program: Compiled, b: LabBot, from: Script | null): Script {
    const host = hostOf(clientView(b.client, b.refs, b.followed), b.client.realm);
    return {program, ...start(program, host, from?.state, b.client.name)};
}

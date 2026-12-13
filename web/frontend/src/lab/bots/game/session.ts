// A run of the lab: a world of its own booted from a seed, its bot running a script, and the admin the lab's pokes go
// through. What happens in it follows from its start (the seed and the script) and its inputs, each
// applied at a tick boundary and logged with its tick, and from nothing else: not the wall clock, nor when the page's
// messages come. The same start and log give the same run, tick for tick.
import type {Collision} from "../../../world/play/collision.ts";
import {walkCommand} from "../../../world/play/walk.ts";
import type {Realm} from "../lang/api.ts";
import {compile} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import {start} from "../lang/run.ts";
import {clientView} from "./facts.ts";
import {LabWorld, type LabBot, type Script} from "./lab.ts";
import type {WorldExports} from "./module.ts";
import {StartRefused, startOf} from "./start.ts";
import type {QuestRow} from "../../../character/Progress.tsx";
import type {StaffEdit} from "../../../staff/api.ts";
import type {Answer, LabCharacter, Poke} from "./protocol.ts";
import {isSeed} from "./seed.ts";

/** A mugger: an aggressive NPC (NpcDefs.json, id 21) a low-levelled character is fought by on sight. */
const MUGGER = 21;
/** Where the admin waits between pokes: Tutorial Island, out of any bot's sight. */
const ADMIN_AT = {x: 216, y: 744};
const ADMIN = "Labadmin";
const BOT = "Labbot";

/** What a run starts from. `seed` is a long, as decimal text. */
export interface Origin {
    seed: string;
    source: string;
}

/**
 * What the lab does to a run once it has started: a new text of the script, a poke, or the page's `n`th edit of the
 * bot's character.
 */
export type Input =
    {k: "edit"; source: string} | {k: "poke"; poke: Poke} | {k: "character"; n: number; edit: StaffEdit};

/** An input and the tick it was applied at: before that tick's script ran. */
export interface Logged {
    tick: number;
    input: Input;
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
}

export class LabSession {
    readonly origin: Origin;
    readonly world: LabWorld;
    readonly bot: LabBot;
    /** Every input applied, in order: with the origin, all a replay of the run needs. */
    readonly log: Logged[] = [];
    script: Script;
    /** The library the scripts import (scripts/library.ts), compiled. */
    readonly library: Compiled;
    private readonly admin: LabBot;
    private readonly pending: Input[] = [];
    /** The admin's staff commands, one a tick: the server reads one command a tick from each player. */
    private readonly staff: string[] = [];
    /** What the world made of the character's edits since they were last taken. */
    private answered: Answer[] = [];

    private constructor(
        origin: Origin,
        library: Compiled,
        world: LabWorld,
        admin: LabBot,
        bot: LabBot,
        script: Script,
    ) {
        this.origin = origin;
        this.library = library;
        this.world = world;
        this.admin = admin;
        this.bot = bot;
        this.script = script;
    }

    /**
     * A run of `origin`'s script, `library` its library, from `origin`'s seed, its bot started as the script's
     * `scriptConfig.lab` says (a script's start that does not suit the realm throws, saying why);
     * its world keeping a digest of each tick when `digest`.
     */
    static async start(source: WorldSource, origin: Origin, library: Compiled, digest = false): Promise<LabSession> {
        if (!isSeed(origin.seed)) throw new Error(`not a seed: ${origin.seed}`);
        const program = compiled(origin.source, library);
        if (typeof program === "string") throw new Error(program);
        const exports = await source.load();
        const world = await LabWorld.boot(exports, source.realm, source.bundle, source.conf, source.collision, {
            boot_seed: origin.seed,
            digest: String(digest),
        });
        await exports.seed(origin.seed);
        const admin = world.join({name: ADMIN, group: 1, ...ADMIN_AT});
        const begin = startOf(program.config, source.realm);
        const bot = world.join({name: BOT, ...begin.setup});
        // The logins land with the next tick; the script starts on what the tick after shows it.
        await world.tick();
        await world.tick();
        const session = new LabSession(origin, library, world, admin, bot, scriptOf(program, library, bot, null));
        await session.made(begin.quests, begin.cache);
        return session;
    }

    /** The world's ticks so far. */
    get tick(): number {
        return this.world.ticks;
    }

    /** An input for the run, applied at the next tick boundary; a script that does not compile is said why. */
    input(i: Input): string | null {
        if (i.k === "edit") {
            const p = compiled(i.source, this.library);
            if (typeof p === "string") return p;
        }
        this.pending.push(i);
        return null;
    }

    /** The inputs that came since the last tick, applied at this tick boundary. */
    async applyInputs(): Promise<void> {
        for (const i of this.pending.splice(0)) {
            this.log.push({tick: this.tick, input: i});
            await this.apply(i);
        }
    }

    /** One tick: the inputs that came since, then the script's run and the world's tick. */
    async step(): Promise<void> {
        await this.applyInputs();
        const order = this.staff.shift();
        if (order !== undefined) {
            const said = this.admin.client.encode({kind: "chat", text: order});
            if (said) this.world.send(this.admin.client.conn, said);
        }
        const bot = this.bot;
        await this.world.step(new Map([[bot, this.script]]));
        if (bot.stopped === null && this.world.world.closed(bot.client.conn)) {
            bot.stopped = "the world logged it out";
            bot.note(`Stopped: ${bot.stopped}`);
        }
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
            const made = JSON.parse(await this.world.world.labEdit(this.bot.client.name, JSON.stringify(e))) as {
                refused?: string;
            };
            if (made.refused != null) throw new StartRefused(`scriptConfig.lab: ${made.refused}`);
        }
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
            const p = compiled(i.source, this.library);
            if (typeof p !== "string") this.script = scriptOf(p, this.library, this.bot, this.script);
            return;
        }
        if (i.k === "character") {
            const made = JSON.parse(await this.world.world.labEdit(this.bot.client.name, JSON.stringify(i.edit))) as {
                line?: string;
                refused?: string;
            };
            this.answered.push({n: i.n, line: made.line ?? null, refused: made.refused ?? null});
            return;
        }
        const me = this.bot.client.view?.self;
        // A staff command names a character in the world: one logged out is past any.
        if (!me || this.world.world.closed(this.bot.client.conn)) return;
        const name = this.bot.client.name;
        const p = i.poke;
        switch (p.k) {
            case "die":
                this.staff.push(`::kill ${name}`);
                break;
            case "coins":
                this.staff.push(`::item 10 ${String(p.amount)} ${name}`);
                break;
            case "teleport": {
                const to = this.somewhereNear(8, 20);
                if (to) this.staff.push(`::teleport ${name} ${String(to.x)} ${String(to.y)}`);
                break;
            }
            case "attack":
                this.staff.push(
                    `::teleport ${ADMIN} ${String(me.x)} ${String(me.y + 1)}`,
                    `::spawnnpc ${String(MUGGER)} 1 5`,
                    `::teleport ${ADMIN} ${String(ADMIN_AT.x)} ${String(ADMIN_AT.y)}`,
                );
                break;
        }
    }

    /** A tile the bot could walk to, between `min` and `max` tiles from it, drawn from the seed and the tick. */
    private somewhereNear(min: number, max: number): {x: number; y: number} | null {
        const w = this.bot.client.world;
        const me = this.bot.client.view?.self;
        if (!w || !me) return null;
        const random = mulberry32(
            Number(BigInt.asUintN(32, BigInt(this.origin.seed))) ^ Math.imul(this.tick, 0x9e3779b9),
        );
        for (let i = 0; i < 200; i++) {
            const x = me.x + Math.round((random() * 2 - 1) * max);
            const y = me.y + Math.round((random() * 2 - 1) * max);
            if (Math.max(Math.abs(x - me.x), Math.abs(y - me.y)) < min) continue;
            if (walkCommand(w, {kind: "tile", x, z: y})) return {x, y};
        }
        return null;
    }
}

/** A small seeded generator: numbers in [0, 1). */
function mulberry32(seed: number): () => number {
    let a = seed >>> 0;
    return () => {
        a = (a + 0x6d2b79f5) >>> 0;
        let t = a;
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

/** `source` compiled against `library`; else its errors, as text. */
function compiled(source: string, library: Compiled): Compiled | string {
    const r = compile(source, library);
    return r.ok ? r.program : r.errors.map((e) => e.message).join("; ");
}

/** `program` set going for the bot: its variables from `from` where it still declares them, else fresh. */
function scriptOf(program: Compiled, library: Compiled, b: LabBot, from: Script | null): Script {
    const fresh = start(program, library, hostOf(clientView(b.client, b.refs, b.followed), b.client.realm));
    const old = from?.state ?? {};
    for (const k of Object.keys(fresh.state)) if (Object.hasOwn(old, k)) fresh.state[k] = old[k];
    return {program, library, ...fresh};
}

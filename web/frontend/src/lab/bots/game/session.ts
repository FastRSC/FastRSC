// A run of the lab: a world of its own booted from a seed, its bot running a script, and the admin the lab's pokes go
// through. What happens in it follows from its start (the seed, the template and the script) and its inputs, each
// applied at a tick boundary and logged with its tick, and from nothing else: not the wall clock, nor when the page's
// messages come. The same start and log give the same run, tick for tick.
import type {Collision} from "../../../world/play/collision.ts";
import {walkCommand} from "../../../world/play/walk.ts";
import {compile} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import {start} from "../lang/run.ts";
import {clientView} from "./facts.ts";
import {LabWorld, type LabBot, type Script} from "./lab.ts";
import type {WorldExports} from "./module.ts";
import {placeOf} from "./places.ts";
import type {Poke} from "./protocol.ts";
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
    template: string;
    source: string;
}

/** What the lab does to a run once it has started: a new text of the script, or a poke. */
export type Input = {k: "edit"; source: string} | {k: "poke"; poke: Poke};

/** An input and the tick it was applied at: before that tick's script ran. */
export interface Logged {
    tick: number;
    input: Input;
}

/** What a run boots: a fresh instance of the world's module, its bundle and conf, and the landscape's collision. */
export interface WorldSource {
    load(): Promise<WorldExports>;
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

    /** A run of `origin`'s script, `library` its library, from `origin`'s seed, its bot logged in at its template's place. */
    static async start(source: WorldSource, origin: Origin, library: Compiled): Promise<LabSession> {
        if (!isSeed(origin.seed)) throw new Error(`not a seed: ${origin.seed}`);
        const program = compiled(origin.source, library);
        if (typeof program === "string") throw new Error(program);
        const exports = await source.load();
        const world = await LabWorld.boot(exports, source.bundle, source.conf, source.collision, {
            boot_seed: origin.seed,
        });
        await exports.seed(origin.seed);
        const admin = world.join({name: ADMIN, group: 1, ...ADMIN_AT});
        const bot = world.join({name: BOT, ...placeOf(origin.template)});
        // The logins land with the next tick; the script starts on what the tick after shows it.
        await world.tick();
        await world.tick();
        return new LabSession(origin, library, world, admin, bot, scriptOf(program, library, bot, null));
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

    /** One tick: the inputs that came since, then the script's run and the world's tick. */
    async step(): Promise<void> {
        for (const i of this.pending.splice(0)) {
            this.log.push({tick: this.tick, input: i});
            this.apply(i);
        }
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

    private apply(i: Input): void {
        if (i.k === "edit") {
            const p = compiled(i.source, this.library);
            if (typeof p !== "string") this.script = scriptOf(p, this.library, this.bot, this.script);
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
    const fresh = start(program, library, hostOf(clientView(b.client, b.refs, b.followed)));
    const old = from?.state ?? {};
    for (const k of Object.keys(fresh.state)) if (Object.hasOwn(old, k)) fresh.state[k] = old[k];
    return {program, library, ...fresh};
}

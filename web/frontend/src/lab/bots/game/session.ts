// A run of the lab: a world of its own booted from a seed, and the hosted engine's bots on its engine link (engine.ts),
// up to `MAX_BOTS` of one user, each a character's name and a script of the files, in the fixed order they joined.
// What happens in it follows from its start (the seed, the files and the bots) and its inputs, each applied at a tick
// boundary, and from nothing else: not the wall clock, nor when the page's messages come. The
// same start and log give the same run, tick for tick. What the lab's calls make is shown at their boundary (`show`):
// the world writes it on the link and the engine keeps it as a tick's, so a paused run shows it with no tick taken, and
// the scripts' next tick reads it. The bots' memory is part of the start: what the run's origin holds, and nothing the
// page keeps besides.
import type {QuestRow} from "../../../character/Progress.tsx";
import type {StaffEdit} from "../../../staff/api.ts";
import {refusalText} from "../../../world/play/session.ts";
import type {Realm} from "../lang/api.ts";
import {irJson} from "../lang/export.ts";
import type {Compiled} from "../lang/ir.ts";
import {logWith, type NoteEntry, type NoteStatus, type Templates} from "../../../home/bots/notes.ts";
import type {MemoryKind, MemoryPart} from "./engine.ts";
import {compileModules, type Files} from "../lang/modules.ts";
import {readRun, readWake, type GateReads} from "../lang/trace.ts";
import type {TickResult} from "../lang/value.ts";
import {CARRY, cpuText, TICK_LIMIT, USE_KEPT, type TickUse} from "./cpu.ts";
import {EngineLink, labToken, type Engine, type Report} from "./engine.ts";
import {LabWorld, type LogLine} from "./lab.ts";
import type {WorldExports} from "./module.ts";
import type {Answer, LabCharacter, Poke} from "./protocol.ts";
import {isSeed} from "./seed.ts";
import {StartRefused, startOf, type Start} from "./start.ts";
import {TickHistory} from "./ticks.ts";
import {
    skippedSame,
    tickSlots,
    tickWake,
    withSlots,
    wokeBy,
    wroteVars,
    type Diff,
    type Eval,
    type WakeSlot,
    type TickWake,
} from "./wake.ts";

/** The most bots a run has at once. */
export const MAX_BOTS = 8;
/** A mugger: an aggressive NPC (NpcDefs.json, id 21) a low-levelled character is fought by on sight. */
const MUGGER = 21;
/** How long a mugger an attack spawns stays, in minutes, fought or not. */
const MUGGER_MINUTES = 5;
/** An NPC spawned from the world view's menu, as ::spawnnpc's defaults spawn one (Admins.java:2900, :2912). */
const SPAWN_RADIUS = 1;
const SPAWN_MINUTES = 10;
/** Each part of memory, as a script names it. */
const MEMORY_NAMES: Record<MemoryKind, string> = {bot: "bot.memory", world: "bot.worldMemory", user: "bot.userMemory"};
/** The user whose bots the lab runs: its engine's (bot-lang-rs/engine/lab). */
const USER = "lab";
/** The script a bot runs while its files do not compile: it stands. */
const STANDS = "export function onTick(): Action {\n    return idle();\n}\n";
/** What a bot's log and its code say of a tick stopped at its limit. */
export const OUT_OF_CPU = `Out of CPU: resumes at ${cpuText(TICK_LIMIT)}`;
/** The ticks a bot's login may take before the run gives up on it. */
const LOGIN_TICKS = 20;

/** A bot of a run: the character's name, and the path of the script it runs among the files. */
export interface BotSpec {
    name: string;
    entry: string;
}

/** A character's name the lab takes: a game's username, of letters, digits and spaces, 12 at most. */
export function nameRefused(name: string, taken: readonly string[]): string | null {
    if (!/^[A-Za-z0-9][A-Za-z0-9 ]{0,10}[A-Za-z0-9]$|^[A-Za-z0-9]$/.test(name))
        return `${JSON.stringify(name)}: a bot's name is 1 to 12 letters, digits and spaces`;
    if (taken.some((t) => t.toLowerCase() === name.toLowerCase())) return `There is a bot named ${name} already`;
    return null;
}

/**
 * What a run starts from: `seed`, a long as decimal text, the files, its bots in their order, and the memory they
 * start with (none when not given).
 */
export interface Origin {
    seed: string;
    files: Files;
    bots: BotSpec[];
    memory?: MemoryPart[];
}

/**
 * What the lab does to a run once it has started: new texts of the files, a bot added or removed, and to the bot
 * `name`: a poke, the page's `n`th edit of its character, its stopped script resumed (a bot the world logged out logged
 * in again first), or a part of memory emptied (the bot's, the world's or the user's).
 */
export type Input =
    | {k: "edit"; files: Files}
    | {k: "add"; bot: BotSpec}
    | {k: "remove"; name: string}
    | {k: "poke"; name: string; poke: Poke}
    | {k: "character"; name: string; n: number; edit: StaffEdit}
    | {k: "resume"; name: string}
    | {k: "forget"; name: string; kind: MemoryKind};

/** A world booted from `seed` that no run has started on yet (LabSession.boot). */
export interface Booted {
    readonly seed: string;
    readonly digest: boolean;
    readonly world: LabWorld;
}

/** What a run boots: a fresh instance of the world's module, the realm it is, its bundle and conf, and its engine. */
export interface WorldSource {
    load(): Promise<WorldExports>;
    realm: Realm;
    bundle: Uint8Array;
    conf: string;
    /** Keys of the conf set over it, a test's: none on the page. */
    overrides?: Record<string, string>;
    /** The engine the run's bots run on, the realm's files loaded in it: one run at a time. */
    engine: Engine;
}

/** A bot of the run, and what the lab keeps of its ticks. */
export class LabBot {
    readonly seat: number;
    readonly name: string;
    readonly entry: string;
    /** The engine's number of the program it runs, and the program's IR, which an edit compares. */
    program: number;
    ir: string;
    /** It runs a script of its files, not the one a bot whose files do not compile stands with. */
    scripted: boolean;
    /** What the engine said of it after the last tick or show. */
    report: Report | null = null;
    log: LogLine[] = [];
    logged = 0;
    /** Recent ticks: why each ran its script, or did not (wake.ts). */
    evals: Eval[] = [];
    /** The reads of the script's last run the skip gate watches; null before its first. */
    gate: GateReads | null = null;
    /** What woke its script in its latest tick; null where the gate read nothing (a tick sat out). */
    wake: (TickWake & {tick: number}) | null = null;
    /** The wake strip's badges, each where the first tick to show it put it, for the program running (wake.ts). */
    slots: readonly WakeSlot[] = [];
    /** What its last ticks took of its bucket (cpu.ts), the latest last, `USE_KEPT` at most. */
    uses: TickUse[] = [];
    /** Its recent ticks, for looking back at one. */
    readonly ticks = new TickHistory();
    /** The script's latest run, and the text of the entry it ran; its profile, of the tick it ran in. */
    run: TickResult | null = null;
    runSource: string | null = null;
    profile: Uint8Array | null = null;
    /** Its variables as its templates show them, after its latest run. */
    state: Record<string, string> = {};
    /** What its script told its owner (`bot.setStatus`, `bot.log`): its status, its log, its program's templates. */
    status: NoteStatus | null = null;
    notes: NoteEntry[] = [];
    templates: Templates | null;
    /** The engine's counts of the notes taken in: the start, the status's, the log's. */
    private noted = {run: -1, seq: -1, logged: 0};
    /** The variables the last run that wrote changed, which wake the next tick (wake.ts `wroteVars`). */
    private wrote: Diff | null = null;
    stopped: string | null = null;
    /**
     * "Logged out" while its character is logged out and its script kept (the world logged it out, or refused its login
     * again; its log says which); null while it is in the world or logging in. Its script counts as stopped meanwhile.
     */
    parked: string | null = null;
    /** It logs in again from parked: its log says so once it is in. */
    private relogging = false;
    /** Its start's cache, made once it is in the world; its script held until then. */
    starting: Start | null;
    private warnings: string[] = [];
    /** The number after the last route hint logged. */
    private hinted = 0;

    constructor(
        seat: number,
        spec: BotSpec,
        program: number,
        ir: string,
        scripted: boolean,
        start: Start,
        templates: Templates | null,
    ) {
        this.templates = templates;
        this.seat = seat;
        this.name = spec.name;
        this.entry = spec.entry;
        this.program = program;
        this.ir = ir;
        this.scripted = scripted;
        this.starting = start;
    }

    /** The notes the engine has of it, those new since the last taken. */
    private takeNotes(engine: Engine): void {
        const n = engine.notes(this.seat, this.noted.seq, this.noted.run === -1 ? 0 : this.noted.logged);
        if (!n) return;
        const fresh = n.run !== this.noted.run;
        if (n.status !== undefined) this.status = n.status;
        this.notes = logWith(this.notes, fresh, fresh ? (engine.notes(this.seat, n.seq, 0)?.log ?? []) : n.log);
        this.noted = {run: n.run, seq: n.seq, logged: n.logged};
    }

    get spec(): BotSpec {
        return {name: this.name, entry: this.entry};
    }

    note(tick: number, text: string, server = false, hint?: LogLine["hint"]): void {
        const line: LogLine = {tick, n: this.logged++, text, server};
        if (hint) line.hint = hint;
        this.log.push(line);
        if (this.log.length > 400) this.log.splice(0, this.log.length - 400);
    }

    /** Whether its script runs on: not stopped, stopped with its character still in the world, or parked. */
    get resumable(): boolean {
        const r = this.report;
        return r !== null && (r.life === "parked" || (r.life === "running" && (this.stopped === null || r.inWorld)));
    }

    /** What the engine said of tick `tick`, kept: `commands` names a run's commands, `source` its entry's text. */
    took(tick: number, r: Report, engine: Engine, commands: readonly string[], source: string | null): TickUse | null {
        this.report = r;
        for (const [, text] of r.lines) this.note(tick, text, true);
        for (const [n, fx, fy, tx, ty] of r.hints) {
            if (n < this.hinted) continue;
            this.hinted = n + 1;
            const from = {x: fx, y: fy};
            const to = {x: tx, y: ty};
            this.note(tick, `No route from (${String(fx)}, ${String(fy)}) to (${String(tx)}, ${String(ty)})`, false, {
                n,
                from,
                to,
            });
        }
        let use: TickUse | null = null;
        if (r.turn !== null) {
            const wrote = this.wrote;
            const trace = engine.trace(this.seat);
            let ran: TickResult | null = null;
            if (trace.length > 0) {
                ran = readRun(trace, commands);
                // A tick stopped at its limit says so as the lab's CPU strip does, where it stopped.
                if (r.over && ran.error) ran.error = {...ran.error, message: OUT_OF_CPU};
                this.run = ran;
                this.runSource = source;
                this.profile = engine.profiled(this.seat);
                this.warned(tick, ran);
                if (ran.wrote || this.ticks.size === 0) {
                    const was = this.state;
                    this.state = engine.state(this.seat);
                    this.wrote = wroteVars(was, this.state);
                }
            }
            this.takeNotes(engine);
            const out = r.turn.k === "out";
            const w = readWake(engine.wake(this.seat));
            this.wake = w
                ? {tick, ...tickWake(w, this.gate, r), ...(r.why === "variables" && wrote ? {vars: wrote} : {})}
                : null;
            if (w?.reads) this.gate = w.reads;
            this.slots = withSlots(this.slots, tickSlots(out ? null : r.why, this.wake));
            this.evals.push(
                out
                    ? {tick, why: null, out: true}
                    : {
                          tick,
                          why: r.why,
                          woke: wokeBy(r.why, this.wake),
                          reads: this.wake?.then?.count,
                          ...(skippedSame(r.why, this.wake) ? {same: true as const} : {}),
                      },
            );
            if (this.evals.length > USE_KEPT) this.evals.splice(0, this.evals.length - USE_KEPT);
            use = {
                tick,
                interpreter: ran ? ran.work - ran.host : 0,
                // The gate's asking again is the host's answers too, a tick it skipped the whole of its work.
                host: (ran ? ran.host : 0) + Math.max(0, r.work - (ran ? ran.work : 0)),
                plan: Math.max(0, r.taken - r.work),
                by: ran ? ran.by : {},
                saved: r.saved,
                cap: CARRY,
                all: 0,
                skipped: r.turn.k !== "run",
                out: out || r.over,
                waited: false,
            };
            this.uses.push(use);
            if (this.uses.length > USE_KEPT) this.uses.splice(0, this.uses.length - USE_KEPT);
            if (r.over) this.note(tick, `⚠ ${OUT_OF_CPU}`);
        }
        if (r.life === "parked") {
            if (this.parked === null) {
                // Whatever closed its seat: the world's messages in its log say why.
                this.parked = LOGGED_OUT;
                this.stopped = LOGGED_OUT;
                this.relogging = false;
                this.note(tick, r.refused === null ? LOGGED_OUT : `Login refused: ${refusalText(r.refused)}`);
            }
        } else if (this.relogging && r.inWorld) {
            this.relogging = false;
            this.note(tick, "Logged in");
        }
        if (this.stopped === null) {
            const why = stopOf(r, this.run);
            if (why !== null) {
                this.stopped = why;
                this.note(tick, why.startsWith("Error") ? why : `Stopped: ${why}`);
            }
        }
        return use;
    }

    /** A run's warnings and what the engine said at its calls (a no route's lack), each logged once while it lasts. */
    private warned(tick: number, r: TickResult): void {
        const now: string[] = [];
        for (const m of r.marks) {
            const said = m.k === "said";
            if (!said && (m.k !== "step" || m.state !== "warn" || !m.source)) continue;
            const text = said ? m.text : `⚠ ${m.fn}: ${m.why}`;
            const key = `${String(m.at)}:${text}`;
            now.push(key);
            if (!this.warnings.includes(key)) this.note(tick, text);
        }
        this.warnings = now;
    }

    /** Its script runs on from its next tick, as from a pause; parked, once it is logged in again. */
    resumed(tick: number): void {
        this.stopped = null;
        if (this.parked !== null) {
            this.parked = null;
            this.relogging = true;
            return;
        }
        this.note(tick, "Resumed");
    }
}

/** A parked bot's status. */
const LOGGED_OUT = "Logged out";

/** Why the bot's script stopped, as its log says it; null while it runs. */
function stopOf(r: Report, run: TickResult | null): string | null {
    if (r.life === "gone") return `the world logged it out${r.gone ? ` (${r.gone})` : ""}`;
    if (r.fault !== null) return `Error: ${r.fault.replace(/^tick \d+: /, "")}`;
    if (!r.stopped) return null;
    return run?.sent.find((s) => s.packet.k === "stop")?.why ?? "the script stopped";
}

export class LabSession {
    readonly origin: Origin;
    readonly world: LabWorld;
    readonly engine: Engine;
    private readonly link: EngineLink;
    /** The run's bots, in their order: those removed are gone from it. */
    readonly bots: LabBot[] = [];
    /** The files the scripts run from. */
    files: Files;
    /** The world's ticks taken. */
    private ticks = 0;
    private seats = 0;
    private readonly commands: readonly string[];
    private readonly pending: Input[] = [];
    /** What the world made of the characters' edits since they were last taken. */
    private answered: (Answer & {name: string})[] = [];

    private constructor(origin: Origin, world: LabWorld, engine: Engine) {
        this.origin = origin;
        this.world = world;
        this.engine = engine;
        this.files = origin.files;
        this.link = new EngineLink(world.world, engine, world.realm);
        this.commands = engine.commands();
    }

    /** A world of `source` booted from `seed`, no one in it yet, for a run to start on; keeping a digest when `digest`. */
    static async boot(source: WorldSource, seed: string, digest = false): Promise<Booted> {
        if (!isSeed(seed)) throw new Error(`not a seed: ${seed}`);
        const exports = await source.load();
        const world = await LabWorld.boot(exports, source.realm, source.bundle, source.conf, {
            ...source.overrides,
            boot_seed: seed,
            digest: String(digest),
        });
        await exports.seed(seed);
        return {seed, digest, world};
    }

    /**
     * A run of `origin`'s bots from `origin`'s seed, each started as its script's `scriptConfig.lab` says (a start that
     * does not suit the realm throws, saying why); its world keeping a digest of each tick when `digest`. The world is
     * `booted` when given, else booted now. A bot whose files do not compile stands where a script with no
     * `scriptConfig.lab` starts. A run has `most` bots at most: the lab's `MAX_BOTS`, more for a test that sends a bot to
     * each of the world's shops.
     */
    static async start(
        source: WorldSource,
        origin: Origin,
        digest = false,
        booted: Booted | null = null,
        most = MAX_BOTS,
    ): Promise<LabSession> {
        if (!isSeed(origin.seed)) throw new Error(`not a seed: ${origin.seed}`);
        if (origin.bots.length > most) throw new StartRefused(`A run has ${String(most)} bots at most.`);
        const names: string[] = [];
        for (const b of origin.bots) {
            const why = nameRefused(b.name, names);
            if (why !== null) throw new StartRefused(why);
            names.push(b.name);
        }
        const made = origin.bots.map((b) => scriptOf(origin.files, b.entry));
        const starts = made.map((m) => startOf(m.program?.config, source.realm));
        if (
            booted &&
            (booted.seed !== origin.seed || booted.digest !== digest || booted.world.realm !== source.realm)
        ) {
            throw new Error(
                `a world booted from ${booted.seed} in ${booted.world.realm}, not ${origin.seed} in ${source.realm}`,
            );
        }
        const {world} = booted ?? (await LabSession.boot(source, origin.seed, digest));
        const session = new LabSession(origin, world, source.engine);
        for (const part of origin.memory ?? []) {
            if (!session.engine.memoryLoad(part))
                console.warn(`The ${MEMORY_NAMES[part.kind]} saved could not be read: it starts empty.`);
        }
        origin.bots.forEach((b, i) => session.join(b, made[i], starts[i]));
        // The logins land with the world's next ticks; each bot's start is made once it is in.
        for (let t = 0; t < LOGIN_TICKS && session.bots.some((b) => b.starting !== null); t++) await session.step();
        const late = session.bots.find((b) => b.starting !== null);
        if (late) throw new Error(`${late.name} did not log in: ${late.report?.gone ?? "no answer"}`);
        return session;
    }

    /** The world's ticks so far. */
    get tick(): number {
        return this.ticks;
    }

    /** The bot named `name`; null for none. */
    bot(name: string): LabBot | null {
        return this.bots.find((b) => b.name === name) ?? null;
    }

    /** A bot of `spec` joined: its character set up, its engine's bot added, held until its start is made. */
    private join(spec: BotSpec, made: {program: Compiled | null; ir: string}, start: Start): void {
        const seat = ++this.seats;
        const token = labToken(seat);
        if (!this.world.character({name: spec.name, ...start.setup}, token))
            throw new StartRefused(`${spec.name}: the world took no character of that name`);
        const program = this.engine.program(made.ir);
        this.engine.add(seat, program, USER, spec.name, token);
        this.engine.hold(seat, true);
        this.bots.push(
            new LabBot(seat, spec, program, made.ir, made.program !== null, start, made.program?.templates ?? null),
        );
    }

    /**
     * An input for the run, applied at the next tick boundary; one the run cannot take is said why. New texts the same
     * as the run's are none.
     */
    input(i: Input): string | null {
        if (i.k === "edit") {
            for (const b of this.bots) {
                const p = compiled(i.files, b.entry);
                if (typeof p === "string") return p;
            }
            const edits = this.pending.filter((x) => x.k === "edit");
            if (sameFiles(edits.at(-1)?.files ?? this.files, i.files)) return null;
        }
        if (i.k === "add") {
            const coming = this.pending.flatMap((x) => (x.k === "add" ? [x.bot.name] : []));
            if (this.bots.length + coming.length >= MAX_BOTS) return `A run has ${String(MAX_BOTS)} bots at most`;
            const why = nameRefused(i.bot.name, [...this.bots.map((b) => b.name), ...coming]);
            if (why !== null) return why;
            const p = compiled(this.files, i.bot.entry);
            if (typeof p === "string") return p;
            try {
                startOf(p.config, this.world.realm);
            } catch (e) {
                if (e instanceof StartRefused) return e.message;
                throw e;
            }
        }
        this.pending.push(i);
        return null;
    }

    /** The inputs that came since the last tick, applied at this tick boundary. */
    async applyInputs(): Promise<void> {
        let shown = false;
        for (const i of this.pending.splice(0)) {
            shown = (await this.apply(i)) || shown;
        }
        if (shown) await this.show();
    }

    /**
     * One tick: the inputs that came since, made at its boundary, then the world's tick and the bots' on it. A bot in
     * the world for the first time has its start made at the boundary after, its script held until then.
     */
    async step(): Promise<void> {
        await this.applyInputs();
        await this.link.tick();
        const tick = this.ticks++;
        const uses: TickUse[] = [];
        for (const b of this.bots) {
            const r = this.engine.report(b.seat);
            if (r === null) continue;
            const use = b.took(tick, r, this.engine, this.commands, this.files.get(b.entry) ?? null);
            if (use) uses.push(use);
        }
        const all = uses.reduce((n, u) => n + u.interpreter + u.host + u.plan, 0);
        for (const u of uses) u.all = all;
        for (const b of this.bots) b.ticks.record(b, b.run, b.runSource, () => b.state);
        let started = false;
        for (const b of this.bots) {
            if (b.starting === null || b.report?.inWorld !== true) continue;
            await this.started(b, b.starting);
            b.starting = null;
            this.engine.hold(b.seat, false);
            started = true;
        }
        if (started) await this.show();
    }

    /** The bot's start's cache, made as edits of its character. */
    private async started(b: LabBot, start: Start): Promise<void> {
        for (const e of start.cache) {
            const made = await this.world.edit(b.name, e);
            if (made.refused != null) throw new StartRefused(`scriptConfig.lab: ${made.refused}`);
        }
    }

    /**
     * What the lab's calls made at this boundary shown now: the world's view updates written on the link, and the
     * engine's seats keeping them as a tick's (EngineLink.shown), no tick taken.
     */
    async show(): Promise<void> {
        await this.world.world.labShow();
        this.link.shown();
        for (const b of this.bots) {
            b.report = this.engine.report(b.seat);
            for (const [, text] of b.report?.lines ?? []) b.note(this.tick, text, true);
        }
    }

    /** The bot's character as its world holds it; null while it is in none. */
    async character(name: string): Promise<LabCharacter | null> {
        const json = await this.world.world.labCharacter(name);
        return json === "" ? null : (JSON.parse(json) as LabCharacter);
    }

    /** The quests a character's stages are of. */
    quests(): QuestRow[] {
        return JSON.parse(this.world.world.labQuests()) as QuestRow[];
    }

    /** What the world made of the edits of `name`'s character since this was last asked. */
    answers(name: string): Answer[] {
        const mine = this.answered.filter((a) => a.name === name);
        this.answered = this.answered.filter((a) => a.name !== name);
        return mine.map(({n, line, refused}) => ({n, line, refused}));
    }

    /** Input `i` made now: whether it changed what the world shows. */
    private async apply(i: Input): Promise<boolean> {
        switch (i.k) {
            case "edit":
                this.files = i.files;
                for (const b of this.bots) {
                    const p = scriptOf(i.files, b.entry);
                    if (p.program === null || p.ir === b.ir) continue;
                    const program = this.engine.program(p.ir);
                    this.engine.edit(b.seat, program);
                    this.engine.freeProgram(b.program);
                    b.program = program;
                    b.ir = p.ir;
                    b.templates = p.program.templates ?? null;
                    b.slots = [];
                    b.scripted = true;
                }
                return false;
            case "add": {
                const p = scriptOf(this.files, i.bot.entry);
                this.join(i.bot, p, startOf(p.program?.config, this.world.realm));
                return false;
            }
            case "remove": {
                const b = this.bot(i.name);
                if (!b) return false;
                this.engine.leave(b.seat);
                this.bots.splice(this.bots.indexOf(b), 1);
                return false;
            }
            case "resume": {
                const b = this.bot(i.name);
                if (!b?.resumable || b.stopped === null) return false;
                this.engine.resume(b.seat);
                b.resumed(this.tick);
                return false;
            }
            case "forget":
                this.engine.memoryClear(i.kind, i.kind === "bot" ? i.name : "");
                return false;
            case "character":
                this.answered.push({name: i.name, n: i.n, ...(await this.world.edit(i.name, i.edit))});
                return true;
            case "poke":
                return this.poke(i.name, i.poke);
        }
    }

    private async poke(name: string, p: Poke): Promise<boolean> {
        const r = this.bot(name)?.report;
        // A bot logged out is past any poke.
        if (!r?.inWorld) return false;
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
                await this.world.spawnNpc(MUGGER, r.at[0], r.at[1] + 1, 1, MUGGER_MINUTES);
                break;
            case "spawnNpc":
                await this.world.spawnNpc(p.id, p.x, p.y, SPAWN_RADIUS, SPAWN_MINUTES);
                break;
        }
        return true;
    }

    /** The run's end: its link closed. */
    close(): void {
        this.link.close();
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

/** The program a bot of `entry` runs, and its IR: the one that stands while the files do not compile. */
function scriptOf(files: Files, entry: string): {program: Compiled | null; ir: string} {
    const p = compiled(files, entry);
    if (typeof p !== "string") return {program: p, ir: irJson(p)};
    const stands = compiled(new Map([["script.ts", STANDS]]), "script.ts");
    if (typeof stands === "string") throw new Error(`the standing script: ${stands}`);
    return {program: null, ir: irJson(stands)};
}

/** A run's files of one script, named `script.ts`. */
export const oneFile = (source: string): {files: Files; entry: string} => ({
    files: new Map([["script.ts", source]]),
    entry: "script.ts",
});

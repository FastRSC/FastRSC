// A script's values as the page holds them, what the runtime asks of the world (`Host`), and a tick's result. The
// runtime itself is bot-lang-rs's, run in the hosted engine (game/engine.ts).

import type {GoalState, Packet} from "../world.ts";
import type {DefKind} from "./api.ts";
import type {Span} from "./ir.ts";

/**
 * A value of a script. Characters, things and places are the host's, opaque to the script; so are commands. A def is
 * the game's data of a thing, the same value wherever it comes from.
 */
export type Value = number | string | boolean | Value[] | Fields | Handle | Def | Cmd | Tick | null | undefined;

/** A script's object, `{a: 1}`: its fields, in JavaScript's order, on no prototype. */
export interface Fields {
    readonly [field: string]: Value;
}

/** A moment, as the game's tick it is: compared and moved by its methods alone, no number (bot-lang-rs `Value::Tick`). */
export interface Tick {
    readonly tick: number;
}

/** A def: one value per def, so that `==` is a def's identity; id -1 the def of what is not there. */
export interface Def {
    readonly def: DefKind;
    readonly id: number;
}

const DEFS = new Map<string, Def>();

/** The def's value. */
export function defValue(kind: DefKind, id: number): Def {
    const key = `${kind}${id}`;
    let d = DEFS.get(key);
    if (d === undefined) {
        d = Object.freeze({def: kind, id});
        DEFS.set(key, d);
    }
    return d;
}

export interface Handle {
    /** What kind of thing it is, as the host names it. */
    handle: string;
    /** The host's own description of it. */
    of: unknown;
}

/** Where in the code: a span of a file of the program, by its index in `files`. */
export type Site = Span & {file: number};

/** A function running, where it was called from: `f` its index in the program's functions, -1 for a command. */
export type Running = Site & {fn: string; f: number};

/** A command a script made: its packet, sent if a tick returns it. */
export interface Cmd {
    cmd: Packet;
    fn: string;
    /** What it does, as the trace says it. */
    why: string;
    site: Site;
}

const isObject = (v: Value): v is Handle | Def | Cmd | Tick =>
    typeof v === "object" && v !== null && !Array.isArray(v) && Object.getPrototypeOf(v) !== null;
/** A script's object: of no prototype, as the runtime's values read. */
export const isFields = (v: Value): v is Fields =>
    typeof v === "object" && v !== null && !Array.isArray(v) && Object.getPrototypeOf(v) === null;
export const isHandle = (v: Value): v is Handle => isObject(v) && "handle" in v;
export const isDef = (v: Value): v is Def => isObject(v) && "def" in v;
export const isCmd = (v: Value): v is Cmd => isObject(v) && "cmd" in v;
export const isTick = (v: Value): v is Tick => isObject(v) && "tick" in v;

export type CompareOp = "<" | "<=" | ">" | ">=" | "==" | "!=";

export type ArithOp = "+" | "-" | "*" | "/" | "%";

/**
 * A fact a test read, as the script asked it: of me (`on` null) or of a handle, its arguments null for a property, and
 * the operation the test did on its number with `k`: `bot.level("Hits") * 2`, `k` second where `factFirst`.
 */
export interface Operand {
    on: Handle | null;
    name: string;
    args: Value[] | null;
    lin: {op: ArithOp; k: number; factFirst: boolean} | null;
}

/**
 * A test a run made of facts and numbers alone (bot-lang-rs host.rs `Test`): a fact used only as a condition, or
 * facts' numbers compared, with another's or with a number.
 */
export type Test = {k: "truthy"; a: Operand} | {k: "compare"; a: Operand; op: CompareOp; b: Operand | number};

/**
 * What an answer of the host's may spend beyond its cost (costs.ts HOST_COSTS), and what it spent: the run's, for a
 * planner that counts its own work (the runtime's `Cx::left`, `Cx::charge` and `Cx::fault`).
 */
export interface Meter {
    /** The units the tick has left. */
    left(): number;
    /** Charges work an answer took, in units: past the tick's budget, the script faults when the answer returns. */
    charge(units: number): void;
    /** The script faults with `message` when the answer returns, before what it charged: the first such alone. */
    fault(message: string): void;
}

/** What the runtime asks of the world. */
/** An input's version: two 32-bit halves. */
export type Version = readonly [number, number];

export interface Host {
    /** Handed the run's meter before it asks anything. */
    meter?(m: Meter): void;
    /**
     * Handed where to say what each of its answers from here on is read from, for the runtime's watch (`changed`): an
     * input by a name the same for the same input, what the host tells its version from, and its version as read; null
     * for nowhere. A host without it is not watched: its script runs every tick.
     */
    watched?(note: ((name: string, input: unknown, version: Version) => void) | null): void;
    /** An input's version now, from what `watched` was told of it: in bounded steps, nothing searched or changed. */
    version?(input: unknown): Version;
    bot(name: string, args: Value[] | null): Value;
    member(on: Handle, name: string, args: Value[] | null): Value;
    /**
     * A command's packet and what it does; or why it cannot be made, a warning: its target is not there; or why it
     * must not be, a fault that stops the bot: a command the target's def has on another realm only.
     */
    command(fn: string, args: Value[]): {packet: Packet; why: string} | {warn: string} | {fault: string};
    /** A def's fact: the game's data, the same all session. */
    def(d: Def, name: string): Value;
    /** The def of the kind with the id or the name; undefined when none is; why when more than one is. */
    lookup(kind: DefKind, by: "id" | "name", key: Value): Def | undefined | string;
    /**
     * Why the value, an argument, cannot be used on the realm running: a def, or a skill's name given `bot`, of another
     * realm's alone; null when it can.
     */
    lacks(v: Value): string | null;
    /**
     * A number fact of me (`on` null) or of a character or thing compared with a number, as one test: null when it is
     * not a fact the host tests so.
     */
    compare(on: Handle | null, name: string, args: Value[], op: CompareOp, rhs: number): boolean | null;
    /** A test of facts begins: what the answers from here to `tested` are read from is the test's. */
    testing?(): void;
    /**
     * The test begun came to `holds`; `test` null for one that is no `Test`. True when the host has said what it came
     * to as the one input of the facts' answers, told again from the test alone; false to keep the inputs each answer
     * was read from.
     */
    tested?(test: Test | null, holds: boolean): boolean;
    /**
     * A thing's or a def's name as the trace's words show it: a warning's condition. Asked with the trace alone, so
     * no part of what the run reads; it charges nothing. Null for no name.
     */
    shown?(v: Value): string | null;
}

/** What the trace marks at a place in the code. */
export type Mark = Site &
    /** An `if`'s condition; `parts` when it is an `&&` or `||`, whose operands are marked as tests. */
    (
        | {k: "if"; holds: boolean; parts: boolean}
        /** A condition within an expression: a ternary's, an operand of `&&` or `||`, or a yes or no returned. */
        | {k: "test"; holds: boolean}
        /** A loop, at its list or condition: how many times its body ran. */
        | {k: "loop"; n: number}
        /** A switch, at what it switches on: the value. */
        | {k: "case"; value: string}
        /** A statement run, or an operand evaluated that might not have been: of `??`, `&&`, `||` or a ternary. */
        | {k: "ran"}
        /** A call the host said something of, at the call: a no route's lack. */
        | {k: "said"; text: string}
        /**
         * A call that acts, as it returned: met (done), warn (a warning), run (commands), wait (idle). A
         * `done(WARNING)`, and a command whose target is not there, are marked warn where they are, as the `source`;
         * a `done(note)` is marked met there, its note the why. A command sent is marked run, or wait for idle.
         */
        | {k: "step"; fn: string; state: GoalState; why: string; source: boolean}
    );

/** A packet the tick sends, and the command that made it. */
export interface Sent {
    packet: Packet;
    fn: string;
    why: string;
    site: Site;
}

/** What a place in the code took of a tick, in units. */
export interface Cost extends Site {
    units: number;
}

export interface TickResult {
    /** The packets the tick sends, in order; idle sends none but is one. */
    sent: Sent[];
    /** In order, everything this tick's run decided. */
    marks: Mark[];
    /** Where the first command sent was made: the functions running, outermost first, and the command. */
    chain: Running[];
    /** A top-level variable was given another value than it had. */
    wrote: boolean;
    /** A top-level variable ends the tick with another value than it began it with: the next tick runs the script. */
    changed: boolean;
    error: (Site & {message: string}) | null;
    /** How much work the tick took, in units (api.ts): what its bot is charged. */
    work: number;
    /** The part of `work` that is the host's answers: their costs (api.ts `HOST_COSTS`) and what they charged beyond. */
    host: number;
    /** `work` by the function it was spent in, its calls of other functions apart; `onTick`'s own under its name. */
    by: Record<string, number>;
    /**
     * What each statement that ran took, with all that ran within it: the functions it called, and what the host took
     * beside the work (`aside`). A statement within another is in the other's too.
     */
    costs: Cost[];
    /** What each function that ran took, with all that ran within it, by its declaration: `onTick`'s the whole tick's. */
    totals: Cost[];
    /** What the host's answers took beside `work`: new routes' prices. In `costs` and `totals`, where asked for. */
    aside: number;
    /**
     * The tick went past its limit: it sends nothing and wrote nothing, its variables as before it, as if it had not
     * run; `error` says where it stopped. `work` and `aside` are what it took until then.
     */
    over: boolean;
    /**
     * What the tick sends, as the trace notes it where it was made: "▶ Chop Willow Tree (16, 10)", "waiting: idle";
     * empty when it sends nothing.
     */
    doing: string;
}

/**
 * A bot's state between ticks as the page reads it: its top-level variables, each file's, by its file's path and its
 * name, `scripts/miner.ts#banking`. The runtime holds the state itself; this is what it was after the last tick that
 * wrote a variable.
 */
export type State = Record<string, Value>;

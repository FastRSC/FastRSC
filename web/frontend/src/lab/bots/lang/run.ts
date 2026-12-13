// Runs a compiled bot script, one tick at a time. `onTick` runs from the top and returns the tick's action: a command
// (a packet), a list of them, or nothing (done()). Nothing is suspended between ticks, so a bot's state is
// its top-level variables alone.

import type {GoalState, Packet} from "../world.ts";
import {MAX_COMMANDS, type DefKind} from "./api.ts";
import {MAIN} from "./names.ts";
import {exprText} from "./view.ts";
import type {Compiled, Expr, Fn, Span, Stmt} from "./ir.ts";

/**
 * A value of a script. Characters, things and places are the host's, opaque to the script; so are commands. A def is
 * the game's data of a thing, the same value wherever it comes from.
 */
export type Value = number | string | boolean | Value[] | Handle | Def | Cmd | null | undefined;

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

/** Where in the code: in the library's source (`lib`) or the script's. */
export type Site = Span & {lib: boolean};

/** A function running, where it was called from. */
export type Running = Site & {fn: string; imported: boolean};

/** A command made this tick: its packet, sent if the tick returns it. */
export interface Cmd {
    cmd: Packet;
    fn: string;
    /** What it does, as the trace says it. */
    why: string;
    site: Site;
    /** The functions running when it was made, outermost first. */
    stack: Running[];
}

const isObject = (v: Value): v is Handle | Def | Cmd => typeof v === "object" && v !== null && !Array.isArray(v);
export const isHandle = (v: Value): v is Handle => isObject(v) && "handle" in v;
export const isDef = (v: Value): v is Def => isObject(v) && "def" in v;
export const isCmd = (v: Value): v is Cmd => isObject(v) && "cmd" in v;

export type CompareOp = "<" | "<=" | ">" | ">=" | "==" | "!=";

/** What the interpreter asks of the world. */
export interface Host {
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
}

const FLIP: Record<CompareOp, CompareOp> = {"<": ">", "<=": ">=", ">": "<", ">=": "<=", "==": "==", "!=": "!="};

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

export interface TickResult {
    /** The packets the tick sends, in order; idle sends none but is one. */
    sent: Sent[];
    /** In order, everything this tick's run decided. */
    marks: Mark[];
    /** Where the first command sent was made: the functions running, outermost first, and the command. */
    chain: Running[];
    /** A top-level variable changed. */
    wrote: boolean;
    error: (Site & {message: string}) | null;
    /** How much work the tick took, in nodes. */
    work: number;
}

/** What the tick sends, as the trace notes it where it was made: "▶ Chop Willow Tree (16, 10)", "waiting: idle". */
export function doingText(run: TickResult): string {
    if (run.sent.length === 0) return "";
    if (run.sent.every((x) => x.packet.k === "idle")) return "waiting: idle";
    return `▶ ${run.sent.map((x) => x.why || x.fn).join(" · ")}`;
}

/** A bot's state between ticks: its top-level variables, by name. */
export type State = Record<string, Value>;

/** A state without a prototype, so that every name, `__proto__` too, is a variable of its own. */
export const newState = (): State => Object.create(null) as State;

/** The most work one tick may take. */
export const BUDGET = 100_000;

class Fault extends Error {
    readonly span: Span;
    constructor(span: Span, message: string) {
        super(message);
        this.span = span;
    }
}

type Signal = {k: "break"} | {k: "continue"} | {k: "return"; v: Value} | null;

/** A `?.` on undefined, unwinding to its chain, which is undefined: one, made once, so that throwing it costs nothing. */
const SHORT = new Error("?.");

/**
 * A `done` with a note or a warning, as the tick says why: its text, and for a warning the condition that led to it,
 * once known.
 */
interface DoneNote {
    mark: Mark & {k: "step"};
    warning: boolean;
    text: string | null;
    cond: string | null;
    /** The call depth it was made at: only that function's own conditions explain it. */
    depth: number;
}

/** Runs the top level once: the variables' first values (the `let`s, the bot's state) and the constants. */
export function start(p: Compiled, lib: Compiled | null, host: Host): {state: State; consts: State} {
    const r = new Run(p, lib, newState(), newState(), host);
    for (const g of p.globals) {
        const v = r.expr(g.init, []);
        if (g.mutable) r.state[g.name] = v;
        else r.consts[g.name] = v;
    }
    return {state: r.state, consts: r.consts};
}

/** One tick: `onTick` from the top; what it returns is sent. `state` is updated in place. */
export function tick(p: Compiled, lib: Compiled | null, state: State, consts: State, host: Host): TickResult {
    const r = new Run(p, lib, state, consts, host);
    const main = p.fns[MAIN];
    let sent: Sent[] = [];
    let chain: Running[] = [];
    let error: TickResult["error"] = null;
    try {
        const v = r.call(main, [], main);
        // Fallen off its end: at its closing brace.
        const at = r.returnedAt ?? {at: main.end - 1, end: main.end};
        if (v === undefined) throw new Fault(at, `${MAIN} returned no action.`);
        const cmds: Cmd[] = [];
        if (!flatten(v, cmds)) throw new Fault(at, `Not an action: ${literal(v)}.`);
        if (cmds.filter((c) => c.cmd.k !== "idle").length > MAX_COMMANDS) {
            throw new Fault(at, `More than ${MAX_COMMANDS} commands in one tick.`);
        }
        sent = cmds.map((c) => ({packet: c.cmd, fn: c.fn, why: c.why, site: c.site}));
        for (const c of cmds) {
            const state = c.cmd.k === "idle" ? "wait" : "run";
            r.marks.push({...c.site, k: "step", fn: c.fn, state, why: c.why, source: true});
        }
        const first = cmds.at(0);
        if (first) chain = [...first.stack, {...first.site, fn: first.fn, imported: false}];
    } catch (e) {
        if (!(e instanceof Fault)) throw e;
        // A fault unwinds without restoring the caller's: lib is the code's it happened in.
        error = {...e.span, lib: r.lib, message: e.message};
    }
    return {sent, marks: r.marks, chain, wrote: r.wrote, error, work: r.work};
}

/** The commands of a returned action, in order: lists flattened, done() dropped. False when not an action. */
function flatten(v: Value, out: Cmd[]): boolean {
    if (v === null) return true;
    if (Array.isArray(v)) return v.every((x) => flatten(x, out));
    if (v === undefined || !isCmd(v)) return false;
    out.push(v);
    return true;
}

/** A value as code writes it: lists in brackets, text quoted. */
function literal(v: Value): string {
    if (Array.isArray(v)) return `[${v.map(literal).join(", ")}]`;
    return typeof v === "string" ? JSON.stringify(v) : show(v);
}

class Run {
    readonly marks: Mark[] = [];
    /** The functions running, outermost first; onTick is not among them. */
    private readonly stack: Running[] = [];
    /** The function running: whose source the spans are in. */
    lib = false;
    /** Where the null last returned came from: a done() with a note or a warning, or a bare done(). */
    private nullFrom: DoneNote | "done" | null = null;
    /** The return statement that ended the last call: onTick's, once it has returned; null when it fell off its end. */
    returnedAt: Span | null = null;
    wrote = false;
    work = 0;

    private readonly script: Record<string, Fn>;
    private readonly library: Record<string, Fn>;
    readonly state: State;
    readonly consts: State;
    private readonly host: Host;

    constructor(p: Compiled, lib: Compiled | null, state: State, consts: State, host: Host) {
        this.script = p.fns;
        this.library = lib?.fns ?? {};
        this.state = state;
        this.consts = consts;
        this.host = host;
    }

    /** A top-level variable's value: the state's, or a constant's. */
    private global(name: string): Value {
        if (Object.hasOwn(this.state, name)) return this.state[name];
        return Object.hasOwn(this.consts, name) ? this.consts[name] : undefined;
    }

    /** A function by name: imported from the library, or of the module running (the library's own, in its code). */
    private fn(name: string, imported: boolean): Fn {
        return imported || this.lib ? this.library[name] : this.script[name];
    }

    private count(at: Span) {
        if (++this.work > BUDGET)
            throw new Fault(at, `More than ${BUDGET} steps of work in one tick: a loop that never ends?`);
    }

    call(f: Fn, args: Value[], at: Span): Value {
        if (this.stack.length > 64) throw new Fault(at, "Functions call each other too deep.");
        const locals: Value[] = new Array<Value>(f.slots).fill(undefined);
        f.params.forEach((_, i) => (locals[i] = args[i]));
        const caller = this.lib;
        this.lib = f.library;
        const s = this.block(f.body, locals);
        this.lib = caller;
        if (s?.k === "return") return s.v;
        this.returnedAt = null;
        return undefined;
    }

    private block(stmts: Stmt[], locals: Value[]): Signal {
        for (const s of stmts) {
            const r = this.stmt(s, locals);
            if (r) return r;
        }
        return null;
    }

    private stmt(s: Stmt, locals: Value[]): Signal {
        this.count(s);
        this.ran(s);
        switch (s.k) {
            case "let":
                locals[s.slot] = this.expr(s.init, locals);
                return null;
            case "set": {
                const t = s.target;
                const old = t.k === "local" ? locals[t.slot] : this.state[t.name];
                const v = this.expr(s.e, locals);
                const next = s.op === "=" ? v : arith(s, s.op.slice(0, 1), old, v);
                if (t.k === "local") locals[t.slot] = next;
                else if (this.state[t.name] !== next) {
                    this.state[t.name] = next;
                    this.wrote = true;
                }
                return null;
            }
            case "expr":
                this.expr(s.e, locals);
                return null;
            case "if": {
                const holds = truthy(this.expr(s.c, locals));
                this.marks.push({at: s.c.at, end: s.c.end, lib: this.lib, k: "if", holds, parts: isJoin(s.c)});
                const r = holds ? this.block(s.then, locals) : s.else ? this.block(s.else, locals) : null;
                if (r?.k === "return" && r.v === null) this.explain(s.c, holds, locals);
                return r;
            }
            case "while": {
                let n = 0;
                const loop = {at: s.c.at, end: s.c.end, lib: this.lib, k: "loop" as const, n};
                this.marks.push(loop);
                while (truthy(this.expr(s.c, locals))) {
                    this.count(s);
                    loop.n = ++n;
                    const r = this.block(s.body, locals);
                    if (r?.k === "break") break;
                    if (r?.k === "return") return r;
                }
                return null;
            }
            case "for": {
                const list = this.expr(s.of, locals);
                if (!Array.isArray(list)) throw new Fault(s.of, "for…of needs a list.");
                let n = 0;
                const loop = {at: s.of.at, end: s.of.end, lib: this.lib, k: "loop" as const, n};
                this.marks.push(loop);
                for (const x of list) {
                    this.count(s);
                    loop.n = ++n;
                    locals[s.slot] = x;
                    const r = this.block(s.body, locals);
                    if (r?.k === "break") break;
                    if (r?.k === "return") return r;
                }
                return null;
            }
            case "switch": {
                const v = this.expr(s.e, locals);
                this.marks.push({at: s.e.at, end: s.e.end, lib: this.lib, k: "case", value: literal(v)});
                let i = s.cases.findIndex((c) => c.test != null && this.expr(c.test, locals) === v);
                if (i < 0) i = s.cases.findIndex((c) => c.test == null);
                if (i < 0) return null;
                for (const c of s.cases.slice(i)) {
                    const r = this.block(c.body, locals);
                    if (r?.k === "break") return null;
                    if (r) return r;
                }
                return null;
            }
            case "break":
            case "continue":
                return {k: s.k};
            case "return": {
                this.nullFrom = null;
                const v = s.e ? this.expr(s.e, locals) : undefined;
                this.returnedAt = s;
                // A function that answers yes or no is a condition: what it returned is marked as one.
                if (s.e && typeof v === "boolean" && !isJoin(s.e))
                    this.marks.push({at: s.e.at, end: s.e.end, lib: this.lib, k: "test", holds: v});
                return {k: "return", v};
            }
        }
    }

    /** A warning just returned through a condition of its own function: the condition, as it read, is its why. */
    private explain(c: Expr, holds: boolean, locals: Value[]) {
        const n = this.nullFrom;
        if (n == null || n === "done" || !n.warning || n.cond != null || n.depth !== this.stack.length) return;
        n.cond = this.say(holds ? c : {...c, k: "un", op: "!", e: c}, locals);
        n.mark.why = warningText(n);
    }

    expr(e: Expr, locals: Value[]): Value {
        this.count(e);
        switch (e.k) {
            case "lit":
                return e.v;
            case "undef":
                return undefined;
            case "list":
                return e.items.flatMap((x) => {
                    if (x.k !== "spread") return [this.expr(x, locals)];
                    const v = this.expr(x.e, locals);
                    if (!Array.isArray(v)) throw new Fault(x, "Only a list is spread.");
                    return v;
                });
            case "spread":
                throw new Fault(e, "Spread is only in a list.");
            case "tmpl":
                return e.head + e.parts.map((p) => show(this.expr(p.e, locals)) + p.text).join("");
            case "local":
                return locals[e.slot];
            case "global":
                return this.global(e.name);
            case "un": {
                const v = this.expr(e.e, locals);
                if (e.op === "!") return !truthy(v);
                return e.op === "-" ? -num(e, v) : num(e, v);
            }
            case "bin": {
                if (e.op === "&&" || e.op === "||") {
                    const l = this.test(e.l, locals);
                    if (truthy(l) === (e.op === "||")) return l;
                    this.ran(e.r);
                    return this.test(e.r, locals);
                }
                if (e.op === "??") {
                    const l = this.expr(e.l, locals);
                    if (l !== null && l !== undefined) return l;
                    this.ran(e.r);
                    return this.expr(e.r, locals);
                }
                if (e.op === "<" || e.op === "<=" || e.op === ">" || e.op === ">=" || e.op === "==" || e.op === "!=") {
                    const tested = this.factTest(e.l, e.op, e.r, locals) ?? this.factTest(e.r, FLIP[e.op], e.l, locals);
                    if (tested != null) return tested;
                }
                const l = this.expr(e.l, locals);
                const r = this.expr(e.r, locals);
                // `==` and `===` are one operator here: the one pair they part on is refused.
                if ((e.op === "==" || e.op === "!=") && l == null && r == null && l !== r)
                    throw new Fault(e, "An action is never undefined: test it with ??.");
                if (e.op === "==") return l === r;
                if (e.op === "!=") return l !== r;
                if (e.op === "<" || e.op === "<=" || e.op === ">" || e.op === ">=") return compare(e, e.op, l, r);
                return arith(e, e.op, l, r);
            }
            case "cond": {
                const holds = truthy(this.test(e.c, locals));
                const branch = holds ? e.t : e.f;
                this.ran(branch);
                const v = this.expr(branch, locals);
                if (v === null) this.explain(e.c, holds, locals);
                return v;
            }
            case "call":
                return this.callFn(e, locals);
            case "cmd":
                return this.command(e, locals);
            case "done": {
                if (!e.warning && e.msg == null) {
                    this.nullFrom = "done";
                    return null;
                }
                const text = e.msg ? show(this.expr(e.msg, locals)) : null;
                const mark: DoneNote["mark"] = {
                    at: e.at,
                    end: e.end,
                    lib: this.lib,
                    k: "step",
                    fn: this.running(),
                    state: e.warning ? "warn" : "met",
                    why: "",
                    source: true,
                };
                const note: DoneNote = {mark, warning: e.warning, text, cond: null, depth: this.stack.length};
                mark.why = e.warning ? warningText(note) : (text ?? "");
                this.marks.push(mark);
                this.nullFrom = note;
                return null;
            }
            case "bot": {
                const args = e.args?.map((a) => this.expr(a, locals)) ?? null;
                if (args) this.usable(e, args, true);
                return this.host.bot(e.name, args);
            }
            case "def":
                return defValue(e.kind, e.id);
            case "defOf": {
                const d = this.host.lookup(e.kind, e.by, this.expr(e.e, locals));
                if (typeof d === "string") throw new Fault(e, d);
                return d;
            }
            case "chain":
                return this.short(e.e, locals);
            case "member": {
                const on = this.expr(e.e, locals);
                if (on === undefined && e.opt) throw SHORT;
                const args = e.args?.map((a) => this.expr(a, locals)) ?? null;
                if (args) this.usable(e, args, false);
                if (Array.isArray(on)) {
                    if (e.name === "length") return on.length;
                    if (e.name === "includes" && args) return on.includes(args[0]);
                    if (e.name === "indexOf" && args) return on.indexOf(args[0]);
                    if (e.name === "at" && args) return on.at(num(e, args[0]));
                    throw new Fault(e, `A list has no ${e.name}.`);
                }
                if (typeof on === "string") {
                    if (e.name === "length") return on.length;
                    const text = typeof args?.[0] === "string" ? args[0] : "";
                    if (e.name === "includes") return on.includes(text);
                    if (e.name === "indexOf") return on.indexOf(text);
                    throw new Fault(e, `A string has no ${e.name}.`);
                }
                if (on === undefined) throw new Fault(e, `undefined has no ${e.name}: test for undefined first.`);
                if (isDef(on)) {
                    if (args) throw new Fault(e, `A def has no ${e.name}.`);
                    return this.host.def(on, e.name);
                }
                if (!isHandle(on)) throw new Fault(e, `Not something with a ${e.name}.`);
                return this.host.member(on, e.name, args);
            }
            case "math": {
                if (e.name === "list") {
                    const v = this.expr(e.args[0], locals);
                    return Array.isArray(v) ? v : [v];
                }
                const xs = e.args.map((a) => num(e, this.expr(a, locals)));
                return Math[e.name as "min"](...xs);
            }
            case "index": {
                const on = this.expr(e.e, locals);
                const i = num(e.i, this.expr(e.i, locals));
                if (!Array.isArray(on)) throw new Fault(e, "Only a list is indexed.");
                return on[i];
            }
        }
    }

    /**
     * A condition's value, marked held or not. An `&&` or `||` is not marked as a whole: its operands are, as far as
     * they were evaluated.
     */
    private test(c: Expr, locals: Value[]): Value {
        const v = this.expr(c, locals);
        if (!isJoin(c)) this.marks.push({at: c.at, end: c.end, lib: this.lib, k: "test", holds: truthy(v)});
        return v;
    }

    /** Faults on an argument the realm running cannot use: a def, or a skill of `bot`'s, of another realm's alone. */
    private usable(at: Span, args: Value[], bot: boolean) {
        for (const a of args) {
            for (const x of Array.isArray(a) ? a : [a]) {
                if (!isDef(x) && !(bot && typeof x === "string")) continue;
                const why = this.host.lacks(x);
                if (why !== null) throw new Fault(at, why);
            }
        }
    }

    /** Marks a statement as run, or an operand as evaluated. */
    private ran(at: Span) {
        this.marks.push({at: at.at, end: at.end, lib: this.lib, k: "ran"});
    }

    /** The function the code running is in. */
    private running(): string {
        return this.stack.at(-1)?.fn ?? MAIN;
    }

    /** A call of the script's or the library's: one that acts is marked with what it returned. */
    private callFn(e: Expr & {k: "call"}, locals: Value[]): Value {
        const f = this.fn(e.fn, e.imported);
        const args = e.args.map((a) => this.expr(a, locals));
        const lib = this.lib;
        this.stack.push({at: e.at, end: e.end, lib, fn: e.fn, imported: e.imported});
        const v = this.call(f, args, e);
        this.stack.pop();
        if (!f.acts) return v;
        let state: GoalState;
        let why = "";
        if (v === null) {
            const n = this.nullFrom;
            state = n != null && n !== "done" && n.warning ? "warn" : "met";
            if (n != null && n !== "done") why = n.mark.why;
        } else {
            const cmds: Cmd[] = [];
            collect(v, cmds);
            state = cmds.length > 0 && cmds.every((c) => c.cmd.k === "idle") ? "wait" : "run";
            why = cmds.at(0)?.why ?? "";
            this.nullFrom = null;
        }
        this.marks.push({at: e.at, end: e.end, lib, k: "step", fn: e.fn, state, why, source: false});
        return v;
    }

    /** A command: its packet, made now and sent if the tick returns it; null, a warning, when its target is not there. */
    private command(e: Expr & {k: "cmd"}, locals: Value[]): Value {
        const args = e.args.map((a) => this.expr(a, locals));
        this.usable(e, args, false);
        const site = {at: e.at, end: e.end, lib: this.lib};
        const made = this.host.command(e.fn, args);
        if ("fault" in made) throw new Fault(e, made.fault);
        if ("warn" in made) {
            const mark: DoneNote["mark"] = {...site, k: "step", fn: e.fn, state: "warn", why: made.warn, source: true};
            this.marks.push(mark);
            this.nullFrom = {mark, warning: true, text: made.warn, cond: null, depth: -1};
            return null;
        }
        return {cmd: made.packet, fn: e.fn, why: made.why, site, stack: [...this.stack]};
    }

    /** `fact op x`, with x a number, as the host's test; null when `fact` is not a fact the host tests. */
    private factTest(fact: Expr, op: CompareOp, other: Expr, locals: Value[]): boolean | null {
        if (fact.k !== "bot" && fact.k !== "member") return null;
        if (other.k === "bot" || other.k === "member") return null;
        const on = fact.k === "member" ? this.expr(fact.e, locals) : null;
        if (on !== null && (on === undefined || !isHandle(on))) return null;
        const args = (fact.args ?? []).map((a) => this.expr(a, locals));
        this.usable(fact, args, fact.k === "bot");
        const rhs = this.expr(other, locals);
        if (typeof rhs !== "number") return null;
        this.count(fact);
        return this.host.compare(on, fact.name, args, op, rhs);
    }

    /** `e`'s value, undefined where a `?.` in it met undefined. */
    private short(e: Expr, locals: Value[]): Value {
        try {
            return this.expr(e, locals);
        } catch (x) {
            if (x !== SHORT) throw x;
            return undefined;
        }
    }

    /** A condition in words, its variables as their values: "No shop sells Rune axe". */
    private say(c: Expr, locals: Value[]): string {
        // A thing or a def the script holds reads as its name, or as the variable's when it is not there or undefined;
        // a fact of one, as the fact's value.
        const named = (v: Value) => {
            if (v === undefined) return null;
            if (isDef(v)) return defName(v);
            if (Array.isArray(v) && v.length > 0 && v.every(isDef)) return valueText(v.map(defName));
            if (!isHandle(v)) return valueText(v);
            const name =
                v.handle === "player" ? this.host.member(v, "name", null) : defName(this.host.member(v, "def", null));
            return typeof name === "string" && name !== "" ? name : null;
        };
        const defName = (d: Value) => (isDef(d) ? show(this.host.def(d, "name")) : "");
        const text = exprText(c, (e) =>
            e.k === "local"
                ? named(locals[e.slot])
                : e.k === "global"
                  ? named(this.global(e.name))
                  : e.k === "member" && (e.e.k === "local" || e.e.k === "global")
                    ? named(this.short(e, locals))
                    : null,
        );
        return text.charAt(0).toUpperCase() + text.slice(1);
    }
}

/** A warning's why: its text, then the condition that led to it; either alone; "no reason given" with neither. */
function warningText(n: DoneNote): string {
    if (n.text != null && n.cond != null) return `${n.text} (${n.cond})`;
    return n.text ?? n.cond ?? "no reason given";
}

/** The commands in a value, as `flatten` finds them, without judging the rest. */
function collect(v: Value, out: Cmd[]) {
    if (Array.isArray(v)) for (const x of v) collect(x, out);
    else if (v != null && isCmd(v)) out.push(v);
}

/** An `&&` or `||`: a condition made of others. */
const isJoin = (e: Expr) => e.k === "bin" && (e.op === "&&" || e.op === "||");

/** As `if` reads a value: lists, handles and commands are objects, so always true; null is false. */
function truthy(v: Value): boolean {
    return v !== null && (typeof v === "object" || Boolean(v));
}

function num(at: Span, v: Value): number {
    if (typeof v !== "number") throw new Fault(at, "Not a number.");
    return v;
}

function compare(at: Span, op: "<" | "<=" | ">" | ">=", l: Value, r: Value): boolean {
    if (typeof l === "string" && typeof r === "string") {
        return op === "<" ? l < r : op === "<=" ? l <= r : op === ">" ? l > r : l >= r;
    }
    const a = num(at, l);
    const b = num(at, r);
    return op === "<" ? a < b : op === "<=" ? a <= b : op === ">" ? a > b : a >= b;
}

function arith(at: Span, op: string, l: Value, r: Value): Value {
    if (op === "+" && (typeof l === "string" || typeof r === "string")) return show(l) + show(r);
    const a = num(at, l);
    const b = num(at, r);
    switch (op) {
        case "+":
            return a + b;
        case "-":
            return a - b;
        case "*":
            return a * b;
        case "/":
            return a / b;
        default:
            return a % b;
    }
}

/** A value in words: a list as "a, b or c". */
function valueText(v: Value): string {
    if (Array.isArray(v))
        return v.length > 1 ? `${v.slice(0, -1).map(show).join(", ")} or ${show(v.at(-1))}` : show(v[0]);
    return show(v);
}

/** A value as a template string shows it. */
export function show(v: Value): string {
    if (Array.isArray(v)) return v.map(show).join(",");
    if (v !== null && typeof v === "object")
        return "cmd" in v ? `[${v.fn}]` : "def" in v ? `[${v.def}]` : `[${v.handle}]`;
    return String(v);
}

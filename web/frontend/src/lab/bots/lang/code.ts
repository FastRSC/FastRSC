// The latest tick's trace and the errors as marks on a script's lines, for the code editor.

import type {Compiled, CompileError, Expr, Span, Stmt} from "./ir.ts";
import type {Mark, TickResult} from "./run.ts";

/** Each line's first offset. */
export function lineStarts(src: string): number[] {
    const starts = [0];
    for (let i = 0; i < src.length; i++) if (src[i] === "\n") starts.push(i + 1);
    return starts;
}

/** The line (from 0) an offset is on. */
export function lineOf(starts: number[], at: number): number {
    let lo = 0;
    let hi = starts.length - 1;
    while (lo < hi) {
        const mid = (lo + hi + 1) >> 1;
        if (starts[mid] <= at) lo = mid;
        else hi = mid - 1;
    }
    return lo;
}

/** A note at a line's end: a done's note, why something could not be done, what the tick sends, an error. */
export interface Note {
    line: number;
    cls: "info" | "warn" | "run" | "error";
    text: string;
}

/** Code tinted: faded, as not run this tick; a condition, green as it held or red as not; the calls the tick's action came through; an error. */
export interface Tint extends Span {
    cls: "faded" | "held" | "not" | "acting" | "error";
}

/** A short note right after a piece of code: what it came to. */
export interface Hint {
    at: number;
    cls: "info" | "done" | "act" | "warn";
    text: string;
}

/** What a call came to, as the icon after it. */
const OUTCOME = {
    met: {cls: "done", text: "✓"},
    run: {cls: "act", text: "▶"},
    wait: {cls: "act", text: "⏸"},
    warn: {cls: "warn", text: "⚠"},
} as const;

const key = (x: Span) => `${x.at}:${x.end}`;

/**
 * A tick on the code, one meaning to each look:
 * - faded: did not run this tick (a statement, a branch or rung not reached, a function not called);
 * - a condition: a green background when it held, red when not;
 * - grey, after code: a loop ran ×n, a switch → its value;
 * - an icon after a call, what it came to: done ✓ (green), sent ▶ or idle ⏸ (gold), a warning ⚠ (orange);
 * - gold: the calls the tick's action came through, and at the line's end what it sends;
 * - at the line's end, a done's note (grey), and a warning's why (orange);
 * - red: errors.
 */
export function marksOn(
    src: string,
    run: TickResult | null,
    errors: CompileError[],
    /** The program `src` compiled to. */
    program: Compiled | null,
    /** Whether `src` is the library's: the marks shown are those in it. */
    library = false,
): {notes: Note[]; tints: Tint[]; hints: Hint[]} {
    const starts = lineStarts(src);
    const notes: Note[] = [];
    const tints: Tint[] = [];
    const hints: Hint[] = [];
    const note = (at: number, cls: Note["cls"], text: string) => {
        const line = lineOf(starts, at);
        if (!notes.some((n) => n.line === line && n.text === text)) notes.push({line, cls, text});
    };
    for (const e of errors) {
        tints.push({at: e.at, end: Math.max(e.end, e.at + 1), cls: "error"});
        note(e.at, "error", e.message);
    }
    if (!run) return {notes, tints, hints};
    const mine = run.marks.filter((m) => m.lib === library);
    if (program) fadeNotRun(program, library, new Set(mine.filter((m) => m.k === "ran").map(key)), tints);
    // A place marked again later in the tick (a loop, a function called twice) shows its latest.
    const latest = new Map<string, Mark>();
    for (const m of mine) if (m.k !== "ran") latest.set(`${m.k}:${key(m)}`, m);
    const yesNo = (m: Span, holds: boolean) => tints.push({at: m.at, end: m.end, cls: holds ? "held" : "not"});
    for (const m of latest.values()) {
        switch (m.k) {
            case "if":
                if (!m.parts) yesNo(m, m.holds);
                break;
            case "test":
                yesNo(m, m.holds);
                break;
            case "loop":
                hints.push({at: m.end, cls: "info", text: `×${m.n}`});
                break;
            case "case":
                hints.push({at: m.end, cls: "info", text: `→ ${m.value}`});
                break;
            case "step":
                hints.push({at: m.end, ...OUTCOME[m.state]});
                if (m.state === "warn") note(m.end, "warn", m.why);
                else if (m.state === "met" && m.why !== "") note(m.end, "info", m.why);
                break;
        }
    }
    // The calls the tick's first command came from, as far as they are this script's, noted with what it sends.
    const chain = run.chain.filter((c) => c.lib === library);
    for (const c of chain) tints.push({at: c.at, end: c.end, cls: "acting"});
    const last = chain.at(-1);
    const sends = run.sent.filter((x) => x.packet.k !== "idle").map((x) => x.why || x.fn);
    if (last && sends.length > 0) note(last.end, "run", sends.join(" · "));
    if (run.error?.lib === library) {
        tints.push({at: run.error.at, end: run.error.end, cls: "error"});
        note(run.error.at, "error", run.error.message);
    }
    return {notes, tints, hints};
}

/** Fades what did not run: statements, operands that may not be evaluated, and functions not called. */
function fadeNotRun(p: Compiled, library: boolean, ran: Set<string>, tints: Tint[]) {
    const fade = (x: Span) => {
        tints.push({at: x.at, end: x.end, cls: "faded"});
    };
    const stmts = (list: Stmt[]) => {
        for (const s of list) stmt(s);
    };
    const exprs = (list: readonly Expr[] | null) => {
        for (const e of list ?? []) expr(e);
    };
    /** An operand that is not always evaluated: faded when it was not, else looked into. */
    const maybe = (e: Expr) => {
        if (ran.has(key(e))) expr(e);
        else fade(e);
    };
    function stmt(s: Stmt): void {
        if (!ran.has(key(s))) {
            fade(s);
            return;
        }
        switch (s.k) {
            case "let":
                expr(s.init);
                break;
            case "set":
            case "expr":
                expr(s.e);
                break;
            case "return":
                if (s.e) expr(s.e);
                break;
            case "if":
                expr(s.c);
                stmts(s.then);
                if (s.else) stmts(s.else);
                break;
            case "while":
                expr(s.c);
                stmts(s.body);
                break;
            case "for":
                expr(s.of);
                stmts(s.body);
                break;
            case "switch":
                expr(s.e);
                for (const c of s.cases) {
                    if (c.test) expr(c.test);
                    stmts(c.body);
                }
                break;
            default:
                break;
        }
    }
    function expr(e: Expr): void {
        switch (e.k) {
            case "bin":
                expr(e.l);
                if (e.op === "??" || e.op === "&&" || e.op === "||") maybe(e.r);
                else expr(e.r);
                break;
            case "cond":
                expr(e.c);
                maybe(e.t);
                maybe(e.f);
                break;
            case "list":
                exprs(e.items);
                break;
            case "spread":
            case "un":
                expr(e.e);
                break;
            case "tmpl":
                exprs(e.parts.map((x) => x.e));
                break;
            case "call":
            case "cmd":
            case "math":
            case "bot":
                exprs(e.args);
                break;
            case "member":
                expr(e.e);
                exprs(e.args);
                break;
            case "index":
                expr(e.e);
                expr(e.i);
                break;
            case "done":
                if (e.msg) expr(e.msg);
                break;
            default:
                break;
        }
    }
    for (const f of Object.values(p.fns)) {
        if (f.library !== library) continue;
        if (f.body.some((s) => ran.has(key(s)))) stmts(f.body);
        else fade(f);
    }
}

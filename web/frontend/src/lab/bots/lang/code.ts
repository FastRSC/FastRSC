// The latest tick's trace and the errors as marks on a script's lines, for the code editor.

import type {Compiled, CompileError, Expr, Span, Stmt} from "./ir.ts";
import type {Cost, Mark, TickResult} from "./value.ts";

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

/**
 * What a line took of the tick, in units, its part of the tick's all, 0 to 1, and how hot that is: 0 for a line among
 * the others, up to 3 for one with most of the tick.
 */
export interface LineCost {
    line: number;
    units: number;
    part: number;
    heat: 0 | 1 | 2 | 3;
}

/** The parts of a tick from which a line is warm, warmer and hot. */
const HEAT = [0.1, 1 / 3, 2 / 3];

/**
 * What each line of `file` took of the tick `run`: its statements' costs and, on a function's first line, the
 * function's total, each with all that ran within it, so a call's line has what it called and a loop's all its runs.
 * A line's are those that begin on it, one within another counted once.
 */
export function lineCosts(src: string, run: TickResult, file: number): LineCost[] {
    const starts = lineStarts(src);
    const lines = new Map<number, Cost[]>();
    for (const c of [...run.totals, ...run.costs]) {
        if (c.file !== file) continue;
        const line = lineOf(starts, c.at);
        const on = lines.get(line) ?? [];
        // Within one already on the line: in its cost.
        if (on.some((o) => o.at <= c.at && c.end <= o.end)) continue;
        lines.set(line, [...on.filter((o) => !(c.at <= o.at && o.end <= c.end)), c]);
    }
    const all = run.work + run.aside;
    return [...lines]
        .map(([line, on]) => {
            const units = on.reduce((n, c) => n + c.units, 0);
            const part = all > 0 ? Math.min(1, units / all) : 0;
            return {line, units, part, heat: HEAT.filter((h) => part >= h).length as LineCost["heat"]};
        })
        .filter((c) => c.units > 0)
        .sort((a, b) => a.line - b.line);
}

/**
 * Code tinted: faded, as not run this tick; a condition, green as it held or red as not; the calls the tick's action
 * came through; a called function's name, coloured by what the call came to; an error. `hover` says it in words.
 */
export interface Tint extends Span {
    cls: "faded" | "held" | "not" | "acting" | "met" | "sent" | "idle" | "warn" | "error";
    hover?: string;
}

/** What a call came to: its name's tint and the words its hover shows. */
const OUTCOME = {
    met: {cls: "met", hover: "Done"},
    run: {cls: "sent", hover: "Sent a command"},
    wait: {cls: "idle", hover: "Idle"},
    warn: {cls: "warn", hover: "Done with a warning"},
} as const;

const key = (x: Span) => `${x.at}:${x.end}`;

/**
 * A tick on the code, one meaning to each look:
 * - faded: did not run this tick (a statement, a branch or rung not reached, a function not called);
 * - a condition: a green background when it held, red when not;
 * - grey, at the line's end: a loop ran ×n, a switch → its value;
 * - a called function's name, coloured by what the call came to: done (green), sent or idle (gold), a warning
 *   (orange), said in words on hover;
 * - gold: the calls the tick's action came through, and at the line's end what it sends;
 * - at the line's end, a done's note (grey), and a warning's why (orange);
 * - red: errors.
 * And what each line took (`lineCosts`), for the line's end, after its notes.
 */
export function marksOn(
    src: string,
    run: TickResult | null,
    errors: CompileError[],
    /** The program `src` is a file of. */
    program: Compiled | null,
    /** `src`'s file, by its index in the program's files: the marks shown are those in it. */
    file = 0,
): {notes: Note[]; tints: Tint[]; costs: LineCost[]} {
    const starts = lineStarts(src);
    const notes: Note[] = [];
    const tints: Tint[] = [];
    const note = (at: number, cls: Note["cls"], text: string) => {
        const line = lineOf(starts, at);
        if (!notes.some((n) => n.line === line && n.text === text)) notes.push({line, cls, text});
    };
    for (const e of errors) {
        tints.push({at: e.at, end: Math.max(e.end, e.at + 1), cls: "error"});
        note(e.at, "error", e.message);
    }
    if (!run) return {notes, tints, costs: []};
    const mine = run.marks.filter((m) => m.file === file);
    // A bare done() the tick reached is marked as a call done is; done(note) and done(WARNING) mark themselves.
    const reachedDone = (x: Span) =>
        tints.push({at: x.at, end: x.at + "done".length, cls: "met", hover: OUTCOME.met.hover});
    if (program) fadeNotRun(program, file, new Set(mine.filter((m) => m.k === "ran").map(key)), tints, reachedDone);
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
                note(m.at, "info", `×${m.n}`);
                break;
            case "case":
                note(m.at, "info", `→ ${m.value}`);
                break;
            case "said":
                note(m.end, "info", m.text);
                break;
            case "step": {
                const o = OUTCOME[m.state];
                // The name called, a member's whole: the function's, a command's (`bot.walk`), or done's for a done(note).
                const name =
                    /^[A-Za-z_$][\w$]*(?:\s*\.\s*[A-Za-z_$][\w$]*)*/.exec(src.slice(m.at, m.end))?.[0].length ??
                    m.end - m.at;
                tints.push({
                    at: m.at,
                    end: m.at + name,
                    cls: o.cls,
                    hover: m.why === "" ? o.hover : `${o.hover}: ${m.why}`,
                });
                if (m.state === "warn") note(m.end, "warn", m.why);
                else if (m.state === "met" && m.why !== "") note(m.end, "info", m.why);
                break;
            }
        }
    }
    // The calls the tick's first command came from, as far as they are in this file, noted with what it sends.
    const chain = run.chain.filter((c) => c.file === file);
    for (const c of chain) tints.push({at: c.at, end: c.end, cls: "acting"});
    const last = chain.at(-1);
    const sends = run.sent.filter((x) => x.packet.k !== "idle").map((x) => x.why || x.fn);
    if (last && sends.length > 0) note(last.end, "run", sends.join(" · "));
    if (run.error?.file === file) {
        tints.push({at: run.error.at, end: run.error.end, cls: "error"});
        note(run.error.at, "error", run.error.message);
    }
    return {notes, tints, costs: lineCosts(src, run, file)};
}

/**
 * Fades what did not run: statements, operands that may not be evaluated, and functions not called; and hands on each
 * bare done() that was evaluated.
 */
function fadeNotRun(
    p: Compiled,
    file: number,
    ran: Set<string>,
    tints: Tint[],
    /** A bare done() that was evaluated. */
    reachedDone: (x: Span) => void,
) {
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
            case "hole":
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
            case "obj":
                exprs(e.props.map((p) => ("key" in p || "at" in p ? p.v : p.spread)));
                exprs(e.props.flatMap((p) => ("at" in p ? [p.at] : [])));
                break;
            case "done":
                if (e.msg) expr(e.msg);
                else if (!e.warning) reachedDone(e);
                break;
            default:
                break;
        }
    }
    for (const f of p.fns) {
        if (f.file !== file) continue;
        if (f.body.some((s) => ran.has(key(s)))) stmts(f.body);
        else fade(f);
    }
}

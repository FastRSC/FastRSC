// A function of a script as the chart shows it: its statements as rows, each a condition and what it returns, in
// words. What has no row form shows as its code.

import type {Call, Expr, Fn, Span, Stmt} from "./ir.ts";

/** A condition: facts, joined by and or or. */
export type Cond = (Span & {k: "fact"; text: string}) | {k: "all" | "any"; parts: Cond[]};

/**
 * What a row does: a call, as a step; a returned `a ?? b` as its steps joined by "or else" (the first that acts), a
 * returned list as its steps joined by "and" (all sent).
 */
export type Item =
    | (Span & {k: "step"; call: Call; text: string})
    | (Span & {k: "set" | "code"; text: string})
    /** A `done`: its note or why after "Done" or "Warning". */
    | (Span & {k: "done"; warning: boolean; text: string})
    | (Span & {k: "join"; text: "or else" | "and"})
    | (Span & {k: "rows"; rows: Row[]});

export interface Row extends Span {
    /** The comment lines above it. */
    notes: string[];
    /** Its condition, with the span the trace marks it at; null when it always runs. */
    when: (Cond & {span: Span}) | null;
    /** For a row without a condition: "Always", or "Otherwise" when it is the last; for an `else`, "Else". */
    label: string;
    items: Item[];
}

export interface Flow {
    name: string;
    params: string[];
    doc: string;
    rows: Row[];
}

export function flowOf(fn: Fn, src: string): Flow {
    return {name: fn.name, params: fn.params, doc: docOf(src, fn.at), rows: rowsOf(fn.body, src, fn.at)};
}

/** The doc comment just above a function. */
function docOf(src: string, at: number): string {
    const before = src.slice(0, at);
    const open = before.lastIndexOf("/**");
    const m = /^\/\*\*\s*([\s\S]*?)\s*\*\/\s*(?:export\s+)?$/.exec(before.slice(open));
    return open >= 0 && m ? m[1].replace(/\s*\n\s*\*\s?/g, " ") : "";
}

/** The `//` lines between the end of the code before (or the block's `{`) and a statement. */
function notesBefore(src: string, from: number, at: number): string[] {
    let gap = src.slice(from, at);
    const brace = gap.lastIndexOf("{");
    if (brace >= 0) gap = gap.slice(brace + 1);
    return [...gap.matchAll(/\/\/ ?(.*)/g)].map((m) => m[1]);
}

function rowsOf(body: Stmt[], src: string, from: number): Row[] {
    const rows: Row[] = [];
    let prev = from;
    body.forEach((s, i) => {
        const notes = notesBefore(src, prev, s.at);
        prev = s.end;
        const last = i === body.length - 1;
        if (s.k === "if") {
            rows.push({
                at: s.at,
                end: s.end,
                notes,
                when: {...condOf(s.c, src), span: s.c},
                label: "",
                items: itemsOf(s.then, src, s.c.end),
            });
            // An else: its `if`s as rows of their own, the rest as one row.
            let e = s.else;
            while (e) {
                const only = e.length === 1 ? e[0] : null;
                if (only?.k === "if") {
                    rows.push({
                        at: only.at,
                        end: only.end,
                        notes: [],
                        when: {...condOf(only.c, src), span: only.c},
                        label: "",
                        items: itemsOf(only.then, src, only.c.end),
                    });
                    e = only.else;
                } else {
                    rows.push({
                        at: e[0]?.at ?? s.end,
                        end: s.end,
                        notes: [],
                        when: null,
                        label: "Else",
                        items: itemsOf(e, src, s.c.end),
                    });
                    e = null;
                }
            }
            return;
        }
        rows.push({
            at: s.at,
            end: s.end,
            notes,
            when: null,
            label: last ? "Otherwise" : "Always",
            items: itemsOf([s], src, s.at),
        });
    });
    return rows;
}

function itemsOf(body: Stmt[], src: string, from: number): Item[] {
    return body.flatMap((s): Item[] => {
        const code = (): Item[] => [{at: s.at, end: s.end, k: "code", text: src.slice(s.at, s.end)}];
        switch (s.k) {
            case "expr":
                return s.e.k === "call" ? [stepItem(s.e)] : code();
            case "set":
                if (s.target.k !== "local" && s.target.k !== "global") return code();
                return [{at: s.at, end: s.end, k: "set", text: setText(s.target.name, s.op, s.e)}];
            case "return":
                return s.e ? returnItems(s.e, src) : code();
            case "if":
                return [{at: s.at, end: s.end, k: "rows", rows: rowsOf([s], src, from)}];
            default:
                return code();
        }
    });
}

/** What a return returns, as steps: `a ?? b` and `[a, b]` taken apart; anything else as its code. */
function returnItems(e: Expr, src: string): Item[] {
    const join = (parts: Expr[], text: "or else" | "and"): Item[] =>
        parts.flatMap((p, i) => [
            ...(i > 0 ? [{at: p.at, end: p.at, k: "join" as const, text}] : []),
            ...returnItems(p, src),
        ]);
    switch (e.k) {
        case "bin":
            if (e.op === "??") return join(orElse(e), "or else");
            break;
        case "list":
            return join(e.items, "and");
        case "call":
        case "cmd":
            return [stepItem(e)];
        case "done": {
            const label = e.warning ? "Warning" : "Done";
            const text = e.msg ? `${label}: ${exprText(e.msg)}` : label;
            return [{at: e.at, end: e.end, k: "done", warning: e.warning, text}];
        }
    }
    return [{at: e.at, end: e.end, k: "code", text: src.slice(e.at, e.end)}];
}

/** `a ?? b ?? c` as [a, b, c]. */
function orElse(e: Expr): Expr[] {
    return e.k === "bin" && e.op === "??" ? [...orElse(e.l), ...orElse(e.r)] : [e];
}

function stepItem(call: Call): Item {
    return {at: call.at, end: call.end, k: "step", call, text: stepText(call)};
}

function stepText(c: Call): string {
    const name = words(c.fn);
    if (c.fn === "stop") return `Stop: ${c.args.map((a) => exprText(a)).join(", ")}`;
    const args = c.args
        .map((a, i) => {
            if (a.k === "lit" && typeof a.v === "boolean")
                return a.v ? (Object.hasOwn(PARAMS, c.fn) ? PARAMS[c.fn][i] : "") || "yes" : "";
            return exprText(a);
        })
        .filter((t) => t !== "");
    return cap(`${name} ${args.join(", ")}`.trim());
}

/** The parameter names a yes/no argument shows as, where they say more than "yes". */
const PARAMS: Record<string, string[]> = {have: ["", "", "equipped"]};

function setText(name: string, op: string, e: Expr): string {
    const v = exprText(e);
    const n = words(name).toLowerCase();
    switch (op) {
        case "=":
            return `Set ${n} to ${v}`;
        case "+=":
            return `Add ${v} to ${n}`;
        case "-=":
            return `Take ${v} from ${n}`;
        default:
            return `${cap(n)} ${op} ${v}`;
    }
}

function condOf(e: Expr, src: string): Cond {
    if (e.k === "bin" && (e.op === "&&" || e.op === "||")) {
        const k = e.op === "&&" ? "all" : "any";
        const parts = [e.l, e.r].flatMap((p) => {
            const c = condOf(p, src);
            return c.k === k ? c.parts : [c];
        });
        return {k, parts};
    }
    return {at: e.at, end: e.end, k: "fact", text: cap(exprText(e))};
}

/** A comparison negated: `!(a > b)` reads as `a ≤ b`. */
const NEGATED: Partial<Record<string, "<" | "<=" | ">" | ">=" | "==" | "!=">> = {
    "<": ">=",
    "<=": ">",
    ">": "<=",
    ">=": "<",
    "==": "!=",
    "!=": "==",
};

const OPS: Record<string, string> = {"<=": "≤", ">=": "≥", "==": "=", "!=": "≠", "*": "×", "/": "÷", "-": "−"};

/** What a variable reads as, where the words should show its value rather than its name. */
export type Values = (e: Expr) => string | null;

/** An expression in words, as far as it goes; a variable as its name, or as `values` gives it. */
export function exprText(e: Expr, values: Values = () => null): string {
    const t = (x: Expr) => exprText(x, values);
    switch (e.k) {
        case "lit":
            return typeof e.v === "boolean" ? (e.v ? "yes" : "no") : String(e.v);
        case "undef":
            return "undefined";
        case "list":
            return e.items.map(t).join(", ");
        case "spread":
        case "hole":
            return t(e.e);
        case "local":
        case "global":
            return values(e) ?? words(e.name).toLowerCase();
        case "un":
            if (e.op === "!" && e.e.k === "bot") return botText(e.e.name, e.e.args, t, true);
            // A variable of nothing found, or not there yet: `!tree` is "no tree".
            if (e.op === "!" && (e.e.k === "local" || e.e.k === "global") && values(e.e) === null)
                return `no ${t(e.e)}`;
            if (e.op === "!" && e.e.k === "bin") {
                const op = NEGATED[e.e.op];
                if (op) return exprText({...e.e, op}, values);
            }
            if (e.op === "typeof") return `typeof ${t(e.e)}`;
            return e.op === "!" ? `not ${t(e.e)}` : `${e.op === "-" ? "−" : ""}${t(e.e)}`;
        case "bin": {
            const none = noneText(e, t) ?? undefText(e, values);
            return none ?? `${t(e.l)} ${OPS[e.op] ?? e.op} ${t(e.r)}`;
        }
        case "bot":
            return botText(e.name, e.args, t, false);
        case "member": {
            // A thing's def reads as the thing: `tree.def.level` is "tree's level".
            if (e.name === "def" && e.args === null) return t(e.e);
            const v = values(e);
            if (v != null) return v;
            if (e.name === "distance") return `distance to ${t(e.e)}`;
            return `${t(e.e)}'s ${words(e.name).toLowerCase()}`;
        }
        case "call":
            return spaced(words(e.fn).toLowerCase(), e.args.map(t).join(", "));
        case "math":
            return `${e.name}(${e.args.map(t).join(", ")})`;
        case "cmd":
            return stepText(e);
        case "done":
            return e.warning ? "warning" : "done";
        case "tmpl":
            return [e.head, ...e.parts.map((p) => `${t(p.e)}${p.text}`)].join("");
        case "cond":
            return `${t(e.t)} if ${t(e.c)}, else ${t(e.f)}`;
        case "index":
            return `${t(e.e)}[${t(e.i)}]`;
        case "chain":
            return t(e.e);
        case "def":
            return e.text;
        case "defOf":
            return t(e.e);
        case "obj":
            return "an object";
    }
}

/** The bot's yes/no facts that read better in words of their own, and negated; `$` is the first argument. */
const SAYS: Record<string, [string, string]> = {
    wearing: ["wearing $", "not wearing $"],
};

/** The bot's counts, compared with none, in words: some, and none. */
const SOME: Record<string, [string, string]> = {
    banked: ["$ in the bank", "no $ in the bank"],
    count: ["carrying $", "no $ carried"],
    shopStock: ["the shop has $", "the shop has no $"],
};

/** `count == 0` as "no $ carried", `count > 0` and `count != 0` as "carrying $"; null for any other comparison. */
function noneText(e: Expr & {k: "bin"}, t: (e: Expr) => string): string | null {
    const l = e.l;
    if (l.k !== "bot" || !Object.hasOwn(SOME, l.name) || e.r.k !== "lit" || e.r.v !== 0) return null;
    const words = SOME[l.name];
    const a = t(l.args?.[0] ?? e.r);
    if (e.op === "==") return words[1].replace("$", a);
    if (e.op === "!=" || e.op === ">") return words[0].replace("$", a);
    return null;
}

/** `x == undefined` as "no x", by its name; `x != undefined` as "x there"; null for any other comparison. */
function undefText(e: Expr & {k: "bin"}, values: Values): string | null {
    if (e.op !== "==" && e.op !== "!=") return null;
    const other = e.r.k === "undef" ? e.l : e.l.k === "undef" ? e.r : null;
    if (other == null) return null;
    return e.op === "==" ? `no ${exprText(other)}` : `${exprText(other, values)} there`;
}

function botText(name: string, args: Expr[] | null, t: (e: Expr) => string, not: boolean): string {
    const a = (args ?? []).map(t);
    if (Object.hasOwn(SAYS, name)) return SAYS[name][not ? 1 : 0].replace("$", a[0] ?? "");
    const no = not ? "not " : "";
    if (name.startsWith("nearest"))
        return spaced(`${no}nearest`, a.length > 0 ? a.join(", ") : words(name.slice(7)).toLowerCase());
    if (name === "count") return spaced(spaced(`${no}how many`, a[0] ?? "undefined"), a[1] ?? "");
    if (name === "spot") return `${no}${a[0]} spot`;
    return spaced(`${no}${words(name).toLowerCase()}`, a.join(", "))
        .replace(/\bhp\b/, "HP")
        .replace(/\bin wilderness\b/, "in the wilderness");
}

/** A camelCase name in words: `bankDeposit` is "Bank deposit", `lowHP` "Low HP". */
export function words(name: string): string {
    const ws = name
        .replace(/([a-z\d])([A-Z])/g, "$1 $2")
        .replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2")
        .split(" ");
    return cap(ws.map((w, i) => (i > 0 && !/^[A-Z]{2,}$/.test(w) ? w.toLowerCase() : w)).join(" "));
}

/** Words, then more words when there are any. */
function spaced(a: string, b: string): string {
    return b === "" ? a : `${a} ${b}`;
}

function cap(s: string): string {
    return s.charAt(0).toUpperCase() + s.slice(1);
}

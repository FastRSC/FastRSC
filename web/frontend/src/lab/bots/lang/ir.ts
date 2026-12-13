// A bot script, compiled: plain data the interpreter runs. Every node keeps its span in the source, so the trace and the
// editor point at the code.

import type {DefKind} from "./api.ts";

export interface Span {
    at: number;
    end: number;
}

export type BinOp = "+" | "-" | "*" | "/" | "%" | "<" | "<=" | ">" | ">=" | "==" | "!=" | "&&" | "||" | "??";
export type AssignOp = "=" | "+=" | "-=" | "*=" | "/=" | "%=";

export type Expr = Span &
    (
        | {k: "lit"; v: number | string | boolean}
        | {k: "undef"}
        /** A list; a `spread` item's list is spread into it. */
        | {k: "list"; items: Expr[]}
        | {k: "spread"; e: Expr}
        | {k: "tmpl"; head: string; parts: {e: Expr; text: string}[]}
        | {k: "local"; slot: number; name: string}
        | {k: "global"; name: string}
        | {k: "un"; op: "!" | "-" | "+"; e: Expr}
        | {k: "bin"; op: BinOp; l: Expr; r: Expr}
        | {k: "cond"; c: Expr; t: Expr; f: Expr}
        /** A call of a function of the script or the library; `imported` when from the library, in a script. */
        | {k: "call"; fn: string; args: Expr[]; imported: boolean}
        /** A command of bot's: a packet, sent when the tick returns it. */
        | {k: "cmd"; fn: string; args: Expr[]}
        /**
         * `done()` or `done(note)`: nothing to do; `done(WARNING)` or `done(WARNING, why)`: nothing can be done, a
         * warning. `msg` is the note or the why.
         */
        | {k: "done"; warning: boolean; msg: Expr | null}
        /** `bot.name`, or `bot.name(args)`. */
        | {k: "bot"; name: string; args: Expr[] | null}
        /**
         * `e.name`, or `e.name(args)`: of a character, a thing, a def or a list. `opt` for `e?.name`: undefined when `e`
         * is, and so is the rest of its chain.
         */
        | {k: "member"; e: Expr; name: string; args: Expr[] | null; opt?: true}
        /** A chain with a `?.` in it: where a `?.` on undefined ends it, undefined. */
        | {k: "chain"; e: Expr}
        /** A def the script names, `ItemId.COINS` or `ItemDef.byName("Coins")`, settled as it compiled; `text` its name. */
        | {k: "def"; kind: DefKind; id: number; text: string}
        /** A def looked up by a value: `ItemDef.byId(n)`, by "id", or `ItemDef.byName(name)`, by "name". */
        | {k: "defOf"; kind: DefKind; by: "id" | "name"; e: Expr}
        /** A function of the language's own: one of Math's, or `list`. */
        | {k: "math"; name: string; args: Expr[]}
        | {k: "index"; e: Expr; i: Expr}
    );

/** A call the chart shows as a step: a command, or a function of the script's or the library's. */
export type Call = Expr & {k: "call" | "cmd"};

export type Target = {k: "local"; slot: number; name: string} | {k: "global"; name: string};

export type Stmt = Span &
    (
        | {k: "let"; slot: number; init: Expr}
        | {k: "set"; target: Target; op: AssignOp; e: Expr}
        | {k: "expr"; e: Expr}
        | {k: "if"; c: Expr; then: Stmt[]; else: Stmt[] | null}
        | {k: "while"; c: Expr; body: Stmt[]}
        | {k: "for"; slot: number; of: Expr; body: Stmt[]}
        | {k: "switch"; e: Expr; cases: {test: Expr | null; body: Stmt[]}[]}
        | {k: "break"}
        | {k: "continue"}
        | {k: "return"; e: Expr | null}
    );

export interface Fn extends Span {
    name: string;
    /** It returns an action: a command or done(), or what a function that does returns. */
    acts: boolean;
    params: string[];
    /** Its locals, parameters first. */
    slots: number;
    body: Stmt[];
    /** The library's: its spans are in the library's source. */
    library: boolean;
    /** The library's, exported: a script may import it. */
    exported: boolean;
}

export interface Global extends Span {
    name: string;
    mutable: boolean;
    init: Expr;
}

export interface Compiled {
    source: string;
    /** Top-level `let`s and `const`s, in order: the `let`s are the bot's state. */
    globals: Global[];
    fns: Record<string, Fn>;
    /** scriptConfig's value, where the script exports one: its ticks never read it. */
    config?: ConfigValue;
}

/** A value of scriptConfig, a def as its kind and id. */
export type ConfigValue = number | string | boolean | DefRef | ConfigValue[] | {[field: string]: ConfigValue};

export interface DefRef {
    def: DefKind;
    id: number;
}

export interface CompileError extends Span {
    message: string;
}

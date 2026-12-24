// A bot script and the files it imports, compiled and linked: plain data the interpreter runs. Every node keeps its span
// in its file's source, so the trace and the editor point at the code.

import type {DefKind} from "./api.ts";

export interface Span {
    at: number;
    end: number;
}

export type BinOp = "+" | "-" | "*" | "/" | "%" | "<" | "<=" | ">" | ">=" | "==" | "!=" | "&&" | "||" | "??" | "in";
export type AssignOp = "=" | "+=" | "-=" | "*=" | "/=" | "%=";

export type Expr = Span &
    (
        | {
              k: "lit";
              v: number | string | boolean;
              /** The fixed set of names a string is one of, where its place declares one (bot-lang-rs's sets.rs). */
              set?: string;
          }
        | {k: "undef"}
        /** A list; a `spread` item's list is spread into it. */
        | {k: "list"; items: Expr[]}
        | {k: "spread"; e: Expr}
        /** A template; `t` its index in `templates`, where a note keeps it. */
        | {k: "tmpl"; head: string; parts: {e: Expr; text: string}[]; t?: number}
        /** A template's value a note keeps (bot-lang-rs's compile/src/notes.rs): a list or an object made text. */
        | {k: "hole"; e: Expr}
        | {k: "local"; slot: number; name: string}
        /** A top-level variable or constant of any file of the program: its index in `globals`, and its name. */
        | {k: "global"; g: number; name: string}
        /** `delete e`, of an object's field: `e` a `member` or an `index`. */
        | {k: "un"; op: "!" | "-" | "+" | "typeof" | "delete"; e: Expr}
        | {k: "bin"; op: BinOp; l: Expr; r: Expr}
        | {k: "cond"; c: Expr; t: Expr; f: Expr}
        /** A call of a function of the program: its index in `fns`, and its name. */
        | {k: "call"; f: number; fn: string; args: Expr[]}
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
         * is, and so is the rest of its chain. `known`, a literal, for a fact of a def the script names that the
         * compiler knows (`ItemId.SHARK.heals`), the same on every realm: what it is, without asking the host.
         */
        | {k: "member"; e: Expr; name: string; args: Expr[] | null; opt?: true; known?: Expr}
        /** A chain with a `?.` in it: where a `?.` on undefined ends it, undefined. */
        | {k: "chain"; e: Expr}
        /** A def the script names, `ItemId.COINS` or `ItemDef.byName("Coins")`, settled as it compiled; `text` its name. */
        | {k: "def"; kind: DefKind; id: number; text: string}
        /** A def looked up by a value: `ItemDef.byId(n)`, by "id", or `ItemDef.byName(name)`, by "name". */
        | {k: "defOf"; kind: DefKind; by: "id" | "name"; e: Expr}
        /** A function of the language's own: one of Math's or Object's (`Object.keys`), `Array.isArray`, or `list`. */
        | {k: "math"; name: string; args: Expr[]}
        | {k: "index"; e: Expr; i: Expr; opt?: true}
        /** An object literal: its properties in order, each a field by its name, a field by a computed key, or a spread. */
        | {k: "obj"; props: Prop[]}
    );

export type Prop = {key: string; v: Expr} | {at: Expr; v: Expr} | {spread: Expr};

/** A call the chart shows as a step: a command, or a function of the script's or the library's. */
export type Call = Expr & {k: "call" | "cmd"};

export type Target =
    | {k: "local"; slot: number; name: string}
    | {k: "global"; g: number; name: string}
    | {k: "index"; e: Expr; i: Expr}
    | {k: "field"; e: Expr; name: string};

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
    /** Its file, by its index in `files`: whose source its spans are in. */
    file: number;
    name: string;
    /** It returns an action: a command or done(), or what a function that does returns. */
    acts: boolean;
    params: string[];
    /** Its locals, parameters first. */
    slots: number;
    body: Stmt[];
}

export interface Global extends Span {
    file: number;
    name: string;
    mutable: boolean;
    init: Expr;
}

export interface Compiled {
    /** Its files' paths, the entry's first; `@fastrsc/library` for the built-in library. */
    files: string[];
    /** Each file's source, by its index in `files`. */
    sources: string[];
    /** Every file's top-level `let`s and `const`s, in the order they start: the `let`s are the bot's state. */
    globals: Global[];
    fns: Fn[];
    /** The entry's onTick, by its index in `fns`; -1 for a file compiled not to be run. */
    main: number;
    /** The entry's scriptConfig's value, where it exports one: its ticks never read it. */
    config?: ConfigValue;
    /** The templates its notes keep (`bot.setStatus`, `bot.log`), by index: each one's fixed parts, around its values. */
    templates?: string[][];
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

/** An error in a file of a program: its path. */
export interface FileError extends CompileError {
    file: string;
}

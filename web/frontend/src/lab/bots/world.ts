// The game as a bot's client sees it (`ClientView`) and the packets it sends (`Packet`). A tick reads the view and
// nothing else, so it need only run again when something it read reads differently (`watch`, `changedFact`).

import type {DefKind} from "./lang/api.ts";

/** Something the client sees, by the client's own handle on it: a scenery, wall, NPC, player or ground item, or a slot. */
export interface Ref {
    /** `slot` an inventory slot's, `worn` an equipment tab slot's. */
    kind: "scenery" | "wall" | "npc" | "player" | "ground" | "slot" | "worn";
    /** The client's own handle on it (game/facts.ts's `Refs`); -1 for one not found. */
    id: number;
}

/** A def, by its kind and id; -1 the def of what is not there. */
export interface DefRef {
    def: DefKind;
    id: number;
}

export type Fact = number | boolean | string | string[] | Ref | Ref[] | DefRef;

export type NumOp = "<" | "≤" | "=" | "≠" | "≥" | ">";

/** What a script reads of the game. Every read goes through these three, so a tick's reads can be watched. */
export interface ClientView {
    /** A fact of the bot's own (`bot.name`), or of its client: a property when `args` is null. */
    me: (name: string, args: unknown[] | null) => Fact;
    /** A fact of something seen or of an inventory slot: a property when `args` is null. */
    of: (ref: Ref, name: string, args: unknown[] | null) => Fact;
    /** A number fact compared with a number: a change that leaves the answer alone is no change. */
    test: (ref: Ref | null, name: string, args: unknown[] | null, op: NumOp, rhs: number) => boolean;
}

/** A packet the client sends, its targets resolved; `idle` and `stop` send nothing. */
export type Packet =
    | {k: "walk"; x: number; y: number}
    /** The target's first or second command. */
    | {k: "interact"; ref: Ref; op: 1 | 2}
    | {k: "use"; slot: number; on: Ref}
    /** Spells, prayers and items by id. */
    | {k: "cast"; spell: number; on: Ref | null}
    | {k: "prayer"; prayer: number; on: boolean}
    | {k: "combatStyle"; style: number}
    | {k: "talkTo"; ref: Ref}
    | {k: "attack"; ref: Ref}
    | {k: "take"; ref: Ref}
    /** The item's command, by its place among them. */
    | {k: "itemCommand"; slot: number; command: number}
    | {k: "equip"; slot: number}
    | {k: "unequip"; slot: number}
    /** An item off the equipment tab, by its slot there; so the worn ones below. */
    | {k: "remove"; slot: number}
    | {k: "drop"; slot: number}
    | {k: "dropWorn"; slot: number}
    | {k: "wornCommand"; slot: number; command: number}
    /** A worn item used on a wall, the one target the game takes one on. */
    | {k: "useWorn"; slot: number; on: Ref}
    /** A worn item straight into the open bank; everything worn when `slot` is null. */
    | {k: "depositWorn"; slot: number | null}
    /** Wears the item from the open bank. */
    | {k: "equipFromBank"; item: number}
    | {k: "answer"; option: number}
    /** The sleep screen's word. */
    | {k: "sleepWord"; word: string}
    | {k: "withdraw"; item: number; amount: number}
    | {k: "deposit"; item: number; amount: number}
    | {k: "closeBank"}
    | {k: "buy"; item: number}
    | {k: "sell"; item: number}
    | {k: "closeShop"}
    | {k: "logout"}
    | {k: "idle"}
    | {k: "stop"; why: string};

/** What a call came to this tick: met (done), run (commands sent), wait (idle), warn (nothing could be done). */
export type GoalState = "met" | "run" | "wait" | "warn";

/** How far the client sees, in tiles. */
export const VIEW = 16;

export function clock(ticks: number, tickMs: number): string {
    const s = Math.floor((ticks * tickMs) / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** A record's entry, or undefined when it has none. */
export function get<T>(r: Record<string, T>, k: string): T | undefined {
    return Object.hasOwn(r, k) ? r[k] : undefined;
}

export function compare(a: number, op: NumOp, b: number): boolean {
    switch (op) {
        case "<":
            return a < b;
        case "≤":
            return a <= b;
        case "=":
            return a === b;
        case "≠":
            return a !== b;
        case "≥":
            return a >= b;
        default:
            return a > b;
    }
}

/** The reads of an evaluation, each with the answer it got, keyed by what was read. */
export type Reads = Map<string, {fn: keyof ClientView; args: unknown[]; val: string}>;

/** The view, and what an evaluation over it reads of it. */
export function watch(v: ClientView): {view: ClientView; reads: Reads} {
    const reads: Reads = new Map();
    const note = <A extends unknown[], R>(fn: keyof ClientView, f: (...a: A) => R) => {
        return (...args: A): R => {
            const r = f(...args);
            const key = `${fn}${JSON.stringify(args)}`;
            if (!reads.has(key)) reads.set(key, {fn, args, val: JSON.stringify(r)});
            return r;
        };
    };
    return {
        view: {me: note("me", v.me), of: note("of", v.of), test: note("test", v.test)},
        reads,
    };
}

/** The first read of an evaluation that now reads differently, in words; null when none does. */
export function changedFact(reads: Reads, v: ClientView): string | null {
    for (const {fn, args, val} of reads.values()) {
        const now: unknown = Reflect.apply(v[fn], v, args);
        if (JSON.stringify(now) !== val) return readLabel(fn, args);
    }
    return null;
}

function readLabel(fn: keyof ClientView, args: unknown[]): string {
    const name = String(fn === "me" ? args[0] : args[1]);
    const words = name.replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase();
    if (fn === "me") return words;
    const ref = (fn === "test" ? args[0] : args[0]) as Ref | null;
    return ref ? `${words} of a ${ref.kind === "ground" ? "ground item" : ref.kind}` : words;
}

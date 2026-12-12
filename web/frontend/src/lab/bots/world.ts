// The game as a bot's client sees it (`ClientView`) and the packets it sends (`Packet`). A tick reads the view and
// nothing else, so it need only run again when something it read reads differently (`watch`, `changedFact`).

/**
 * Something the client sees, by the client's own handle on it: a scenery, wall, NPC, player or ground item, or a slot;
 * or an item's data, by its id.
 */
export interface Ref {
    kind: "scenery" | "wall" | "npc" | "player" | "ground" | "slot" | "item";
    /** The client's own handle on it (game/facts.ts's `Refs`); -1 for one not found. */
    id: number;
}

export type Fact = number | boolean | string | string[] | Ref | Ref[];

export type NumOp = "<" | "≤" | "=" | "≠" | "≥" | ">";

/** What a script reads of the game. Every read goes through these three, so a tick's reads can be watched. */
export interface ClientView {
    /** A fact of the bot's own (`bot.name`), or of its client: a property when `args` is null. */
    me: (name: string, args: unknown[] | null) => Fact;
    /** A fact of something seen, of an inventory slot or of an item: a property when `args` is null. */
    of: (ref: Ref, name: string, args: unknown[] | null) => Fact;
    /** A number fact compared with a number: a change that leaves the answer alone is no change. */
    test: (ref: Ref | null, name: string, args: unknown[] | null, op: NumOp, rhs: number) => boolean;
}

/** A packet the client sends, its targets resolved; `idle` and `stop` send nothing. */
export type Packet =
    | {k: "walk"; x: number; y: number}
    | {k: "interact"; ref: Ref; op: 1 | 2}
    | {k: "use"; slot: number; on: Ref}
    | {k: "cast"; spell: string; on: Ref | null}
    | {k: "prayer"; prayer: string; on: boolean}
    | {k: "combatStyle"; style: number}
    | {k: "talkTo"; ref: Ref}
    | {k: "attack"; ref: Ref}
    | {k: "take"; ref: Ref}
    | {k: "itemCommand"; slot: number}
    | {k: "equip"; slot: number}
    | {k: "unequip"; slot: number}
    | {k: "drop"; slot: number}
    | {k: "answer"; option: number}
    | {k: "withdraw"; item: string; amount: number}
    | {k: "deposit"; item: string; amount: number}
    | {k: "closeBank"}
    | {k: "buy"; item: string}
    | {k: "sell"; item: string}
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

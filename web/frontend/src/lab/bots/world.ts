// The game as a bot's client sees it (`ClientView`) and the packets it sends (`Packet`). A tick reads the view and
// nothing else, so it need only run again when something it read from has changed: the view says what each answer was
// read from (`ClientView.watched`), and each such input's version (`ClientView.version`), to the runtime's watch.

import type {DefKind} from "./lang/api.ts";
import type {Meter} from "./lang/value.ts";

/** Something the client sees, by the client's own handle on it: a scenery, wall, NPC, player or ground item, or a slot. */
export interface Ref {
    /**
     * `slot` an inventory slot's, `worn` an equipment tab slot's, `route` a step of a route's (bot.route), `tile` a tile
     * of one.
     */
    kind: "scenery" | "wall" | "npc" | "player" | "ground" | "slot" | "worn" | "route" | "tile";
    /** The client's own handle on it (game/facts.ts's `Refs`); -1 for one not found. */
    id: number;
}

/** A def, by its kind and id; -1 the def of what is not there. */
export interface DefRef {
    def: DefKind;
    id: number;
}

/** A moment, as the game's tick it is (lang/value.ts `Tick`); NaN for none: undefined to the script. */
export interface TickFact {
    readonly tick: number;
}

export type Fact = number | boolean | string | string[] | boolean[] | Ref | Ref[] | DefRef | TickFact;

export type NumOp = "<" | "≤" | "=" | "≠" | "≥" | ">";

/**
 * What an answer was read from: a part of what the client holds (`raw`), or a fact told from it in bounded steps, the
 * answer itself its version, a comparison's whether it holds.
 */
export type Input =
    | {raw: string}
    | {fn: "me"; ref: null; name: string; args: unknown[] | null}
    | {fn: "test"; ref: null; name: string; args: unknown[] | null; op: NumOp; rhs: number}
    | {fn: "cond"; test: ViewTest};

/** A fact a test read (lang/value.ts `Operand`), of the bot's own (`ref` null) or of a thing. */
export interface ViewOperand {
    ref: Ref | null;
    name: string;
    args: unknown[] | null;
    lin: {op: "+" | "-" | "*" | "/" | "%"; k: number; factFirst: boolean} | null;
}

/** A test of facts (lang/value.ts `Test`), its facts' handles as refs. */
export type ViewTest =
    {k: "truthy"; a: ViewOperand} | {k: "compare"; a: ViewOperand; op: NumOp; b: ViewOperand | number};

/** An input's version: two 32-bit halves (game/inputs.ts). */
export type InputVersion = readonly [number, number];

/** What a script reads of the game. Every read goes through these three, so a tick's reads can be watched. */
export interface ClientView {
    /** A fact of the bot's own (`bot.name`), or of its client: a property when `args` is null. */
    me: (name: string, args: unknown[] | null) => Fact;
    /** A fact of something seen or of an inventory slot: a property when `args` is null. */
    of: (ref: Ref, name: string, args: unknown[] | null) => Fact;
    /** A number fact compared with a number: a change that leaves the answer alone is no change. */
    test: (ref: Ref | null, name: string, args: unknown[] | null, op: NumOp, rhs: number) => boolean;
    /** Handed the run's meter, for the reads that charge their own work (`bot.seenBy`); none charge without one. */
    meter?: (m: Meter) => void;
    /**
     * Handed where to say what each answer from here on is read from, by a name the same for the same input, with its
     * version as read; null for nowhere.
     */
    watched?: (note: ((name: string, input: Input, version: InputVersion) => void) | null) => void;
    /** An input's version now: in bounded steps, no search, and nothing that changes what the client holds. */
    version?: (input: Input) => InputVersion;
    /**
     * A test of facts came to `holds`: true when it is said as one input, what it came to its version, in place of
     * the inputs its facts' answers were read from.
     */
    tested?: (test: ViewTest, holds: boolean) => boolean;
    /** `f`'s answer, what it reads no input of the answer under way: a command's trace text. */
    quiet?: <T>(f: () => T) => T;
}

/** A packet the client sends, its targets resolved; `idle` and `stop` send nothing. */
export type Packet =
    /** The waypoints, the first a tile, each later one within a byte of it an axis (host.ts `waypoints`). */
    | {k: "walk"; tiles: {x: number; y: number}[]}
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

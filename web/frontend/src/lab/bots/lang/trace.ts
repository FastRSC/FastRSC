// A bot's run as the hosted engine writes it for the lab's pages (bot-lang-rs/src/trace.rs `put_outcome`): what it
// sent, what it decided, where it was, what it took. Numbers are little-endian; a text is its length and its UTF-8. A
// packet is its kind's name alone: the engine keeps the packet itself.

import type {GoalState, Packet} from "../world.ts";
import type {Cost, Mark, Running, Sent, Site, TickResult} from "./value.ts";

/** A mark's kinds, and a step's states, as trace.rs numbers them. */
const MARK_IF = 0;
const MARK_TEST = 1;
const MARK_LOOP = 2;
const MARK_CASE = 3;
const MARK_RAN = 4;
const MARK_SAID = 6;
const STATES: GoalState[] = ["met", "run", "wait", "warn"];

const decoder = new TextDecoder();

class Reader {
    private at = 0;
    private readonly view: DataView;
    private readonly b: Uint8Array;

    constructor(b: Uint8Array) {
        this.b = b;
        this.view = new DataView(b.buffer, b.byteOffset, b.byteLength);
    }

    u8(): number {
        return this.b[this.at++];
    }

    u32(): number {
        this.at += 4;
        return this.view.getUint32(this.at - 4, true);
    }

    i32(): number {
        this.at += 4;
        return this.view.getInt32(this.at - 4, true);
    }

    text(): string {
        const n = this.u32();
        this.at += n;
        return decoder.decode(this.b.subarray(this.at - n, this.at));
    }

    site(): Site {
        return {at: this.u32(), end: this.u32(), file: this.u32()};
    }

    costs(): Cost[] {
        const costs = new Array<Cost>(this.u32());
        for (let i = 0; i < costs.length; i++) costs[i] = {...this.site(), units: this.u32()};
        return costs;
    }
}

/** A run's result as `put_outcome` wrote it, `commands` the commands' names by their number (api.rs `Command::ALL`). */
export function readRun(bytes: Uint8Array, commands: readonly string[]): TickResult {
    const r = new Reader(bytes);
    const sent = new Array<Sent>(r.u32());
    for (let i = 0; i < sent.length; i++) {
        const packet = {k: r.text()} as Packet;
        const fn = commands[r.u8()];
        const why = r.text();
        sent[i] = {packet, fn, why, site: r.site()};
    }
    const marks = new Array<Mark>(r.u32());
    for (let i = 0; i < marks.length; i++) {
        const {at, end, file} = r.site();
        const k = r.u8();
        if (k === MARK_RAN) marks[i] = {at, end, file, k: "ran"};
        else if (k === MARK_TEST) marks[i] = {at, end, file, k: "test", holds: r.u8() !== 0};
        else if (k === MARK_IF) {
            const holds = r.u8() !== 0;
            marks[i] = {at, end, file, k: "if", holds, parts: r.u8() !== 0};
        } else if (k === MARK_LOOP) marks[i] = {at, end, file, k: "loop", n: r.u32()};
        else if (k === MARK_CASE) marks[i] = {at, end, file, k: "case", value: r.text()};
        else if (k === MARK_SAID) marks[i] = {at, end, file, k: "said", text: r.text()};
        else {
            const state = STATES[r.u8()];
            const source = r.u8() !== 0;
            const fn = r.text();
            marks[i] = {at, end, file, k: "step", fn, state, why: r.text(), source};
        }
    }
    const chain = new Array<Running>(r.u32());
    for (let i = 0; i < chain.length; i++) {
        const site = r.site();
        const fn = r.text();
        chain[i] = {...site, fn, f: r.i32()};
    }
    const written = r.u8();
    let error: TickResult["error"] = null;
    if (r.u8() !== 0) error = {...r.site(), message: r.text()};
    const work = r.u32();
    const host = r.u32();
    // Without a prototype: a function may have any name, `__proto__` too.
    const by = Object.create(null) as Record<string, number>;
    for (let n = r.u32(); n > 0; n--) {
        const name = r.text();
        by[name] = r.u32();
    }
    const doing = r.text();
    const costs = r.costs();
    const totals = r.costs();
    const aside = r.u32();
    const over = r.u8() !== 0;
    return {
        sent,
        marks,
        chain,
        wrote: (written & 1) !== 0,
        changed: (written & 2) !== 0,
        error,
        work,
        host,
        by,
        doing,
        costs,
        totals,
        aside,
        over,
    };
}

/** A handle a read was of, or answered: its kind's name (engine host.rs `KINDS`) and its id. */
export interface ReadHandle {
    kind: string;
    id: number;
    /** What the lab names it by, where the bot saw it: the def it is of, or a player's name (game/wake.ts). */
    def?: number;
    name?: string;
}

/**
 * A part of an answer or an input (watch.rs `Elem`): what it is, empty for a part named by its value alone (a Set's
 * item, a list's of no argument's), and its value, the handle it is where it is one.
 */
export interface Elem {
    name: string;
    value: string;
    got: ReadHandle | null;
}

/** A read of a run the skip gate watches (trace.rs `put_reads`). */
export interface GateRead {
    k: "fact" | "command" | "cpu";
    /** The input's key, the same for the same input in another run. */
    key: string;
    /** The fact's or command's name. */
    name: string;
    of: ReadHandle | null;
    got: ReadHandle | null;
    site: Site;
    /** The answer as the trace writes it. */
    value: string;
    /** A list's, an object's, a Set's or a Map's parts; null for an answer of none. */
    parts: Elem[] | null;
    /** The input as it was read (`Inputs::described`). */
    input: Elem[];
}

/** A run's reads as the gate watches them: `count` of them, more than `most` (`blind`) and the script runs every tick. */
export interface GateReads {
    count: number;
    most: number;
    blind: boolean;
    reads: GateRead[];
}

/**
 * What a tick's gate read (runner.rs `Ran::wake`): whether each read of the last run changed, and how the gate found it
 * (`gate`, runner.rs `WAKE_SAME` and the rest), the input of each one that did now (`moved`, by its place in
 * `changed`); the run's own reads.
 */
/**
 * How the gate found a read of the last run (runner.rs `WAKE_SAME` and the rest): the same; changed, and what woke the
 * script; changed, its call asked again and answered the same; changed, its call not asked again once the script woke.
 */
export const WAKE_SAME = 0;
export const WAKE_CHANGED = 1;
export const WAKE_ASKED_SAME = 2;
export const WAKE_UNASKED = 3;

export interface Wake {
    changed: boolean[];
    gate: number[];
    moved: Map<number, Elem[]>;
    reads: GateReads | null;
}

const READ_KINDS: GateRead["k"][] = ["fact", "command", "cpu"];

function handle(r: Reader): ReadHandle | null {
    const kind = r.text();
    const id = r.u32() + r.u32() * 2 ** 32;
    return kind === "" ? null : {kind, id};
}

function elems(r: Reader): Elem[] {
    const out = new Array<Elem>(r.u32());
    for (let i = 0; i < out.length; i++) out[i] = {name: r.text(), value: r.text(), got: handle(r)};
    return out;
}

/** A tick's wake as runner.rs wrote it (trace.rs `put_changes`, `put_reads`); null for none (empty). */
export function readWake(bytes: Uint8Array): Wake | null {
    if (bytes.length === 0) return null;
    const r = new Reader(bytes);
    const gate = new Array<number>(r.u32());
    for (let i = 0; i < gate.length; i++) gate[i] = r.u8();
    const changed = gate.map((g) => g !== WAKE_SAME);
    const moved = new Map<number, Elem[]>();
    changed.forEach((c, i) => {
        if (c) moved.set(i, elems(r));
    });
    if (r.u8() === 0) return {changed, gate, moved, reads: null};
    const count = r.u32();
    const most = r.u32();
    const blind = r.u8() !== 0;
    const reads = new Array<GateRead>(count);
    for (let i = 0; i < count; i++) {
        const k = READ_KINDS[r.u8()];
        const key = `${String(r.u32())}:${String(r.u32())}`;
        const name = r.text();
        const of = handle(r);
        const got = handle(r);
        const site = r.site();
        const value = r.text();
        const hasParts = r.u8() !== 0;
        const parts = elems(r);
        reads[i] = {k, key, name, of, got, site, value, parts: hasParts ? parts : null, input: elems(r)};
    }
    return {changed, gate, moved, reads: {count, most, blind, reads}};
}

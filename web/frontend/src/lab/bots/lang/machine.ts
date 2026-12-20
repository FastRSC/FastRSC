// Runs a compiled bot script, one tick at a time, on the bot language's runtime (bot-lang-rs, in the module wasm.ts
// loads): `onTick` runs from the top and returns the tick's action. Nothing is suspended between ticks, so a bot's
// state is its top-level variables alone. The runtime holds each program and each bot's state; what a script asks of
// the game it asks the `Host` given here, call by call (bot-lang-rs/src/page.rs says how each crosses).

import type {GoalState, Packet} from "../world.ts";
import type {DefKind} from "./api.ts";
import {BUDGET} from "./costs.ts";
import {irJson} from "./export.ts";
import type {Compiled} from "./ir.ts";
import {
    defValue,
    isDef,
    isHandle,
    isTick,
    type ArithOp,
    type CompareOp,
    type Cost,
    type Def,
    type Handle,
    type Host,
    type Mark,
    type Operand,
    type Running,
    type Sent,
    type Site,
    type State,
    type Test,
    type TickResult,
    type Value,
    type Version,
} from "./value.ts";
import {instantiate, type Exports} from "./wasm.ts";

/** The runtime failed, a bug of its own and no script's: its instance is replaced, and every bot starts afresh. */
export class Trapped extends Error {
    constructor(cause: unknown) {
        super(`the runtime failed: ${cause instanceof Error ? cause.message : String(cause)}`, {cause});
    }
}

/** A value's tags, as page.rs writes and reads them. */
const UNDEF = 0;
const NULL = 1;
const FALSE = 2;
const TRUE = 3;
const NUM = 4;
const TEXT = 5;
const LIST = 6;
const HANDLE = 7;
const DEF = 8;
const CMD = 9;
const TICK = 10;

/** The host's calls. */
const BOT = 1;
const MEMBER = 2;
const COMMAND = 3;
const COMPARE = 4;
const DEF_FACT = 5;
const LOOKUP = 6;
const LACKS = 7;
const TESTING = 8;
const TESTED = 9;
const SHOWN = 10;
const ARITH: ArithOp[] = ["+", "-", "*", "/", "%"];

/** A mark's kinds, and a step's states, as page.rs numbers them. */
const MARK_IF = 0;
const MARK_TEST = 1;
const MARK_LOOP = 2;
const MARK_CASE = 3;
const MARK_RAN = 4;
const MARK_SAID = 6;
const STATES: GoalState[] = ["met", "run", "wait", "warn"];

const encoder = new TextEncoder();
const decoder = new TextDecoder();

let wasm: Exports;
/** The runtime's memory, as it is now: `sync` after anything that may have grown it. */
let mem = new Uint8Array(0);
let view = new DataView(mem.buffer);

/** The memory's buffer is detached, its length then 0, when the memory grows. */
function sync(): void {
    if (mem.byteLength !== 0) return;
    const buffer = wasm.memory.buffer;
    mem = new Uint8Array(buffer);
    view = new DataView(buffer);
}

/** Where the page writes an answer, in the runtime's memory (page.rs's `reply`): from `replyAt`, `replyRoom` bytes. */
let replyAt = 0;
let replyRoom = 0;

/** An answer, written where the runtime reads it. */
const out = {
    at: 0,

    room(n: number): void {
        if (this.at + n <= replyAt + replyRoom) return;
        const used = this.at - replyAt;
        replyRoom = Math.max(replyRoom * 2, used + n);
        replyAt = wasm.reply(replyRoom);
        sync();
        this.at = replyAt + used;
    },

    u8(x: number): void {
        this.room(1);
        mem[this.at++] = x;
    },

    u32(x: number): void {
        this.room(4);
        view.setUint32(this.at, x, true);
        this.at += 4;
    },

    i32(x: number): void {
        this.room(4);
        view.setInt32(this.at, x, true);
        this.at += 4;
    },

    f64(x: number): void {
        this.room(8);
        view.setFloat64(this.at, x, true);
        this.at += 8;
    },

    text(s: string): void {
        // Three bytes a UTF-16 unit at most.
        this.room(4 + 3 * s.length);
        const at = this.at + 4;
        let n = 0;
        while (n < s.length) {
            const c = s.charCodeAt(n);
            if (c >= 0x80) break;
            mem[at + n++] = c;
        }
        if (n < s.length) n = encoder.encodeInto(s, mem.subarray(at, at + 3 * s.length)).written;
        view.setUint32(this.at, n, true);
        this.at = at + n;
    },
};

/** What the runtime wrote for the page, read in order from `at`: read whole before the runtime runs again. */
const inp = {
    at: 0,

    u8(): number {
        return mem[this.at++];
    },

    u32(): number {
        this.at += 4;
        return view.getUint32(this.at - 4, true);
    },

    i32(): number {
        this.at += 4;
        return view.getInt32(this.at - 4, true);
    },

    f64(): number {
        this.at += 8;
        return view.getFloat64(this.at - 8, true);
    },

    text(): string {
        const n = this.u32();
        const from = this.at;
        this.at += n;
        if (n > 32) return decoder.decode(mem.subarray(from, this.at));
        let s = "";
        for (let i = from; i < this.at; i++) {
            const c = mem[i];
            if (c >= 0x80) return decoder.decode(mem.subarray(from, this.at));
            s += String.fromCharCode(c);
        }
        return s;
    },

    /** Past a text, unread. */
    skip(): void {
        const n = this.u32();
        this.at += n;
    },

    site(): Site {
        return {at: this.u32(), end: this.u32(), file: this.u32()};
    },

    value(): Value {
        switch (this.u8()) {
            case UNDEF:
                return undefined;
            case NULL:
                return null;
            case FALSE:
                return false;
            case TRUE:
                return true;
            case NUM:
                return this.f64();
            case TICK:
                return {tick: this.f64()};
            case TEXT:
                return this.text();
            case LIST: {
                const n = this.u32();
                const list = new Array<Value>(n);
                for (let i = 0; i < n; i++) list[i] = this.value();
                return list;
            }
            case HANDLE: {
                const kind = this.u8();
                return handleOf(kind, this.f64());
            }
            case DEF: {
                const kind = this.u8();
                return defOf(kind, this.i32());
            }
            case CMD: {
                const fn = COMMANDS[this.u8()];
                const cmd = packetOf(this.u32());
                const why = this.text();
                return {cmd, fn, why, site: this.site()};
            }
            default:
                throw new Error("a value the runtime wrote");
        }
    },

    args(): Value[] {
        const n = this.u32();
        const list = new Array<Value>(n);
        for (let i = 0; i < n; i++) list[i] = this.value();
        return list;
    },

    /** A tick's result (page.rs's `put_outcome`). */
    result(): TickResult {
        const sent = new Array<Sent>(this.u32());
        for (let i = 0; i < sent.length; i++) {
            const packet = packetOf(this.u32());
            const fn = COMMANDS[this.u8()];
            const why = this.text();
            sent[i] = {packet, fn, why, site: this.site()};
        }
        const marks = new Array<Mark>(this.u32());
        for (let i = 0; i < marks.length; i++) {
            const at = this.u32();
            const end = this.u32();
            const file = this.u32();
            const k = this.u8();
            if (k === MARK_RAN) marks[i] = {at, end, file, k: "ran"};
            else if (k === MARK_TEST) marks[i] = {at, end, file, k: "test", holds: this.u8() !== 0};
            else if (k === MARK_IF) {
                const holds = this.u8() !== 0;
                marks[i] = {at, end, file, k: "if", holds, parts: this.u8() !== 0};
            } else if (k === MARK_LOOP) marks[i] = {at, end, file, k: "loop", n: this.u32()};
            else if (k === MARK_CASE) marks[i] = {at, end, file, k: "case", value: this.text()};
            else if (k === MARK_SAID) marks[i] = {at, end, file, k: "said", text: this.text()};
            else {
                const state = STATES[this.u8()];
                const source = this.u8() !== 0;
                const fn = this.text();
                marks[i] = {at, end, file, k: "step", fn, state, why: this.text(), source};
            }
        }
        const chain = new Array<Running>(this.u32());
        for (let i = 0; i < chain.length; i++) {
            const at = this.u32();
            const end = this.u32();
            const file = this.u32();
            const fn = this.text();
            chain[i] = {at, end, file, fn, f: this.i32()};
        }
        const written = this.u8();
        const wrote = (written & 1) !== 0;
        const changed = (written & 2) !== 0;
        let error: TickResult["error"] = null;
        if (this.u8() !== 0) {
            const at = this.u32();
            const end = this.u32();
            const file = this.u32();
            error = {at, end, file, message: this.text()};
        }
        const work = this.u32();
        const host = this.u32();
        // Without a prototype: a function may have any name, `__proto__` too.
        const by = Object.create(null) as Record<string, number>;
        for (let n = this.u32(); n > 0; n--) {
            const name = this.text();
            by[name] = this.u32();
        }
        const doing = this.text();
        const costs = this.costs();
        const totals = this.costs();
        const beside = this.u32();
        const over = this.u8() !== 0;
        return {sent, marks, chain, wrote, changed, error, work, host, by, doing, costs, totals, aside: beside, over};
    },

    /** What places of the code took (page.rs's `put_outcome`). */
    costs(): Cost[] {
        const costs = new Array<Cost>(this.u32());
        for (let i = 0; i < costs.length; i++) {
            const at = this.u32();
            const end = this.u32();
            const file = this.u32();
            costs[i] = {at, end, file, units: this.u32()};
        }
        return costs;
    },
};

/** A kind of handle the runtime knows by number: its name, and whether its handles are refs, a kind and an id. */
interface Kind {
    name: string;
    /** Its handles' `of` is `{kind: name, id}`, which crosses as the id; else each `of` is kept here, by its place. */
    ref: boolean;
}

/** A tick, or a start, running: its host, and what the host gave through the meter for the call it is answering. */
interface Run {
    host: Host;
    left: number;
    charged: number;
    faulted: string | null;
    /** What the host threw as it answered, the first alone: thrown on once the runtime has returned. */
    thrown: boolean;
    threw: unknown;
    /** The inputs told the runtime this tick, each once; those first told in a test under way. */
    told: Set<number>;
    testing: number[] | null;
}

/** Which instance `wasm` is: what an earlier one held is gone. */
let epoch = 0;
let NAMES: string[] = [];
let COMMANDS: string[] = [];
let OPS: CompareOp[] = [];
let DEFS: DefKind[] = [];
/** The defs that have crossed, by kind and id: `defValue`'s, found without making its key. */
let defs: Map<number, Def>[] = [];
const kinds: Kind[] = [];
const kindIds = new Map<string, number>();
/** What a handle that is no ref is of, by the id it crosses as: kept while the instance is. The lab's are all refs. */
const others: unknown[] = [];
/** The packets of the commands the runtime holds, by the number it knows each by. */
const packets = new Map<number, Packet>();
let nextPacket = 0;
let running: Run | null = null;
/** While the runtime asks its watch (`changed`): an input's version now, by its number. */
let versions: ((key: number) => Version) | null = null;

/** What the runtime's last call wrote, as text. */
function written(): string {
    sync();
    const at = wasm.run_output();
    return decoder.decode(mem.subarray(at, at + wasm.run_output_len()));
}

/** A part of the bots' memory (page.rs's `MemStore`): a bot's, by its character's name, the world's or the user's. */
export type MemoryKind = "bot" | "world" | "user";

const MEMORY_KINDS: MemoryKind[] = ["bot", "world", "user"];

/** A part of memory as saved: what `memoryChanged` gives and `memoryLoad` takes. */
export interface MemoryPart {
    kind: MemoryKind;
    /** A bot's character's name; "" for the world's and the user's. */
    name: string;
    bytes: Uint8Array;
}

/** The memory the runtime holds, as last loaded or changed: loaded again into a new instance (`boot`). */
const memoryKept = new Map<string, MemoryPart>();

const keyOf = (kind: MemoryKind, name: string) => `${kind} ${name}`;

function boot(): void {
    wasm = instantiate({
        host_call: hostCall,
        host_drop: (packet) => void packets.delete(packet),
        host_version: (key) => {
            const [hi, lo] = versions?.(key) ?? [0, 0];
            wasm.run_version(hi, lo);
        },
    });
    epoch++;
    replyRoom = 4096;
    replyAt = wasm.reply(replyRoom);
    mem = new Uint8Array(wasm.memory.buffer);
    view = new DataView(mem.buffer);
    kinds.length = 0;
    kindIds.clear();
    others.length = 0;
    packets.clear();
    running = null;
    wasm.run_names();
    const names = JSON.parse(written()) as {
        names: string[];
        commands: string[];
        ops: CompareOp[];
        defs: DefKind[];
    };
    NAMES = names.names;
    COMMANDS = names.commands;
    OPS = names.ops;
    DEFS = names.defs;
    defs = DEFS.map(() => new Map<number, Def>());
    // A new instance holds the memory the last kept.
    for (const part of memoryKept.values()) put(part);
}
boot();

function defOf(kind: number, id: number): Def {
    const of = defs[kind];
    let d = of.get(id);
    if (d === undefined) {
        d = defValue(DEFS[kind], id);
        of.set(id, d);
    }
    return d;
}

function packetOf(id: number): Packet {
    const p = packets.get(id);
    if (p === undefined) throw new Error(`no packet ${id}`);
    return p;
}

const isRef = (h: Handle): h is Handle & {of: {kind: string; id: number}} => {
    const of = h.of;
    return (
        typeof of === "object" &&
        of !== null &&
        "kind" in of &&
        "id" in of &&
        of.kind === h.handle &&
        typeof of.id === "number" &&
        Object.keys(of).length === 2
    );
};

/** The number the runtime knows a kind of handle by, told its name on first use. */
function kindOf(name: string, ref: boolean): number {
    const key = `${ref ? "r" : "o"}${name}`;
    let id = kindIds.get(key);
    if (id === undefined) {
        if (kinds.length >= 256) throw new Error("more than 256 kinds of handle");
        const bytes = encoder.encode(name);
        const at = wasm.kind_name(bytes.length);
        sync();
        mem.set(bytes, at);
        id = wasm.kind_add();
        sync();
        kinds[id] = {name, ref};
        kindIds.set(key, id);
    }
    return id;
}

/** A fact a test asked, as bot-lang-rs page.rs `put_operand` writes it. */
function operand(r: typeof inp): Operand {
    const hasOn = r.u8() !== 0;
    const kind = r.u8();
    const id = r.f64();
    const name = NAMES[r.u8()];
    const has = r.u8() !== 0;
    const args = r.args();
    const lin = r.u8() === 0 ? null : {op: ARITH[r.u8()], k: r.f64(), factFirst: r.u8() !== 0};
    return {on: hasOn ? handleOf(kind, id) : null, name, args: has ? args : null, lin};
}

function handleOf(kind: number, id: number): Handle {
    const k = kinds[kind];
    return {handle: k.name, of: k.ref ? {kind: k.name, id} : others[id]};
}

function putValue(v: Value): void {
    if (v === undefined) out.u8(UNDEF);
    else if (v === null) out.u8(NULL);
    else if (typeof v === "boolean") out.u8(v ? TRUE : FALSE);
    else if (typeof v === "number") {
        out.u8(NUM);
        out.f64(v);
    } else if (typeof v === "string") {
        out.u8(TEXT);
        out.text(v);
    } else if (Array.isArray(v)) {
        out.u8(LIST);
        out.u32(v.length);
        for (const x of v) putValue(x);
    } else if (isTick(v)) {
        out.u8(TICK);
        out.f64(v.tick);
    } else if (isDef(v)) {
        out.u8(DEF);
        out.u8(DEFS.indexOf(v.def));
        out.i32(v.id);
    } else if (isHandle(v)) {
        out.u8(HANDLE);
        if (isRef(v)) {
            out.u8(kindOf(v.handle, true));
            out.f64(v.of.id);
        } else {
            out.u8(kindOf(v.handle, false));
            out.f64(others.push(v.of) - 1);
        }
    } else throw new Error("a command is no answer of the game's");
}

/** What the host gave through the meter as it answered, before its answer. */
function putGiven(run: Run): void {
    out.u8(0);
    out.f64(run.charged);
    if (run.faulted === null) out.u8(0);
    else {
        out.u8(1);
        out.text(run.faulted);
    }
}

/** A call of the runtime's on the host, at `inp`, answered: read whole before the host is asked. */
function answer(run: Run): void {
    const r = inp;
    const op = r.u8();
    run.left = r.u32();
    run.charged = 0;
    run.faulted = null;
    const host = run.host;
    switch (op) {
        case BOT: {
            const name = NAMES[r.u8()];
            const has = r.u8() !== 0;
            const args = r.args();
            const v = host.bot(name, has ? args : null);
            putGiven(run);
            putValue(v);
            return;
        }
        case MEMBER: {
            const kind = r.u8();
            const on = handleOf(kind, r.f64());
            const name = NAMES[r.u8()];
            const has = r.u8() !== 0;
            const args = r.args();
            const v = host.member(on, name, has ? args : null);
            putGiven(run);
            putValue(v);
            return;
        }
        case COMMAND: {
            const fn = COMMANDS[r.u8()];
            const made = host.command(fn, r.args());
            putGiven(run);
            if ("packet" in made) {
                const id = nextPacket;
                nextPacket = (nextPacket + 1) >>> 0;
                packets.set(id, made.packet);
                out.u8(0);
                out.u32(id);
                out.u8(made.packet.k === "idle" ? 1 : 0);
                out.text(made.why);
            } else if ("fault" in made) {
                out.u8(2);
                out.text(made.fault);
            } else {
                out.u8(1);
                out.text(made.warn);
            }
            return;
        }
        case COMPARE: {
            const hasOn = r.u8() !== 0;
            const kind = r.u8();
            const id = r.f64();
            const name = NAMES[r.u8()];
            const cmp = OPS[r.u8()];
            const rhs = r.f64();
            const t = host.compare(hasOn ? handleOf(kind, id) : null, name, r.args(), cmp, rhs);
            putGiven(run);
            out.u8(t === null ? 2 : t ? 1 : 0);
            return;
        }
        case DEF_FACT: {
            const kind = r.u8();
            const id = r.i32();
            const v = host.def(defOf(kind, id), NAMES[r.u8()]);
            putGiven(run);
            putValue(v);
            return;
        }
        case LOOKUP: {
            const kind = DEFS[r.u8()];
            const by = r.u8() !== 0 ? "name" : "id";
            const d = host.lookup(kind, by, r.value());
            putGiven(run);
            if (typeof d === "string") {
                out.u8(1);
                out.text(d);
            } else {
                out.u8(0);
                putValue(d);
            }
            return;
        }
        case TESTING: {
            run.testing = [];
            host.testing?.();
            putGiven(run);
            return;
        }
        case TESTED: {
            const holds = r.u8() !== 0;
            const k = r.u8();
            let test: Test | null = null;
            if (k === 1) test = {k: "truthy", a: operand(r)};
            else if (k === 2) {
                const a = operand(r);
                const op = OPS[r.u8()];
                test = {k: "compare", a, op, b: r.u8() === 0 ? r.f64() : operand(r)};
            }
            // Each input first told in the test is told again when read outside it, once the test is said whole.
            const fresh = run.testing ?? [];
            run.testing = null;
            const taken = host.tested?.(test, holds) ?? false;
            if (taken) for (const key of fresh) run.told.delete(key);
            putGiven(run);
            out.u8(taken ? 1 : 0);
            return;
        }
        case SHOWN: {
            const name = host.shown?.(r.value()) ?? null;
            // Asked with the trace alone: nothing charged or faulted.
            run.charged = 0;
            run.faulted = null;
            putGiven(run);
            if (name === null) out.u8(0);
            else {
                out.u8(1);
                out.text(name);
            }
            return;
        }
        case LACKS: {
            const why = host.lacks(r.value());
            putGiven(run);
            if (why === null) out.u8(0);
            else {
                out.u8(1);
                out.text(why);
            }
            return;
        }
        default:
            throw new Error(`a call ${op} of the runtime's`);
    }
}

/**
 * The runtime's import: the host's answer to the call at `ptr`. Nothing is thrown through the runtime: what the host
 * throws is kept, the runtime told the game did not answer, and thrown on once its tick has returned.
 */
function hostCall(ptr: number): number {
    const run = running;
    sync();
    inp.at = ptr;
    out.at = replyAt;
    try {
        if (run === null) throw new Error("the runtime asks the game outside a run");
        answer(run);
    } catch (e) {
        if (run !== null && !run.thrown) {
            run.thrown = true;
            run.threw = e;
        }
        out.at = replyAt;
        out.u8(1);
    }
    return out.at - replyAt;
}

/** A run begun for `host`, handed its meter. */
function begin(host: Host): Run {
    const run: Run = {
        host,
        left: 0,
        charged: 0,
        faulted: null,
        thrown: false,
        threw: null,
        told: new Set(),
        testing: null,
    };
    host.meter?.({
        left: () => run.left - run.charged,
        charge: (units) => {
            run.charged += units;
        },
        fault: (message) => {
            run.faulted ??= message;
        },
    });
    running = run;
    return run;
}

/** A call into the runtime while `run` runs: a trap replaces the instance; what the host threw is thrown on. */
function into<T>(run: Run | null, f: () => T): T {
    let r: T;
    try {
        r = f();
    } catch (e) {
        boot();
        throw new Trapped(e);
    }
    running = null;
    if (run?.thrown) throw run.threw;
    return r;
}

/** A program the runtime holds, and which instance holds it. */
interface Loaded {
    id: number;
    epoch: number;
}

const programs = new WeakMap<Compiled, Loaded>();
/** Frees what the runtime holds once the page has let go of what stood for it. */
const freed = new FinalizationRegistry<{id: number; epoch: number; bot: boolean}>((held) => {
    if (held.epoch !== epoch) return;
    if (held.bot) wasm.run_free_bot(held.id);
    else wasm.run_free_program(held.id);
});

function loaded(p: Compiled): Loaded {
    const had = programs.get(p);
    if (had?.epoch === epoch) return had;
    const bytes = encoder.encode(irJson(p));
    const id = into(null, () => {
        const at = wasm.run_input(bytes.length);
        sync();
        mem.set(bytes, at);
        return wasm.run_load();
    });
    if (id < 0) throw new Error(written());
    const l = {id, epoch};
    programs.set(p, l);
    freed.register(p, {id, epoch, bot: false});
    return l;
}

/** A bot the runtime holds, started on `program`. */
interface Held {
    id: number;
    epoch: number;
    program: Loaded;
    /** Its character's name: its memory's. */
    name: string;
    /** Its variables as last read, in the order the runtime writes them; `stale` once a tick has written since. */
    values: Value[];
    stale: boolean;
    shown: Record<string, string> | null;
    /**
     * The inputs its host's answers were read from, by the number the runtime's watch keeps each by: a name's number,
     * and by number what the host tells the input's version from.
     */
    inputs: {keys: Map<string, number>; what: unknown[]};
    /** Its last tick's host said what its answers were read from: one that did not is not skipped. */
    watched: boolean;
}

/** The most inputs a bot's are kept by number: past it they are forgotten, and its next tick runs. */
const INPUTS_KEPT = 4096;

/** A bot, by its state as the page reads it. */
const bots = new WeakMap<State, Held>();

/** A state without a prototype, so that every name, `__proto__` too, is a variable of its own. */
const newState = (): State => Object.create(null) as State;

/** What the runtime holds of the bot, its variables or its constants: each one's key and value to `each`. */
function read(
    held: Held,
    mutable: boolean,
    each: (key: string | null, v: Value, i: number) => void,
    keys: boolean,
): void {
    wasm.run_state(held.program.id, held.id, mutable ? 1 : 0);
    sync();
    inp.at = wasm.run_output();
    const n = inp.u32();
    for (let i = 0; i < n; i++) {
        let key: string | null = null;
        if (keys) key = inp.text();
        else inp.skip();
        each(key, inp.value(), i);
    }
}

/** The bot's variables, read again once a tick has written them. */
function values(held: Held): Value[] {
    if (held.stale && held.epoch === epoch) {
        held.stale = false;
        read(held, true, (_, v, i) => (held.values[i] = v), false);
    }
    return held.values;
}

/**
 * A bot of `p` started for `state`, which reads as the bot's variables are from then on, each read of the runtime when
 * it is first asked for after a tick wrote; from `from`'s variables when given.
 */
function hold(p: Compiled, host: Host, state: State, consts: State, from: Held | undefined, name: string): Held {
    const program = loaded(p);
    const run = begin(host);
    const named = encoder.encode(name);
    const id = into(run, () => {
        const at = wasm.run_input(named.length);
        sync();
        mem.set(named, at);
        return wasm.run_start(program.id, from?.program.id ?? -1, from?.id ?? -1);
    });
    if (id < 0) throw new Error((JSON.parse(written()) as {message: string}).message);
    const held: Held = {
        id,
        epoch,
        program,
        name,
        values: [],
        stale: false,
        shown: null,
        inputs: newInputs(),
        watched: false,
    };
    const again = bots.has(state);
    bots.set(state, held);
    freed.register(state, {id, epoch, bot: true});
    read(
        held,
        true,
        (key, v, i) => {
            held.values[i] = v;
            if (key !== null)
                Object.defineProperty(state, key, {enumerable: true, get: () => values(bots.get(state) ?? held)[i]});
        },
        !again,
    );
    read(
        held,
        false,
        (key, v) => {
            if (key !== null) consts[key] = v;
        },
        true,
    );
    return held;
}

/**
 * Runs the top level once, each file's in the order the files start: the variables' first values (the `let`s, the bot's
 * state) and the constants. With `from`, another script's state (the script before an edit), each variable the program
 * still declares, by its file's path and its name, is as `from` has it.
 */
export function start(p: Compiled, host: Host, from?: State, name = ""): {state: State; consts: State} {
    const before = from === undefined ? undefined : bots.get(from);
    const state = newState();
    const consts = newState();
    hold(p, host, state, consts, before?.epoch === epoch ? before : undefined, name);
    return {state, consts};
}

/**
 * One tick: `onTick` from the top; what it returns is sent. `state` and `consts` are `start`'s: `state` reads as the
 * tick left it. A bot whose runtime failed since (`Trapped`) starts afresh first. The tick may take `limit` units, its
 * work and what the host takes beside it (`aside`) together: past that it is `over`, and undone.
 */
export function tick(p: Compiled, state: State, consts: State, host: Host, limit = BUDGET): TickResult {
    let bot = bots.get(state);
    if (bot === undefined) throw new Error("a state no script was started with");
    if (bot.epoch !== epoch) bot = hold(p, host, state, consts, undefined, bot.name);
    const program = loaded(p);
    if (program.id !== bot.program.id) throw new Error("a state of another program");
    const held = bot;
    const run = begin(host);
    let r: TickResult | null = null;
    // What the host's answers are read from goes to the runtime's watch, each input once a tick.
    if (held.inputs.what.length > INPUTS_KEPT) held.inputs = newInputs();
    const {keys, what} = held.inputs;
    const told = run.told;
    held.watched = host.watched !== undefined;
    host.watched?.((name, input, [hi, lo]) => {
        let key = keys.get(name);
        if (key === undefined) {
            key = what.length;
            keys.set(name, key);
            what.push(input);
        }
        if (told.has(key)) return;
        told.add(key);
        run.testing?.push(key);
        wasm.run_dep(key, hi, lo);
    });
    try {
        lastProfile = null;
        wasm.run_profile(profiling ? 1 : 0);
        into(run, () => wasm.run_tick(program.id, held.id, Math.max(0, Math.min(BUDGET, Math.floor(limit)))));
        sync();
        inp.at = wasm.run_output();
        r = inp.result();
        if (profiling) {
            const n = wasm.run_profiled(program.id);
            sync();
            const at = wasm.run_output();
            lastProfile = mem.slice(at, at + n);
        }
    } finally {
        host.watched?.(null);
        // A tick the host threw in may have written first.
        if (r === null || r.wrote) {
            held.stale = true;
            held.shown = null;
        }
    }
    return r;
}

/** Whether ticks keep their profile (`profiled`). */
let profiling = false;
let lastProfile: Uint8Array | null = null;

/** Whether the ticks run from now keep their profile: what each call, statement and host answer took, in order. */
export function profile(on: boolean): void {
    profiling = on;
}

/** The last tick's profile, while ticks keep one (`profile`): bot-lang-rs page.rs's `run_profiled`, read by profile.ts. */
export function profiled(): Uint8Array | null {
    return lastProfile;
}

const newInputs = (): Held["inputs"] => ({keys: new Map(), what: []});

/** The read that makes a tick run its script again: a fact, by its name and the kind of handle it is of; or a command. */
export type Changed = {fact: string; on: string | null} | {command: string} | "inputs";

/**
 * Whether a tick of `state`'s bot that may take `limit` units would run its script otherwise than its last tick's run
 * did, for what that run read from (bot-lang-rs watch.rs): the first read of it that changed, null for none. An input
 * has changed when `host` tells another version of it than the run read; no question of the script's is asked again.
 * "inputs" when the run read from more inputs than a tick is skipped by, or its host says none, or the bot has not run
 * since its inputs were forgotten.
 */
export function changed(state: State, host: Host, limit = BUDGET): Changed | null {
    const bot = bots.get(state);
    if (bot === undefined) throw new Error("a state no script was started with");
    const version = host.version?.bind(host);
    if (bot.epoch !== epoch || !bot.watched || version === undefined) return "inputs";
    const {what} = bot.inputs;
    let code: number;
    versions = (key) => (key < what.length ? version(what[key]) : [0, 0]);
    try {
        code = into(null, () => wasm.run_changed(bot.id, Math.max(0, Math.min(BUDGET, Math.floor(limit)))));
    } finally {
        versions = null;
    }
    if (code < 0) return null;
    if (code >> 24 === 2) return "inputs";
    if (code >> 24 === 1) return {command: COMMANDS[code & 0xff]};
    const kind = (code >> 8) & 0xffff;
    return {fact: NAMES[code & 0xff], on: kind === 0 ? null : kinds[kind - 1].name};
}

/**
 * The host's answer to the call the tick under way is making took `units` beside the tick's work: a new route's price.
 * It counts against the tick's limit as the work does, and the tick's result has it where it was asked for
 * (`TickResult.costs`), no part of its `work`.
 */
export function aside(units: number): void {
    wasm.run_aside(units);
}

/**
 * What the host says of its answer to the call the tick under way is making, which the tick's trace notes at the call:
 * a no route's lack, "no route: lacks Front door key".
 */
export function said(text: string): void {
    const bytes = encoder.encode(text);
    const at = wasm.run_said(bytes.length);
    sync();
    mem.set(bytes, at);
}

/** A walk's tiles, or a stretch's: x and y, a pair a tile. */
export type Tiles = Int32Array;

/** The walk last sent, nothing sent since that ends it: its tiles, and where on the list it was cut from they began. */
export interface Flight {
    tiles: Tiles;
    from: number;
}

/** A walk rule asked, and what it answered: what bot-lang-rs's tests ask the same of (harness/record.ts). */
export interface WalkAsked {
    rule: "cut" | "follows" | "clear";
    tiles: number[];
    x: number;
    y: number;
    flight?: {tiles: number[]; from: number} | null;
    walking?: boolean;
    /** `clear`: the shut doors in view and the NPCs' tiles. */
    doors?: number[];
    bodies?: number[];
    /** `follows`: the bot's place on the stretch when it was answered. */
    at?: number;
    answer: {from: number; to: number; send: boolean} | boolean;
}

/** Who is told each walk rule asked; none but the recorder. */
let walkTap: ((asked: WalkAsked) => void) | null = null;

export function tapWalks(tap: ((asked: WalkAsked) => void) | null): void {
    walkTap = tap;
}

const flightOf = (f: Flight | null) => (f ? {tiles: [...f.tiles], from: f.from} : null);

/** `tiles` and the walk in flight where the runtime reads them (page.rs `walk_input`). */
function walkInput(tiles: Tiles, flight: Flight | null): [number, number, number, number] {
    const sent = flight?.tiles ?? new Int32Array(0);
    const at = wasm.run_input((tiles.length + sent.length) * 4);
    sync();
    for (let i = 0; i < tiles.length; i++) view.setInt32(at + i * 4, tiles[i], true);
    for (let i = 0; i < sent.length; i++) view.setInt32(at + (tiles.length + i) * 4, sent[i], true);
    return [tiles.length / 2, sent.length / 2, flight?.from ?? 0, flight ? 1 : 0];
}

/**
 * What a walk over `tiles` sends of them this tick, the bot on (x, y) (bot-lang-rs/src/walks.rs `cut`, every host's
 * rule): the tiles from `from` to before `to`, and whether they are sent, which they are not while the bot is
 * `walking` the walk in flight.
 */
export function walkCut(
    tiles: Tiles,
    x: number,
    y: number,
    flight: Flight | null,
    walking: boolean,
): {from: number; to: number; send: boolean} {
    const send = wasm.walk_cut(...walkInput(tiles, flight), x, y, walking ? 1 : 0) !== 0;
    const at = wasm.run_output();
    sync();
    const answer = {from: view.getUint32(at, true), to: view.getUint32(at + 4, true), send};
    walkTap?.({rule: "cut", tiles: [...tiles], x, y, flight: flightOf(flight), walking, answer});
    return answer;
}

/**
 * Whether the bot on (x, y) follows the stretch `tiles`, on its tile `at` when it was answered (walks.rs `follows`):
 * `bot.route` then answers the stretch again, its navigator not stepped.
 */
export function walkFollows(
    tiles: Tiles,
    at: number,
    x: number,
    y: number,
    flight: Flight | null,
    walking: boolean,
): boolean {
    const answer = wasm.walk_follows(...walkInput(tiles, flight), x, y, walking ? 1 : 0, at) !== 0;
    walkTap?.({rule: "follows", tiles: [...tiles], x, y, flight: flightOf(flight), walking, at, answer});
    return answer;
}

/**
 * Whether nothing a navigator's step acts on lies ahead of the bot on (x, y) on the walk `tiles` (walks.rs `clear`):
 * `doors` the shut doors and gates in view, x, y, width and height each; `bodies` the NPCs' tiles.
 */
export function walkClear(tiles: Tiles, x: number, y: number, doors: Int32Array, bodies: Int32Array): boolean {
    const at = wasm.run_input((tiles.length + doors.length + bodies.length) * 4);
    sync();
    let i = at;
    for (const part of [tiles, doors, bodies]) {
        for (const n of part) {
            view.setInt32(i, n, true);
            i += 4;
        }
    }
    const answer = wasm.walk_clear(tiles.length / 2, doors.length / 4, bodies.length / 2, x, y) !== 0;
    walkTap?.({rule: "clear", tiles: [...tiles], x, y, doors: [...doors], bodies: [...bodies], answer});
    return answer;
}

/** A state's variables, each as a template string shows it, cut at the longest message: what the lab's panel lists. */
export function shown(state: State): Record<string, string> {
    const bot = bots.get(state);
    if (bot?.epoch !== epoch) return {};
    if (bot.shown === null) {
        wasm.run_shown(bot.program.id, bot.id);
        bot.shown = JSON.parse(written()) as Record<string, string>;
    }
    return bot.shown;
}

/** The runtime failing as on a bug of its own, for the tests of what the page does then. */
export function crash(): never {
    into(null, () => wasm.run_free_bot(-1));
    throw new Error("the runtime did not fail");
}

/** A part of memory written at the runtime's input: its name's length, the name, then `bytes`. */
function memoryInput(name: string, bytes: Uint8Array): void {
    const named = encoder.encode(name);
    const at = wasm.run_input(4 + named.length + bytes.length);
    sync();
    view.setUint32(at, named.length, true);
    mem.set(named, at + 4);
    mem.set(bytes, at + 4 + named.length);
}

function put(part: MemoryPart): boolean {
    memoryInput(part.name, part.bytes);
    return wasm.run_memory_load(MEMORY_KINDS.indexOf(part.kind)) !== 0;
}

/** The world's tick is over for the bots' memory: the requests their ticks sent are done, in order, and answered. */
export function worldTick(): void {
    into(null, () => wasm.run_world_tick());
}

/** All memory forgotten, for a run that starts from none. */
export function memoryReset(): void {
    memoryKept.clear();
    into(null, () => wasm.run_memory_reset());
}

/** A part of memory as saved, the bot's from its next start: false for bytes that are not the format, the part as it was. */
export function memoryLoad(part: MemoryPart): boolean {
    const ok = into(null, () => put(part));
    if (ok) memoryKept.set(keyOf(part.kind, part.name), part);
    return ok;
}

/** A part of memory emptied, a bot's live memory of the name too. */
export function memoryClear(kind: MemoryKind, name: string): void {
    into(null, () => {
        memoryInput(name, new Uint8Array(0));
        wasm.run_memory_clear(MEMORY_KINDS.indexOf(kind));
    });
}

/** The parts of memory changed since this was last asked, as saved now. */
export function memoryChanged(): MemoryPart[] {
    into(null, () => wasm.run_memory_changed());
    sync();
    inp.at = wasm.run_output();
    const parts: MemoryPart[] = [];
    for (let i = inp.u32(); i > 0; i--) {
        const kind = MEMORY_KINDS[inp.u8()];
        const name = inp.text();
        const len = inp.u32();
        const bytes = mem.slice(inp.at, inp.at + len);
        inp.at += len;
        const part = {kind, name, bytes};
        memoryKept.set(keyOf(kind, name), part);
        parts.push(part);
    }
    return parts;
}

/** A part of memory's entries: each key, and its value as the lab shows one. */
export function memoryShown(kind: MemoryKind, name: string): [string, string][] {
    const named = encoder.encode(name);
    into(null, () => {
        const at = wasm.run_input(named.length);
        sync();
        mem.set(named, at);
        wasm.run_memory_shown(MEMORY_KINDS.indexOf(kind));
    });
    sync();
    inp.at = wasm.run_output();
    const out: [string, string][] = [];
    for (let i = inp.u32(); i > 0; i--) out.push([inp.text(), inp.text()]);
    return out;
}

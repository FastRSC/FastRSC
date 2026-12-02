import {decodeRow, type PoolKey, type WorldPoolMaps} from "./worldPools.ts";

/**
 * The world's binary frames (live-map's `WorldWire`): a tick's changes to the players, NPCs and ground items, a step
 * in a bit of a bitmap and three of direction. A frame's head is its kind ({@link TICK}), its flags (1 full) and its
 * tick; then a section per class of {@link CLASSES}: the rows gone, the full records (rows new or replacing another's),
 * the steps and the patch records; then the chat lines. A row the page holds is named by its rank among the keys of
 * its class it held before the frame, ascending; a full record's row by its key; then (format 4) the teleport bubbles;
 * then (format 5) the live ticks timed and the memory read. A chat line's head marks (format 6) a line that reaches
 * none of the viewer's own characters, and one the players it was sent to follow. Format 7 adds the sections of the
 * scenery and boundaries that differ from the map's ({@link SCENERY}) after the memory, their ids nullable numbers.
 * Rows are kept in the columns of
 * live-map's JSON world delta, so a page reads them as it reads that delta's.
 */

/**
 * The newest format this page reads. A socket's first binary frame is a hello, its kind and then the format of every frame
 * after it as a varint, in every format; it is never deflated.
 */
export const FORMAT = 7;
/** The format of a world feed's frames, which {@link applyWorldFrame} reads unless told another. */
export const WORLD_FORMAT = 6;
/**
 * The oldest format this page reads: 5 is 6 without a chat line's distant mark and receivers, 4 is 5 without the ticks'
 * times, 3 is 4 without the teleport bubbles and 2 is 3 without the worn items, so a service not yet upgraded still
 * serves it.
 */
export const OLDEST_FORMAT = 2;

export const HELLO = 1;
export const TICK = 2;
/** Another frame, raw-deflated: the service deflates each frame once for all its viewers. */
export const DEFLATED = 3;

/** The classes of a frame in its order, as the page's pools name them. */
const CLASSES: PoolKey[] = ["players", "npcs", "groundItems"];
/** The scenery's classes (format 7 on), after the memory, as the page's pools name them. */
const SCENERY: PoolKey[] = ["objects", "wallObjects"];
const ALL_POOLS: PoolKey[] = ["npcs", "players", "objects", "wallObjects", "groundItems"];

export const WIDTH = 22;
const X = 2;
const Z = 3;
const NAME = 4;
const DIR = 5;
const IN_COMBAT = 6;
const HP = 7;
const MAX_HP = 8;
const COMBAT = 9;
const LOOK = 10;
const SKULLED = 11;
const DMG = 12;
const DMG_TICK = 13;
const MSG = 14;
const MSG_TICK = 15;
const BUBBLE = 16;
const BUBBLE_TICK = 17;
const FLAGS = 18;
const AMOUNT = 19;
const NOTED = 20;
const WORN = 21;

const DX = [0, 1, 1, 1, 0, -1, -1, -1];
const DZ = [-1, -1, 0, 1, 1, 1, 0, -1];
const MOVE_ABSOLUTE = 9;

const CHAT_KINDS = ["public", "private", "clan", "global"];
const CHAT_FROM_SPEAKER = 1 << 2;
const CHAT_OVERHEAD = 1 << 3;
const CHAT_DISTANT = 1 << 4;
const CHAT_HEARD = 1 << 5;

/**
 * A chat line of a frame: its speaker's player key, -1 for none; its number and when it was read, epoch ms; whether it
 * reaches none of the viewer's own characters, and the keys of the players it was sent to, when a frame says (format 6;
 * null before).
 */
export interface WireChat {
    kind: string;
    from: string;
    index: number;
    to: string | null;
    text: string;
    seq: number;
    at: number;
    distant: boolean;
    heard: number[] | null;
}

/**
 * A teleport or telegrab bubble shown at a tile on the frame's tick: `kind` the game's own, 0 a teleport and 1 a
 * telegrab; `flags` the hiding bits staff are sent (1 wilderness, 2 opted out, 4 invisible staff), 0 for the public;
 * `aboutX` and `aboutZ` the tile of the player it gives away, the bubble's own for the public.
 */
export interface WireBubble {
    x: number;
    z: number;
    kind: number;
    flags: number;
    aboutX: number;
    aboutZ: number;
}

/**
 * A live tick timed on the world's game thread: its time there and how late it started against its schedule, in µs;
 * the KiB the game thread allocated in it and the players online after it, null when not sent.
 */
export interface WireTickTime {
    tick: number;
    micros: number;
    lateMicros: number;
    allocatedKib: number | null;
    players: number | null;
}

/**
 * The world's JVM after a live tick, about once a second: the heap used and committed in KiB, the collections and their
 * pauses' ms since the record before, and the last pause's ms, null for none yet.
 */
export interface WireMemory {
    tick: number;
    usedKib: number;
    committedKib: number;
    collections: number;
    pausedMs: number;
    lastPauseMs: number | null;
}

export interface WireTick {
    tick: number;
    full: boolean;
    /** The pools the frame changed. */
    changed: PoolKey[];
    chat: WireChat[];
    bubbles: WireBubble[];
    /** Format 5 on; a seed's hold the last minute or so. */
    ticks: WireTickTime[];
    memory: WireMemory[];
}

const UTF8 = new TextDecoder();

/** The service sends frames of a format this page does not read (`format`), or no hello first (null). */
export class UnknownFormat extends Error {
    readonly format: number | null;

    constructor(format: number | null) {
        super(
            format === null
                ? "the service sent a world frame before its hello"
                : `the service sends format ${format}; this page reads formats ${OLDEST_FORMAT} to ${FORMAT}`,
        );
        this.name = "UnknownFormat";
        this.format = format;
    }
}

/**
 * One socket's binary frames: the first must be a hello of {@link OLDEST_FORMAT} to {@link FORMAT}, which is checked before anything else of the
 * frames is read; each after it is a tick for {@link applyWorldFrame}. Throws {@link UnknownFormat} for a socket of
 * another format.
 */
export class WorldSocket {
    private greeted = false;
    /** The world of the last hello: the world the frames after it are of. */
    world: number | null = null;
    /** The format of the last hello: the format the frames after it are of. */
    format = FORMAT;
    /** The game tick's ms the last hello named; null when it does not say (format 4 and before). */
    tickMs: number | null = null;

    /** The frame `data` holds, inflated; null for the socket's hello. */
    async frame(data: ArrayBuffer | Uint8Array): Promise<Uint8Array | null> {
        const b = data instanceof Uint8Array ? data : new Uint8Array(data);
        if (b[0] === HELLO) {
            const hello = new In(b.subarray(1));
            const format = hello.uvarint();
            if (format < OLDEST_FORMAT || format > FORMAT) throw new UnknownFormat(format);
            this.format = format;
            this.world = hello.uvarint();
            const table: string[] = [];
            hello.nstring(table);
            hello.nstring(table);
            hello.uvarint();
            const tickMs = format >= 5 ? hello.uvarint() : 0;
            this.tickMs = tickMs > 0 ? tickMs : null;
            this.greeted = true;
            return null;
        }
        if (!this.greeted) throw new UnknownFormat(null);
        return inflateFrame(b);
    }
}

/** The frame `data` holds: a {@link DEFLATED} one inflated, any other as it is. */
export async function inflateFrame(data: ArrayBuffer | Uint8Array): Promise<Uint8Array> {
    const b = data instanceof Uint8Array ? data : new Uint8Array(data);
    if (b[0] !== DEFLATED) return b;
    const stream = new Blob([b.slice(1)]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
    const inner = new Uint8Array(await new Response(stream).arrayBuffer());
    if (inner[0] === DEFLATED) throw new Error("a deflated frame inside a deflated frame");
    return inner;
}

class In {
    at = 0;
    readonly b: Uint8Array;

    constructor(b: Uint8Array) {
        this.b = b;
    }

    done(): boolean {
        return this.at === this.b.length;
    }

    u8(): number {
        if (this.at >= this.b.length) throw new Error("the frame ends early");
        return this.b[this.at++];
    }

    uvarint(): number {
        let v = 0;
        let mul = 1;
        for (;;) {
            const c = this.u8();
            v += (c & 0x7f) * mul;
            if ((c & 0x80) === 0) return v;
            mul *= 128;
            if (mul > 2 ** 56) throw new Error("a varint past 2^63");
        }
    }

    nint(): number | null {
        const v = this.uvarint();
        if (v === 0) return null;
        const z = v - 1;
        return z % 2 === 0 ? z / 2 : -(z + 1) / 2;
    }

    ntick(frameTick: number): number | null {
        const age = this.nint();
        return age == null ? null : frameTick - age;
    }

    nstring(table: string[]): string | null {
        const v = this.uvarint();
        if (v === 0) return null;
        if (v % 2 === 1) {
            const i = (v - 1) / 2;
            if (i >= table.length) throw new Error(`string ${i} of ${table.length}`);
            return table[i];
        }
        const len = v / 2 - 1;
        if (this.at + len > this.b.length) throw new Error("a string past the frame");
        const s = UTF8.decode(this.b.subarray(this.at, this.at + len));
        this.at += len;
        table.push(s);
        return s;
    }

    look(table: string[]): string | null {
        const tag = this.uvarint();
        if (tag === 0) return null;
        if (tag === 1) return this.nstring(table);
        if (tag !== 2 && tag !== 3) throw new Error(`no such appearance tag: ${tag}`);
        const sprites: number[] = [];
        if (tag === 3) for (let i = 0; i < 12; i++) sprites.push(this.uvarint());
        const colours: number[] = [];
        for (let i = 0; i < 4; i++) colours.push(this.uvarint());
        return `${sprites.join(",")}|${colours.join(",")}`;
    }

    /** One record's changes, applied to `row`; its id a nullable number when `nintIds`. */
    record(row: unknown[], tick: number, table: string[], nintIds = false): void {
        const head = this.u8();
        const move = head & 0xf;
        if (move >= 1 && move <= 8) {
            const x = row[X];
            const z = row[Z];
            if (typeof x !== "number" || typeof z !== "number") throw new Error("a step of a row without a place");
            row[X] = x + DX[move - 1];
            row[Z] = z + DZ[move - 1];
            row[DIR] = move - 1;
        } else if (move === MOVE_ABSOLUTE) {
            row[X] = this.uvarint();
            row[Z] = this.uvarint();
        } else if (move !== 0) {
            throw new Error(`no such motion: ${move}`);
        }
        if (head & 0x10) row[DIR] = this.nint();
        if (head & 0x20) row[HP] = this.nint();
        if (head & 0x40) {
            row[DMG] = this.nint();
            row[DMG_TICK] = tick;
        }
        if ((head & 0x80) === 0) return;
        const mask = this.uvarint();
        if (mask >= 1 << 12) throw new Error(`no such column in mask ${mask.toString(2)}`);
        if (mask & (1 << 0)) row[1] = nintIds ? this.nint() : this.uvarint();
        if (mask & (1 << 1)) row[NAME] = this.nstring(table);
        if (mask & (1 << 2)) {
            const bits = this.u8();
            row[IN_COMBAT] = bits & 1 ? 1 : null;
            row[SKULLED] = bits & 2 ? 1 : null;
            row[NOTED] = bits & 4 ? 1 : null;
        }
        if (mask & (1 << 3)) row[MAX_HP] = this.nint();
        if (mask & (1 << 4)) row[COMBAT] = this.nint();
        if (mask & (1 << 5)) row[LOOK] = this.look(table);
        if (mask & (1 << 6)) {
            row[DMG] = this.nint();
            row[DMG_TICK] = this.ntick(tick);
        }
        if (mask & (1 << 7)) {
            row[MSG] = this.nstring(table);
            row[MSG_TICK] = this.ntick(tick);
        }
        if (mask & (1 << 8)) {
            row[BUBBLE] = this.nint();
            row[BUBBLE_TICK] = this.ntick(tick);
        }
        if (mask & (1 << 9)) {
            const f = this.uvarint();
            row[FLAGS] = f === 0 ? null : f;
        }
        if (mask & (1 << 10)) row[AMOUNT] = this.nint();
        if (mask & (1 << 11)) row[WORN] = this.worn();
    }

    /** Worn items as live-map's token, `slot:id:amount` joined by commas; null for none. */
    private worn(): string | null {
        const n = this.uvarint() - 1;
        if (n < 0) return null;
        if (n > 64) throw new Error(`worn items: ${n}`);
        const out: string[] = [];
        for (let i = 0; i < n; i++) out.push(`${this.uvarint()}:${this.uvarint()}:${this.uvarint()}`);
        return out.join(",");
    }
}

function emptyRow(): unknown[] {
    return new Array<unknown>(WIDTH).fill(null);
}

type Pool = WorldPoolMaps[PoolKey];

/** The pool's keys in ascending order, which a frame's ranks count among. */
function heldKeys(pool: Pool): number[] {
    if (pool.keys?.length !== pool.rows.size) pool.keys = [...pool.rows.keys()].sort((a, b) => a - b);
    return pool.keys;
}

function rankOf(keys: number[], key: number): number {
    let lo = 0;
    let hi = keys.length - 1;
    while (lo <= hi) {
        const mid = (lo + hi) >>> 1;
        if (keys[mid] < key) lo = mid + 1;
        else if (keys[mid] > key) hi = mid - 1;
        else return mid;
    }
    return -1;
}

const GONE = 1;
/** The most rows gone and new in a section whose keys are spliced rather than merged. */
const SPLICED = 16;
const FULL = 2;
const PATCHED = 3;

/** One class's section as it is read: what became of each row held before it, and the keys of its full records. */
class Section {
    readonly held: number[];
    readonly state: Uint8Array;
    readonly fulls: number[] = [];
    /** The ranks gone, ascending. */
    readonly goneRanks: number[] = [];
    touched = false;

    constructor(held: number[]) {
        this.held = held;
        this.state = new Uint8Array(held.length);
    }

    mark(r: number, s: number): number {
        if (r >= this.held.length) throw new Error(`rank ${r} of ${this.held.length} rows`);
        if (this.state[r] !== 0) throw new Error(`a row twice in a section: ${this.held[r]}`);
        this.state[r] = s;
        this.touched = true;
        return this.held[r];
    }

    /** The row of rank `r`, to be patched in place, padded to {@link WIDTH} columns. */
    patch(pool: Pool, r: number): unknown[] {
        const key = this.mark(r, PATCHED);
        const row = pool.rows.get(key);
        if (!row) throw new Error(`a patch of ${key}, which the page has not`);
        while (row.length < WIDTH) row.push(null);
        return row;
    }

    /**
     * The keys after the frame: those held without the gone, with the full records'. A few changes are spliced into
     * the keys held, which no reader uses after this frame; more are merged into new ones.
     */
    after(): number[] {
        const f = this.fulls;
        const gone = this.goneRanks;
        if (gone.length === 0 && f.length === 0) return this.held;
        if (gone.length + f.length <= SPLICED) {
            const keys = this.held;
            for (let i = gone.length - 1; i >= 0; i--) keys.splice(gone[i], 1);
            for (const key of f) {
                let lo = 0;
                let hi = keys.length;
                while (lo < hi) {
                    const mid = (lo + hi) >>> 1;
                    if (keys[mid] < key) lo = mid + 1;
                    else hi = mid;
                }
                if (keys[lo] !== key) keys.splice(lo, 0, key);
            }
            return keys;
        }
        const out = new Array<number>(this.held.length - gone.length + f.length);
        let o = 0;
        let a = 0;
        for (let r = 0; r < this.held.length; r++) {
            const key = this.held[r];
            while (a < f.length && f[a] < key) out[o++] = f[a++];
            if (a < f.length && f[a] === key) a++;
            if (this.state[r] !== GONE) out[o++] = key;
        }
        while (a < f.length) out[o++] = f[a++];
        out.length = o;
        return out;
    }
}

function section(inp: In, pool: Pool, tick: number, nintIds = false): Section {
    const sec = new Section(heldKeys(pool));
    const table: string[] = [];
    let n = inp.uvarint();
    let r = -1;
    for (let i = 0; i < n; i++) {
        r += 1 + inp.uvarint();
        const key = sec.mark(r, GONE);
        sec.goneRanks.push(r);
        pool.rows.delete(key);
        pool.entities.delete(key);
    }
    n = inp.uvarint();
    let key = -1;
    for (let i = 0; i < n; i++) {
        key += 1 + inp.uvarint();
        const row = emptyRow();
        row[0] = key;
        row[1] = nintIds ? inp.nint() : inp.uvarint();
        inp.record(row, tick, table, nintIds);
        if (row[X] == null || row[Z] == null) throw new Error(`a full record of ${key} without a place`);
        const held = rankOf(sec.held, key);
        if (held >= 0) sec.mark(held, FULL);
        sec.fulls.push(key);
        sec.touched = true;
        pool.rows.set(key, row);
        pool.entities.set(key, decodeRow(row));
    }
    const v = inp.uvarint();
    const steps = Math.floor(v / 2);
    if (steps > sec.held.length) throw new Error(`${steps} steps of ${sec.held.length} rows`);
    const ranks: number[] = [];
    if (v % 2 === 1) {
        const bytes = (sec.held.length + 7) >>> 3;
        if (inp.at + bytes > inp.b.length) throw new Error("a bitmap past the frame");
        for (let j = 0; j < bytes; j++) {
            let bits = inp.b[inp.at + j];
            for (let bit = 0; bits !== 0; bit++, bits >>>= 1) if (bits & 1) ranks.push(j * 8 + bit);
        }
        if (ranks.length !== steps) throw new Error(`a bitmap of ${ranks.length} steps, not ${steps}`);
        inp.at += bytes;
    } else {
        r = -1;
        for (let j = 0; j < steps; j++) {
            r += 1 + inp.uvarint();
            ranks.push(r);
        }
    }
    let bits = 0;
    let have = 0;
    for (const rank of ranks) {
        if (have < 3) {
            bits |= inp.u8() << have;
            have += 8;
        }
        const d = bits & 7;
        bits >>>= 3;
        have -= 3;
        const row = sec.patch(pool, rank);
        const x = row[X];
        const z = row[Z];
        if (typeof x !== "number" || typeof z !== "number") throw new Error("a step of a row without a place");
        row[X] = x + DX[d];
        row[Z] = z + DZ[d];
        row[DIR] = d;
        pool.entities.set(row[0] as number, decodeRow(row));
    }
    n = inp.uvarint();
    r = -1;
    for (let i = 0; i < n; i++) {
        r += 1 + inp.uvarint();
        const row = sec.patch(pool, r);
        inp.record(row, tick, table, nintIds);
        pool.entities.set(row[0] as number, decodeRow(row));
    }
    return sec;
}

/**
 * Applies one binary tick frame to the page's pools, as `applyWorldDelta` applies a JSON one: the rows gone, then the
 * full records, then the steps and patches, then the chat's lines over heads, each row also decoded to its entity; a
 * frame of `format` 4 or later then holds its teleport bubbles, and of 5 or later its ticks timed and memory read. Throws on a frame that does not read; the pools may
 * then hold part of it, and the page waits for the next seed.
 */
export function applyWorldFrame(maps: WorldPoolMaps, frame: ArrayBuffer | Uint8Array, format = WORLD_FORMAT): WireTick {
    const inp = new In(frame instanceof Uint8Array ? frame : new Uint8Array(frame));
    const kind = inp.u8();
    if (kind !== TICK) throw new Error(`not a tick frame: ${kind}`);
    const full = (inp.u8() & 1) !== 0;
    const tick = inp.uvarint();
    if (full) {
        for (const k of ALL_POOLS) {
            maps[k].entities.clear();
            maps[k].rows.clear();
            maps[k].keys = [];
        }
    }
    const changed: PoolKey[] = full ? [...ALL_POOLS] : [];
    const sections = CLASSES.map((cls) => section(inp, maps[cls], tick));
    const chat: WireChat[] = [];
    const lines = inp.uvarint();
    if (lines > 0) {
        let seq = inp.uvarint();
        const at = seq > 0 ? inp.uvarint() : 0;
        const players = maps.players;
        const sec = sections[0];
        const table: string[] = [];
        for (let i = 0; i < lines; i++) {
            const head = inp.u8();
            if (head >= (format >= 6 ? 64 : 16)) throw new Error(`no such chat head: ${head}`);
            if (seq > 0 && i > 0) seq += 1 + inp.uvarint();
            let from = head & CHAT_FROM_SPEAKER ? null : inp.nstring(table);
            const index = inp.nint() ?? -1;
            const to = inp.nstring(table);
            const text = inp.nstring(table) ?? "";
            let heard: number[] | null = null;
            if (format >= 6) {
                heard = [];
                if (head & CHAT_HEARD) {
                    const n = inp.uvarint();
                    if (n > inp.b.length - inp.at)
                        throw new Error(`${n} players a line went to in ${inp.b.length - inp.at} bytes`);
                    let last = 0;
                    for (let h = 0; h < n; h++) {
                        const gap = inp.uvarint();
                        if (gap === 0 && h > 0) throw new Error("the players a line went to out of order");
                        last += gap;
                        heard.push(last);
                    }
                }
            }
            if (head & (CHAT_FROM_SPEAKER | CHAT_OVERHEAD)) {
                let row = players.rows.get(index);
                if (!row) throw new Error(`a line of a speaker the page has not: ${index}`);
                if (head & CHAT_FROM_SPEAKER) from = (row[NAME] as string | null) ?? null;
                if (head & CHAT_OVERHEAD) {
                    const r = rankOf(sec.held, index);
                    if (r >= 0 && sec.state[r] === 0) row = sec.patch(players, r);
                    row[MSG] = text;
                    row[MSG_TICK] = tick;
                    players.entities.set(index, decodeRow(row));
                    sec.touched = true;
                }
            }
            chat.push({
                kind: CHAT_KINDS[head & 3],
                from: from ?? "",
                index,
                to,
                text,
                seq,
                at,
                distant: (head & CHAT_DISTANT) !== 0,
                heard,
            });
        }
    }
    const bubbles: WireBubble[] = [];
    if (format >= 4) {
        const n = inp.uvarint();
        if (n > inp.b.length - inp.at) throw new Error(`${n} bubbles in ${inp.b.length - inp.at} bytes`);
        for (let i = 0; i < n; i++) {
            bubbles.push({
                x: inp.uvarint(),
                z: inp.uvarint(),
                kind: inp.uvarint(),
                flags: inp.uvarint(),
                aboutX: inp.uvarint(),
                aboutZ: inp.uvarint(),
            });
        }
    }
    const ticks: WireTickTime[] = [];
    const memory: WireMemory[] = [];
    if (format >= 5) {
        const n = inp.uvarint();
        if (n > inp.b.length - inp.at) throw new Error(`${n} ticks in ${inp.b.length - inp.at} bytes`);
        for (let i = 0; i < n; i++) {
            const at = tick - inp.uvarint();
            const micros = inp.uvarint();
            const lateMicros = inp.uvarint();
            const kib = inp.uvarint();
            const players = inp.uvarint();
            ticks.push({
                tick: at,
                micros,
                lateMicros,
                allocatedKib: kib === 0 ? null : kib - 1,
                players: players === 0 ? null : players - 1,
            });
        }
        const m = inp.uvarint();
        if (m > inp.b.length - inp.at) throw new Error(`${m} memory records in ${inp.b.length - inp.at} bytes`);
        for (let i = 0; i < m; i++) {
            const at = tick - inp.uvarint();
            const usedKib = inp.uvarint();
            const committedKib = inp.uvarint();
            const collections = inp.uvarint();
            const pausedMs = inp.uvarint();
            const last = inp.uvarint();
            memory.push({
                tick: at,
                usedKib,
                committedKib,
                collections,
                pausedMs,
                lastPauseMs: last === 0 ? null : last - 1,
            });
        }
    }
    const scenery = format >= 7 ? SCENERY.map((cls) => section(inp, maps[cls], tick, true)) : [];
    if (!inp.done()) throw new Error("bytes after the frame");
    CLASSES.forEach((cls, i) => {
        maps[cls].keys = sections[i].after();
        if (sections[i].touched && !full) changed.push(cls);
    });
    scenery.forEach((sec, i) => {
        maps[SCENERY[i]].keys = sec.after();
        if (sec.touched && !full) changed.push(SCENERY[i]);
    });
    return {tick, full, changed, chat, bubbles, ticks, memory};
}

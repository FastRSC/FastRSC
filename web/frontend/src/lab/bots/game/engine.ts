// The lab's bots: the hosted engine built for the page (bot-lang-rs/engine/lab, Gradle's :web:frontend:engineWasm puts
// it in target/engine), on a link to the world's module (module.ts) as a JVM world's engine is on its own
// (docs/hosted-engine.md). The world writes each tick's frame on the link; the engine runs the bots on it and answers
// with their commands, which the world reads at its next tick. Its source is private: a build without it has an empty
// file in its place, and `engineModule` answers null.

import type {Realm} from "../lang/api.ts";
import type {WorldExports} from "./module.ts";
import type {RouteHint} from "../../planner/answer.ts";
import type {NoteEntry, NoteStatus} from "../../../home/bots/notes.ts";
import type {AccountState} from "../../planner/walker.ts";

/** A bot's notes as the engine gives them ({@link Engine.notes}). */
export interface EngineNotes {
    run: number;
    seq: number;
    logged: number;
    status?: NoteStatus | null;
    log: NoteEntry[];
}

const WASM = new URL("../../../../target/engine/lab.wasm", import.meta.url);

/** The module's exports (bot-lang-rs/engine/lab/src/lib.rs). */
interface Exports {
    memory: WebAssembly.Memory;
    input(len: number): number;
    output_ptr(): number;
    output_len(): number;
    failed(): number;
    realm(kimchi: number): number;
    start(kimchi: number): number;
    feed(): number;
    show(): number;
    hold(seat: number, on: number): void;
    commands(): number;
    account(seat: number): number;
    hint(n: number): number;
    program(): number;
    program_free(program: number): void;
    add(seat: number, program: number): void;
    edit(seat: number, program: number): void;
    leave(seat: number): void;
    resume(seat: number): void;
    report(seat: number): number;
    trace(seat: number): number;
    profiled(seat: number): number;
    wake(seat: number): number;
    state(seat: number): number;
    notes(seat: number, seq: number, since: number): number;
    world(): number;
    memory_load(kind: number): number;
    memory_clear(kind: number): void;
    memory_changed(): number;
    memory_shown(kind: number): number;
}

/** A part of the bots' memory (bot_lang's `MemStore`): a bot's, by its character's name, the world's or the user's. */
export type MemoryKind = "bot" | "world" | "user";

/** A part of memory as saved: what `memoryChanged` gives and `memoryLoad` takes. */
export interface MemoryPart {
    kind: MemoryKind;
    /** A bot's character's name; "" for the world's and the user's. */
    name: string;
    bytes: Uint8Array;
}

/** The engine's module, null in a build without it. */
export async function engineModule(): Promise<WebAssembly.Module | null> {
    let bytes: ArrayBuffer;
    if (WASM.protocol === "file:") {
        const fs = "node:fs/promises";
        const {readFile} = (await import(/* @vite-ignore */ fs)) as typeof import("node:fs/promises");
        const b = await readFile(WASM);
        bytes = b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);
    } else {
        const r = await fetch(WASM);
        if (!r.ok) throw new Error(`${WASM.href}: ${String(r.status)}`);
        bytes = await r.arrayBuffer();
    }
    return bytes.byteLength === 0 ? null : WebAssembly.compile(bytes);
}

/**
 * A realm's files the engine reads: the walker's world (`walk`, `cut`, `edges`), the hosted planner's labels, paid legs
 * and scenery sites over it (`labels`, `paid`, `sites`: the bake's `lbl`, `paid` and `sitelist`), which its bots plan on
 * as a host's do, and what stands in it (RulerWorld).
 */
export interface RealmFiles {
    walk: Uint8Array;
    cut: Uint8Array;
    edges: Uint8Array;
    labels: Uint8Array;
    paid: Uint8Array;
    sites: Uint8Array;
    placement: string;
}

/** A bot's state as the engine reports it (lib.rs's `report`). */
export interface Report {
    name: string;
    life: "new" | "running" | "leaving" | "parked" | "gone";
    /** Why its seat is gone, or why it is parked: logged out by the world, its script kept until it is resumed. */
    gone: string | null;
    /** Parked by its login again refused: the login's answer. */
    refused: number | null;
    open: boolean;
    inWorld: boolean;
    stopped: boolean;
    fault: string | null;
    index: number;
    at: [number, number];
    walking: boolean;
    /** By skill: the current level and the base. */
    levels: [number, number][];
    fatigue: number;
    sleeping: boolean;
    /** Each slot: id, amount, bits (1 worn, 2 noted). */
    inventory: [number, number, number][];
    /** Slot, id, amount. */
    worn: [number, number, number][];
    bankOpen: boolean;
    bank: [number, number][];
    shop: {general: boolean; sell: number; buy: number; sensitivity: number; items: [number, number, number][]} | null;
    menu: string[] | null;
    trade: {
        with: number;
        confirm: string | null;
        theirs: [number, number, boolean][];
        ours: [number, number, boolean][];
        accepted: boolean;
        theyAccepted: boolean;
    } | null;
    /** What the bot's client showed it this tick: each whether a player said it, and its text. */
    lines: [boolean, string][];
    /** Its turn this tick: run with a limit, sat out (no units saved), late; none for no turn. */
    turn: {k: "run"; limit: number} | {k: "out"} | {k: "late"} | null;
    saved: number;
    out: boolean;
    why: string | null;
    work: number;
    taken: number;
    over: boolean;
    view: {
        /** index, id, x, y, sprite, hits, max hits, damage, line */
        npcs: [number, number, number, number, number, number, number, number, string | null][];
        /** index, name, x, y, sprite, hits, max hits, combat, damage, line, flags */
        players: [number, string, number, number, number, number, number, number, number, string | null, number][];
        /** x, y, id, amount, flags */
        ground: [number, number, number, number, number][];
    } | null;
    /** The route hints its tick made (`Engine.hint`): each its number, then the bot's tile and the tile asked. */
    hints: [number, number, number, number, number][];
}

const KINDS: Record<MemoryKind, number> = {bot: 0, world: 1, user: 2};
const KIND_NAMES: MemoryKind[] = ["bot", "world", "user"];
const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** The engine's instance: the bots of one user, on one world's link. */
export class Engine {
    private readonly x: Exports;

    constructor(module: WebAssembly.Module) {
        this.x = new WebAssembly.Instance(module, {clock: {now_ms: () => performance.now()}})
            .exports as unknown as Exports;
    }

    private put(bytes: Uint8Array): void {
        const at = this.x.input(bytes.length);
        new Uint8Array(this.x.memory.buffer, at, bytes.length).set(bytes);
    }

    private out(len = this.x.output_len()): Uint8Array {
        return new Uint8Array(this.x.memory.buffer, this.x.output_ptr(), len).slice();
    }

    private text(len?: number): string {
        return decoder.decode(this.out(len));
    }

    /** `f` called, a trap in it thrown as what the module's panic said. */
    private call<T>(f: () => T): T {
        try {
            return f();
        } catch (e) {
            if (!(e instanceof WebAssembly.RuntimeError)) throw e;
            let said = "";
            try {
                said = this.text(this.x.failed());
            } catch {
                // The module's memory is past reading.
            }
            throw new Error(`the engine: ${said || e.message}`, {cause: e});
        }
    }

    realm(kimchi: boolean, files: RealmFiles): void {
        const {walk, cut, edges, labels, paid, sites} = files;
        const parts = [walk, cut, edges, labels, paid, sites, encoder.encode(files.placement)];
        const all = new Uint8Array(parts.reduce((n, p) => n + 4 + p.length, 0));
        const view = new DataView(all.buffer);
        let at = 0;
        for (const p of parts) {
            view.setUint32(at, p.length, true);
            all.set(p, at + 4);
            at += 4 + p.length;
        }
        this.put(all);
        if (this.call(() => this.x.realm(kimchi ? 1 : 0)) < 0) throw new Error(`the engine's realm: ${this.text()}`);
    }

    /** A new run, its bots none: the HELLO to write on the link. */
    start(kimchi: boolean): Uint8Array {
        if (this.call(() => this.x.start(kimchi ? 1 : 0)) < 0) throw new Error(this.text());
        return this.out();
    }

    /** What the world wrote on the link: the commands to write back, empty for none. */
    feed(bytes: Uint8Array): Uint8Array {
        this.put(bytes);
        const n = this.call(() => this.x.feed());
        if (n < 0) throw new Error(`the engine: ${this.text()}`);
        return this.out(n);
    }

    /**
     * What the world wrote on the link after its `labShow`: the seats' records and tiles kept as a tick's, no bot run,
     * so what the lab's calls made shows with no tick taken.
     */
    show(bytes: Uint8Array): void {
        this.put(bytes);
        if (this.call(() => this.x.show()) < 0) throw new Error(`the engine: ${this.text()}`);
    }

    /** The bot on `seat` held, its script not run while it is, or let go. */
    hold(seat: number, on: boolean): void {
        this.call(() => this.x.hold(seat, on ? 1 : 0));
    }

    /** The commands' names by their number, as a run's result numbers them (lang/trace.ts). */
    commands(): string[] {
        return JSON.parse(this.text(this.call(() => this.x.commands()))) as string[];
    }

    /** What the bot's routes are planned for, as the Route panel reads it; null for no such bot. */
    account(seat: number): AccountState | null {
        return JSON.parse(this.text(this.call(() => this.x.account(seat)))) as AccountState | null;
    }

    /**
     * Route hint `n`, of any bot of the run: what a "no route" of `bot.route`'s was answered for. Null once it is no
     * longer kept: a bot keeps its latest 64.
     */
    hint(n: number): RouteHint | null {
        return JSON.parse(this.text(this.call(() => this.x.hint(n)))) as RouteHint | null;
    }

    /** A program, the compiler's IR JSON (export.ts's irJson): its number. */
    program(ir: string): number {
        this.put(encoder.encode(ir));
        const n = this.call(() => this.x.program());
        if (n < 0) throw new Error(`the engine refused the program: ${this.text()}`);
        return n;
    }

    freeProgram(program: number): void {
        this.x.program_free(program);
    }

    /** A bot on `seat`, `name` the character it plays with the hosted `token`: it opens with the next tick. */
    add(seat: number, program: number, user: string, name: string, token: string): void {
        this.put(encoder.encode(`${user}\n${name}\n${token}`));
        this.call(() => this.x.add(seat, program));
    }

    edit(seat: number, program: number): void {
        this.call(() => this.x.edit(seat, program));
    }

    leave(seat: number): void {
        this.call(() => this.x.leave(seat));
    }

    resume(seat: number): void {
        this.call(() => this.x.resume(seat));
    }

    report(seat: number): Report | null {
        return JSON.parse(this.text(this.call(() => this.x.report(seat)))) as Report | null;
    }

    /** The bot's last run's result (bot_lang's trace.rs), empty when read already. */
    trace(seat: number): Uint8Array {
        return this.out(this.call(() => this.x.trace(seat)));
    }

    /** The bot's last run's nodes (bot_lang's trace.rs), empty when read already. */
    profiled(seat: number): Uint8Array {
        return this.out(this.call(() => this.x.profiled(seat)));
    }

    /** What the bot's last tick's skip gate read (runner.rs `Ran::wake`), empty when read already. */
    wake(seat: number): Uint8Array {
        return this.out(this.call(() => this.x.wake(seat)));
    }

    /** The bot's variables as its script's templates show them, by `file#name`. */
    state(seat: number): Record<string, string> {
        return JSON.parse(this.text(this.call(() => this.x.state(seat)))) as Record<string, string>;
    }

    /**
     * The bot's notes (bot_lang's notes.rs): the start they are of, its status's count and its log's; its status where
     * its count is not `seq`, and its log's entries after the first `since`.
     */
    notes(seat: number, seq: number, since: number): EngineNotes | null {
        return JSON.parse(this.text(this.call(() => this.x.notes(seat, seq, since)))) as EngineNotes | null;
    }

    /** The world's tick, the engine's time on it, and the places changed from the boot. */
    world(): {tick: number; ns: number; places: [number, number, number, number, number][]} {
        return JSON.parse(this.text(this.call(() => this.x.world()))) as ReturnType<Engine["world"]>;
    }

    private named(name: string, bytes: Uint8Array = new Uint8Array()): void {
        const n = encoder.encode(name);
        const all = new Uint8Array(4 + n.length + bytes.length);
        new DataView(all.buffer).setUint32(0, n.length, true);
        all.set(n, 4);
        all.set(bytes, 4 + n.length);
        this.put(all);
    }

    memoryLoad(part: MemoryPart): boolean {
        this.named(part.name, part.bytes);
        return this.call(() => this.x.memory_load(KINDS[part.kind])) === 1;
    }

    memoryClear(kind: MemoryKind, name: string): void {
        this.named(name);
        this.call(() => this.x.memory_clear(KINDS[kind]));
    }

    /** The parts of memory changed since the last asked. */
    memoryChanged(): MemoryPart[] {
        const b = this.out(this.call(() => this.x.memory_changed()));
        const v = new DataView(b.buffer);
        const out: MemoryPart[] = [];
        let at = 4;
        for (let i = v.getUint32(0, true); i > 0; i--) {
            const kind = KIND_NAMES[b[at]];
            const n = v.getUint32(at + 1, true);
            const name = decoder.decode(b.subarray(at + 5, at + 5 + n));
            at += 5 + n;
            const len = v.getUint32(at, true);
            out.push({kind, name, bytes: b.slice(at + 4, at + 4 + len)});
            at += 4 + len;
        }
        return out;
    }

    /** A part of memory's entries, each its key and its value shown. */
    memoryShown(kind: MemoryKind, name: string): [string, string][] {
        this.put(encoder.encode(name));
        const b = this.out(this.call(() => this.x.memory_shown(KINDS[kind])));
        const v = new DataView(b.buffer);
        const text = (at: number): [string, number] => {
            const n = v.getUint32(at, true);
            return [decoder.decode(b.subarray(at + 4, at + 4 + n)), at + 4 + n];
        };
        const out: [string, string][] = [];
        let at = 4;
        for (let i = v.getUint32(0, true); i > 0; i--) {
            const [k, a] = text(at);
            const [s, c] = text(a);
            out.push([k, s]);
            at = c;
        }
        return out;
    }
}

/** A hosted token's shape (SessionTokens.shaped): 20 of [A-Za-z0-9]. */
const SHAPE = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/** The token of the `n`th character joined: the world is the lab's own, so no secret is kept. */
export function labToken(n: number): string {
    let s = "";
    let x = (n + 1) * 2654435761;
    for (let i = 0; i < 20; i++) {
        x = (Math.imul(x, 1103515245) + 12345) >>> 0;
        s += SHAPE[x % SHAPE.length];
    }
    return s;
}

/** The world's engine link, the engine on it: each tick the world's frame handed to the engine, its answer back. */
export class EngineLink {
    readonly world: WorldExports;
    readonly engine: Engine;
    private readonly link: number;
    /** The engine's time on the last tick, ms. */
    engineMs = 0;

    constructor(world: WorldExports, engine: Engine, realm: Realm) {
        this.world = world;
        this.engine = engine;
        this.link = world.engineOpen();
        this.write(engine.start(realm === "kimchi"));
    }

    private write(bytes: Uint8Array): void {
        if (bytes.length > 0)
            this.world.engineWrite(this.link, new Int8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength));
    }

    /** What the world wrote after its `labShow`, kept by the engine with no bot run (`Engine.show`). */
    shown(): void {
        const read = this.world.engineRead(this.link);
        if (read === null) throw new Error("the world closed the engine's link");
        if (read.length > 0) this.engine.show(new Uint8Array(read.buffer, read.byteOffset, read.byteLength));
    }

    /** A tick of the world, then of the bots on what it wrote: their commands go with its next. */
    async tick(): Promise<Uint8Array> {
        await this.world.tick();
        const read = this.world.engineRead(this.link);
        if (read === null) throw new Error("the world closed the engine's link");
        const t = performance.now();
        const out = this.engine.feed(new Uint8Array(read.buffer, read.byteOffset, read.byteLength));
        this.engineMs = performance.now() - t;
        this.write(out);
        return out;
    }

    close(): void {
        this.world.engineClose(this.link);
    }
}

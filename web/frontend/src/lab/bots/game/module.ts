// The game world compiled to WebAssembly (:sandbox, docs/wasm-sandbox.md): its runtime and module loaded, the same in a
// browser's worker and on Node. One world a module.

/** The module's exports (fastrsc.sandbox.wasm.Exports), the world's only way in. */
export interface WorldExports {
    boot(bundle: Int8Array, conf: string, overrides: string): Promise<void>;
    /** Holds a character for its next login: `key=value` lines (fastrsc.sandbox.Character). */
    character(text: string): void;
    /** What the custom client sends after its credentials: the world's limits. */
    loginLimits(): Int8Array;
    /** The flags the world's custom client draws and sends by, as JSON. */
    clientFlags(): string;
    connect(): number;
    send(conn: number, bytes: Int8Array): void;
    close(conn: number): void;
    closed(conn: number): boolean;
    tick(): Promise<void>;
    drain(conn: number): Int8Array;
    seed(seed: string): Promise<void>;
    digest(): Int8Array;
    /** The character a player plays, as the lab's panel reads it: JSON, or the empty text for none in the world. */
    labCharacter(username: string): Promise<string>;
    /** A staff edit's JSON object made to the character a player plays: `{"line"}` or `{"refused"}`. */
    labEdit(username: string, edit: string): Promise<string>;
    /**
     * What the lab's calls made at this tick boundary written to every player's client now, as the next tick's update
     * phase would show it: each player's view update, then what its outbox holds. No tick runs.
     */
    labShow(): Promise<void>;
    /** The character a player plays killed with no opponent: `{}` or `{"refused"}`. */
    labKill(username: string): Promise<string>;
    /** An NPC spawned at a tile, within `radius` of it, never respawning, gone after `minutes`: `{}` or `{"refused"}`. */
    labSpawnNpc(id: number, x: number, y: number, radius: number, minutes: number): Promise<string>;
    /** The NPC at `index` killed by no player's hand: `{}` or `{"refused"}`. */
    labKillNpc(index: number): Promise<string>;
    /** The NPC at `index`, waiting to respawn, respawned now: `{}` or `{"refused"}`. */
    labRespawnNpc(index: number): Promise<string>;
    /** The NPCs waiting to respawn, as JSON: Respawning (protocol.ts) objects. */
    labRespawns(): Promise<string>;
    /** Each player's look as the world feed shows it, as JSON: `[{index, look, worn}]`, the renderer's tokens. */
    labLooks(): Promise<string>;
    /** What opens a shop or the bank, as the content says to the character a player plays, as JSON: Openers (lab.ts). */
    labOpeners(username: string): Promise<string>;
    /** The quests a character's stages are of, as JSON. */
    labQuests(): string;
    /** A link to the world as the hosted engine's, in memory (docs/hosted-engine.md): its number. */
    engineOpen(): number;
    /** The engine's bytes on link `link`. */
    engineWrite(link: number, bytes: Int8Array): void;
    /** What the world wrote on link `link` since the last read; null once it closed the link and it was all read. */
    engineRead(link: number): Int8Array | null;
    engineClose(link: number): void;
    /** Keeps `token` as the hosted token of `username`'s character, held by `character`: false for no such character. */
    hostedToken(username: string, token: string): boolean;
    /** What a bot reads of the world's rules, as JSON: {@link ServerTraits}. */
    serverTraits(): string;
}

/** What a bot reads of the world's rules, from its conf (fastrsc.sandbox.Sandbox.serverTraits). */
export interface ServerTraits {
    /** The game tick. */
    tickMs: number;
    /** The ticks from the warning to stand still no longer to the logout. */
    idleTimeOut: number;
    /** A fight's ticks count towards that logout. */
    idleInFights: boolean;
}

interface Imports {
    teavmConsole: {putcharStdout(c: number): void; putcharStderr(c: number): void};
}

interface TeaVM {
    wasmGC: {
        load(
            module: Int8Array,
            options: {installImports(imports: Imports): void},
        ): Promise<{exports: WorldExports & {main(args: string[]): void}}>;
    };
}

/** Where the world's standard output and error go, a line at a time. */
export interface WorldConsole {
    out: (line: string) => void;
    err: (line: string) => void;
}

const CONSOLE: WorldConsole = {out: (l) => console.log(l), err: (l) => console.error(l)};

/** A stream of the world's characters, `print` told each line. */
function lines(print: (line: string) => void): (c: number) => void {
    let line = "";
    return (c) => {
        if (c !== 10) line += String.fromCharCode(c);
        else {
            print(line);
            line = "";
        }
    };
}

const runtimes = new Map<string, TeaVM>();

/** The modules compiled so far, by the bytes they came from: each load of one is a fresh instance of the same module. */
const modules = new WeakMap<ArrayBufferLike, Map<string, Promise<WebAssembly.Module>>>();

/** WebAssembly as the runtime sees it: its compile answering from `modules`, all else WebAssembly's own. */
const KEEPING = Object.create(WebAssembly, {
    compile: {
        value: (bytes: ArrayBufferView, options?: object) => {
            const byBuffer = modules.get(bytes.buffer) ?? new Map<string, Promise<WebAssembly.Module>>();
            modules.set(bytes.buffer, byBuffer);
            const at = `${String(bytes.byteOffset)}:${String(bytes.byteLength)}`;
            let module = byBuffer.get(at);
            if (!module) {
                module = WebAssembly.compile(bytes as BufferSource, options);
                byBuffer.set(at, module);
            }
            return module;
        },
    },
}) as typeof WebAssembly;

/** A Node message port's or timer's hold on the event loop; a browser's have none. */
interface Held {
    ref?: () => void;
    unref?: () => void;
}

/**
 * A message channel that holds Node's event loop open only while a message is on its way: TeaVM's runtime resumes its
 * green threads through one (`soon`), listening on it for as long as it lives, and a port listened on holds the loop
 * open for good.
 */
class Soon extends MessageChannel {
    constructor() {
        super();
        const into = this.port1 as MessagePort & Held;
        const from = this.port2;
        if (!into.unref) return;
        let handler: ((e: MessageEvent) => void) | null = null;
        let pending = 0;
        Object.defineProperty(into, "onmessage", {
            get: () => handler,
            set: (fn: ((e: MessageEvent) => void) | null) => {
                handler = fn;
            },
        });
        into.addEventListener("message", (e) => {
            if (--pending === 0) into.unref?.();
            handler?.(e);
        });
        into.start();
        into.unref();
        const post = from.postMessage.bind(from) as (message: unknown) => void;
        from.postMessage = (message: unknown) => {
            if (pending++ === 0) into.ref?.();
            post(message);
        };
    }
}

/**
 * A timer that never holds Node's event loop open. The runtime's timers are its green threads' sleeps and timed waits:
 * the world's own background threads (watchdogs, feeds) sleep for good, and what a caller awaits of the world goes on
 * through `Soon`.
 */
function daemonTimeout(fn: () => void, ms: number): unknown {
    const t = setTimeout(fn, ms) as unknown as Held;
    t.unref?.();
    return t;
}

/**
 * TeaVM's runtime, evaluated once for each source: its message channels are `Soon`s, its timers `daemonTimeout`s, and
 * it compiles through `KEEPING`.
 */
function runtimeOf(source: string): TeaVM {
    const had = runtimes.get(source);
    if (had) return had;
    const g = globalThis as {TeaVM?: TeaVM};
    const before = g.TeaVM;
    delete g.TeaVM;
    // The runtime is a script that sets globalThis.TeaVM.
    // eslint-disable-next-line @typescript-eslint/no-implied-eval
    const run = new Function("MessageChannel", "WebAssembly", "setTimeout", source) as (
        channel: typeof MessageChannel,
        wasm: typeof WebAssembly,
        timeout: typeof daemonTimeout,
    ) => void;
    run(Soon, KEEPING, daemonTimeout);
    const made = g.TeaVM as TeaVM | undefined;
    if (before === undefined) delete g.TeaVM;
    else g.TeaVM = before;
    if (!made) throw new Error("the world's runtime set no TeaVM");
    runtimes.set(source, made);
    return made;
}

/**
 * A fresh instance of a world's module, its runtime `runtime`'s text, what it prints going to `print`; the module
 * compiled once for `wasm`.
 */
export async function loadWorld(runtime: string, wasm: Uint8Array, print = CONSOLE): Promise<WorldExports> {
    const teavm = await runtimeOf(runtime).wasmGC.load(new Int8Array(wasm.buffer, wasm.byteOffset, wasm.byteLength), {
        installImports(imports) {
            imports.teavmConsole.putcharStdout = lines(print.out);
            imports.teavmConsole.putcharStderr = lines(print.err);
        },
    });
    teavm.exports.main([]);
    return teavm.exports;
}

// The bot language's module: bot-lang-rs/compile built for WebAssembly (Gradle's :web:frontend:compilerWasm puts it in
// target/wasm), the compiler (compiler.ts), the runtime (machine.ts) and its cost table (costs.ts) in one. It is compiled once, as this module
// loads; each of the two has an instance of its own, so that a trap in one leaves the other's state alone.

export interface Exports {
    memory: WebAssembly.Memory;
    input(len: number): number;
    output(): number;
    output_len(): number;
    compile(): number;
    check(): number;
    is_runnable(): number;
    library_source(): number;
    costs(): number;
    migrations(): number;
    migrate(): number;
    reply(len: number): number;
    kind_name(len: number): number;
    kind_add(): number;
    run_input(len: number): number;
    run_output(): number;
    run_output_len(): number;
    run_names(): number;
    run_load(): number;
    run_free_program(program: number): void;
    run_free_bot(bot: number): void;
    run_start(program: number, fromProgram: number, fromBot: number): number;
    run_tick(program: number, bot: number, limit: number): number;
    run_world_tick(): void;
    run_memory_reset(): void;
    run_memory_load(kind: number): number;
    run_memory_clear(kind: number): void;
    run_memory_changed(): number;
    run_memory_shown(kind: number): number;
    run_aside(units: number): void;
    run_said(len: number): number;
    run_profile(on: number): void;
    run_profiled(program: number): number;
    run_dep(key: number, hi: number, lo: number): void;
    run_version(hi: number, lo: number): void;
    run_changed(bot: number, limit: number): number;
    run_state(program: number, bot: number, mutable: number): number;
    run_shown(program: number, bot: number): number;
    walk_cut(tiles: number, sent: number, from: number, flight: number, x: number, y: number, walking: number): number;
    walk_clear(tiles: number, doors: number, bodies: number, x: number, y: number): number;
    walk_follows(
        tiles: number,
        sent: number,
        from: number,
        flight: number,
        x: number,
        y: number,
        walking: number,
        at: number,
    ): number;
}

/** What the runtime asks of the page (bot-lang-rs/src/page.rs): a call answered, and a packet let go. */
export interface Imports {
    /** The answer's length, written where `reply` said. */
    host_call(ptr: number, len: number): number;
    host_drop(packet: number): void;
    /** Input `key`'s version now, told by `run_version` before it returns. */
    host_version(key: number): void;
}

const WASM = new URL("../../../../target/wasm/bot_lang_compile.wasm", import.meta.url);

async function load(): Promise<WebAssembly.Module> {
    if (WASM.protocol !== "file:") return WebAssembly.compileStreaming(fetch(WASM));
    const fs = "node:fs/promises";
    const {readFile} = (await import(/* @vite-ignore */ fs)) as typeof import("node:fs/promises");
    return WebAssembly.compile(await readFile(WASM));
}

const MODULE = await load();

/** An instance that runs no script: the runtime's imports are never called. */
const NO_HOST: Imports = {
    host_call: () => {
        throw new Error("no script runs in this instance");
    },
    host_drop: () => undefined,
    host_version: () => {
        throw new Error("no script runs in this instance");
    },
};

/** A fresh instance of the module, its memory its own. */
export function instantiate(host: Imports = NO_HOST): Exports {
    return new WebAssembly.Instance(MODULE, {host: {...host}}).exports as unknown as Exports;
}

const decoder = new TextDecoder();

/** What the instance's last call wrote, as text. */
export function outputText(wasm: Exports): string {
    return decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.output(), wasm.output_len()));
}

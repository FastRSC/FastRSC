// The bot language's module: bot-lang-rs/compile built for WebAssembly (Gradle's :web:frontend:compilerWasm puts it in
// target/wasm), the compiler (compiler.ts) and its cost table (costs.ts) in one. It is compiled once, as this module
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
}

const WASM = new URL("../../../../target/wasm/bot_lang_compile.wasm", import.meta.url);

async function load(): Promise<WebAssembly.Module> {
    if (WASM.protocol !== "file:") return WebAssembly.compileStreaming(fetch(WASM));
    const fs = "node:fs/promises";
    const {readFile} = (await import(/* @vite-ignore */ fs)) as typeof import("node:fs/promises");
    return WebAssembly.compile(await readFile(WASM));
}

const MODULE = await load();

/** A fresh instance of the module, its memory its own. */
export function instantiate(): Exports {
    return new WebAssembly.Instance(MODULE, {}).exports as unknown as Exports;
}

const decoder = new TextDecoder();

/** What the instance's last call wrote, as text. */
export function outputText(wasm: Exports): string {
    return decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.output(), wasm.output_len()));
}

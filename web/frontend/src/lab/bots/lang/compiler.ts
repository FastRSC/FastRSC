// The bot language's compiler: bot-lang-rs/compile, built for WebAssembly (Gradle's :web:frontend:compilerWasm puts it
// in target/wasm). It is instantiated once, as this module loads; compile() is synchronous after that.

import {irJson, irOfJson} from "./export.ts";
import type {CompileError, Compiled} from "./ir.ts";

interface Exports {
    memory: WebAssembly.Memory;
    input(len: number): number;
    output(): number;
    output_len(): number;
    library(): number;
    compile(library: number): number;
}

const WASM = new URL("../../../../target/wasm/bot_lang_compile.wasm", import.meta.url);

async function load(): Promise<WebAssembly.Module> {
    if (WASM.protocol !== "file:") return WebAssembly.compileStreaming(fetch(WASM));
    const fs = "node:fs/promises";
    const {readFile} = (await import(/* @vite-ignore */ fs)) as typeof import("node:fs/promises");
    return WebAssembly.compile(await readFile(WASM));
}

const MODULE = await load();
const encoder = new TextEncoder();
const decoder = new TextDecoder();

let wasm: Exports;
/** Each library's handle in the instance. */
let libraries: WeakMap<Compiled, number>;
function instantiate() {
    wasm = new WebAssembly.Instance(MODULE, {}).exports as unknown as Exports;
    libraries = new WeakMap();
}
instantiate();

/** Runs `f` with `text` as the instance's input and returns what it wrote; a fresh instance after a trap. */
function call(text: string, f: () => number): {result: number; output: string} {
    try {
        const bytes = encoder.encode(text);
        // The memory may grow in each call, which leaves its earlier buffer detached.
        const at = wasm.input(bytes.length);
        new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
        const result = f();
        const output = decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.output(), wasm.output_len()));
        return {result, output};
    } catch (e) {
        instantiate();
        throw e;
    }
}

function handle(library: Compiled): number {
    const known = libraries.get(library);
    if (known != null) return known;
    const {result, output} = call(irJson(library), () => wasm.library());
    if (result < 0) throw new Error(`not a compiled library: ${output}`);
    libraries.set(library, result);
    return result;
}

/**
 * Compiles a script; `library` is the functions every script may import (itself compiled with none). A script must
 * export `onTick`; the library has none and no top-level variables.
 */
export function compile(
    source: string,
    library: Compiled | null,
): {ok: true; program: Compiled} | {ok: false; errors: CompileError[]} {
    const lib = library == null ? -1 : handle(library);
    const {output} = call(source, () => wasm.compile(lib));
    if (output.startsWith("i")) return {ok: true, program: irOfJson(output.slice(1), source)};
    const errors = (JSON.parse(output.slice(1)) as [number, number, string][]).map(([at, end, message]) => ({
        at,
        end,
        message,
    }));
    return {ok: false, errors};
}

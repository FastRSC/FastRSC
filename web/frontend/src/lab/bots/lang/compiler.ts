// The bot language's compiler: bot-lang-rs/compile, built for WebAssembly (wasm.ts). Its instance is made once, as this
// module loads; its calls are synchronous after that.
//
// A program is a script, the entry, and the files it imports (bot-lang-rs/compile/src/modules.rs): `./x` and
// `../dir/x`, with or without `.ts`, against the importing file's folder, and the built-in `@fastrsc/library`. Paths
// are relative to the user's folder, `scripts/miner.ts`.

import {irOfJson} from "./export.ts";
import type {Compiled, FileError} from "./ir.ts";
import {LIBRARY_MODULE} from "./names.ts";
import {instantiate, outputText, type Exports} from "./wasm.ts";

const encoder = new TextEncoder();

let wasm: Exports = instantiate();

/** Runs `f` with `text` as the instance's input and returns what it wrote; a fresh instance after a trap. */
function call(text: string, f: () => number): {result: number; output: string} {
    try {
        const bytes = encoder.encode(text);
        // The memory may grow in each call, which leaves its earlier buffer detached.
        const at = wasm.input(bytes.length);
        new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
        const result = f();
        return {result, output: outputText(wasm)};
    } catch (e) {
        wasm = instantiate();
        throw e;
    }
}

/** The built-in library's source, as the compiler has it. */
export const LIBRARY_SOURCE = call("", () => wasm.library_source()).output;

function errorsOf(output: string): FileError[] {
    return (JSON.parse(output.slice(1)) as [string, number, number, string][]).map(([file, at, end, message]) => ({
        file,
        at,
        end,
        message,
    }));
}

type Result = {ok: true; program: Compiled} | {ok: false; errors: FileError[]};

function build(files: ReadonlyMap<string, string>, entry: string, run: boolean): Result {
    const {output} = call(JSON.stringify({files: Object.fromEntries(files), entry, run}), () => wasm.compile());
    if (!output.startsWith("i")) return {ok: false, errors: errorsOf(output)};
    const json = output.slice(1);
    const paths = (JSON.parse(json) as {files: string[]}).files;
    const sources = paths.map((p) => (p === LIBRARY_MODULE ? LIBRARY_SOURCE : (files.get(p) ?? "")));
    return {ok: true, program: irOfJson(json, sources)};
}

/**
 * Compiles `entry`, a script, and the files it imports: the program, or the errors of every file it takes in. The entry
 * must export onTick.
 */
export function compileModules(files: ReadonlyMap<string, string>, entry: string): Result {
    return build(files, entry, true);
}

/** Compiles the file at `path` and the files it imports as a program not run: it needs no onTick, and has no `main`. */
export function compileModule(files: ReadonlyMap<string, string>, path: string): Result {
    return build(files, path, false);
}

/**
 * The errors of the file at `path` and the files it imports, as an editor marks them: a file not run needs no onTick.
 * A file that is not a script runs on the realms of the scripts in `files` that import it: its realm errors are theirs.
 */
export function checkModule(files: ReadonlyMap<string, string>, path: string): FileError[] {
    const request = JSON.stringify({files: Object.fromEntries(files), entry: path, run: false});
    return errorsOf(call(request, () => wasm.check()).output);
}

/** Whether a file is a script the lab can run: it has `export const scriptConfig`. */
export function isRunnable(text: string): boolean {
    return call(text, () => wasm.is_runnable()).result === 1;
}

/** A change to the bot API that old scripts are rewritten for (bot-lang-rs/compile/src/migrate.rs). */
export interface Migration {
    /** What it changes, as the lab says it. */
    note: string;
    /** The API's names whose change it answers, as api.txt names them (apiSnapshot.test.ts). */
    covers: string[];
}

/** Every migration, in order: the one at index `i` takes a script from version `i` to `i + 1`. */
export const MIGRATIONS: readonly Migration[] = JSON.parse(call("", () => wasm.migrations()).output) as Migration[];

/** The bot API's version: the migrations' count. */
export const API_VERSION = MIGRATIONS.length;

/** A script rewritten for API_VERSION, with each migration that changed it and how many places; or why it is not. */
export type Migrated =
    | {ok: true; text: string; changes: {migration: number; places: number}[]}
    | {ok: false; version: number; at: number; end: number; message: string};

/** `text`, written against version `from`, rewritten for API_VERSION. */
export function migrate(text: string, from: number): Migrated {
    const out = JSON.parse(call(JSON.stringify({text, from}), () => wasm.migrate()).output) as
        {text: string; changes: [number, number][]} | {stuck: [number, number, number, string]};
    if ("stuck" in out) {
        const [version, at, end, message] = out.stuck;
        return {ok: false, version, at, end, message};
    }
    return {ok: true, text: out.text, changes: out.changes.map(([migration, places]) => ({migration, places}))};
}

// The names a compiled script is read by: its entry point, the library's module, and its functions' keys.

import type {Compiled, Fn} from "./ir.ts";

/** The script's entry point, run every tick. */
export const MAIN = "onTick";

/** The built-in library's module; the game's names are built in. */
export const LIBRARY_MODULE = "@fastrsc/library";

/** A function's key in its program: the entry's by its name, another file's under the file's path. */
export const fnKey = (p: Compiled, f: Fn) => (f.file === 0 ? f.name : `${p.files[f.file]}/${f.name}`);

/** The function of a key; undefined when the program has none. */
export function fnOfKey(p: Compiled, key: string): Fn | undefined {
    const at = key.lastIndexOf("/");
    const file = at < 0 ? 0 : p.files.indexOf(key.slice(0, at));
    const name = key.slice(at + 1);
    return p.fns.find((f) => f.file === file && f.name === name);
}

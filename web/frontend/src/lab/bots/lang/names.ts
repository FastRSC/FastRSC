// The names a compiled script is read by: its entry point, the modules it imports from, and its functions' keys.

/** The script's entry point, run every tick. */
export const MAIN = "onTick";

/** The module of `bot`, the commands and the types. */
export const BOT_MODULE = "@fastrsc/bot";

/** The module a script imports the library's functions from. */
export const LIBRARY_MODULE = "@fastrsc/library";

/** A function's key among the script's and the library's: its name, the library's under the module's name. */
export const fnKey = (name: string, library: boolean) => (library ? `${LIBRARY_MODULE}/${name}` : name);

// The names a compiled script is read by: its entry point, the library's module, and its functions' keys.

/** The script's entry point, run every tick. */
export const MAIN = "onTick";

/** The module a script imports the library's functions from: the one module there is; the game's names are built in. */
export const LIBRARY_MODULE = "@fastrsc/library";

/** A function's key among the script's and the library's: its name, the library's under the module's name. */
export const fnKey = (name: string, library: boolean) => (library ? `${LIBRARY_MODULE}/${name}` : name);

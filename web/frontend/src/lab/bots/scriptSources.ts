// The library and the starter scripts, as text: what the lab compiles, and the code pane shows.

import API from "./scripts/bot.d.ts?raw";
import CONFIG from "./scripts/config.d.ts?raw";
import KIMCHI from "./scripts/kimchi.d.ts?raw";
import SCRIPT_LIB from "./scripts/language.d.ts?raw";
import LIBRARY from "./scripts/library.ts?raw";
import type {Declared} from "./lang/declarations.ts";
import {exampleOf} from "./examples.ts";

export const LIBRARY_SOURCE = LIBRARY;

/**
 * The API's declarations, built in: the API first, then the language's library, the script's settings and the def
 * tables; then what Kimchi adds, its defs after it.
 */
export const API_FILES: readonly Declared[] = [
    {path: "bot.d.ts", text: API},
    {path: "language.d.ts", text: SCRIPT_LIB},
    {path: "config.d.ts", text: CONFIG},
    ...Object.entries(
        import.meta.glob<string>("./scripts/defs/*.d.ts", {query: "?raw", import: "default", eager: true}),
    ).map(([path, text]) => ({path: path.replace("./scripts/", ""), text})),
    {path: "kimchi.d.ts", text: KIMCHI},
    ...Object.entries(
        import.meta.glob<string>("./scripts/defs/kimchi/*.d.ts", {query: "?raw", import: "default", eager: true}),
    ).map(([path, text]) => ({path: path.replace("./scripts/", ""), text})),
];

/** The shipped scripts, by name: the lab's examples (examples.ts). */
export const STARTER: ReadonlyMap<string, string> = new Map(
    Object.entries(import.meta.glob<string>("./scripts/*.ts", {query: "?raw", import: "default", eager: true}))
        .map(([path, text]) => [path.replace("./scripts/", ""), text] as const)
        .filter(([path]) => path !== "library.ts" && !path.endsWith(".d.ts")),
);

/** The script a new workspace opens first. */
export const FIRST = exampleOf("woodcutter.ts");

/** The library's functions as the library pane lists them: the signature and its doc comment. */
export const LIBRARY_ITEMS = [
    ...LIBRARY.matchAll(/(?:\/\*\* (.*?) \*\/\n)?export function (\w+)(?:<[^>]*>)?\(([^)]*)\)/g),
].map((m) => {
    const [, doc, name, params] = m as unknown as (string | undefined)[];
    return {name: name ?? "", params: (params ?? "").replace(/\??: [\w<>[\]]+/g, ""), doc: doc ?? ""};
});

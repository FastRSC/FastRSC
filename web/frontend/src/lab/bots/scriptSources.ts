// The library and the template scripts, as text: what the lab compiles, and the code pane shows.

import FIGHTER from "./scripts/fighter.ts?raw";
import FISH_COOK from "./scripts/fishcook.ts?raw";
import FISHER from "./scripts/fisher.ts?raw";
import HARVEST from "./scripts/harvest.ts?raw";
import API from "./scripts/fastrsc.d.ts?raw";
import KIND from "./scripts/kind.d.ts?raw";
import SCRIPT_LIB from "./scripts/language.d.ts?raw";
import LIBRARY from "./scripts/library.ts?raw";
import LOOT_RUN from "./scripts/lootrun.ts?raw";
import MINER from "./scripts/miner.ts?raw";
import ORE_MINER from "./scripts/oreminer.ts?raw";
import POWER_CHOPPER from "./scripts/powerchopper.ts?raw";
import PROCESSOR from "./scripts/processor.ts?raw";
import SHOPPER from "./scripts/shopper.ts?raw";
import STALL_THIEF from "./scripts/stallthief.ts?raw";
import WOODCUTTER from "./scripts/woodcutter.ts?raw";
import {compile} from "./lang/compiler.ts";
import type {Declared} from "./lang/declarations.ts";
import type {Compiled} from "./lang/ir.ts";

export const LIBRARY_SOURCE = LIBRARY;

/** The API's declarations, built in: the API first, then the language's library, the kind brand and the def tables. */
export const API_FILES: readonly Declared[] = [
    {path: "fastrsc.d.ts", text: API},
    {path: "language.d.ts", text: SCRIPT_LIB},
    {path: "kind.d.ts", text: KIND},
    ...Object.entries(
        import.meta.glob<string>("./scripts/defs/*.d.ts", {query: "?raw", import: "default", eager: true}),
    ).map(([path, text]) => ({path: path.replace("./scripts/", ""), text})),
];

/** The script templates, by the name the template menu shows. */
export const SCRIPT_TEMPLATES: Record<string, string> = {
    "Woodcutter script": WOODCUTTER,
    "Miner script": MINER,
    "Power chopper script": POWER_CHOPPER,
    "Ore miner script": ORE_MINER,
    "Fighter script": FIGHTER,
    "Shopper script": SHOPPER,
    "Loot run script": LOOT_RUN,
    "Fisher script": FISHER,
    "Fish cook script": FISH_COOK,
    "Stall thief script": STALL_THIEF,
    "Harvest script": HARVEST,
    "Processor script": PROCESSOR,
};

function library(): Compiled {
    const r = compile(LIBRARY, null);
    if (!r.ok) throw new Error(`the library does not compile: ${r.errors.map((e) => e.message).join("; ")}`);
    return r.program;
}

export const LIBRARY_COMPILED = library();

/** The library's functions as the library pane lists them: the signature and its doc comment. */
export const LIBRARY_ITEMS = [
    ...LIBRARY.matchAll(/(?:\/\*\* (.*?) \*\/\n)?export function (\w+)(?:<[^>]*>)?\(([^)]*)\)/g),
].map((m) => {
    const [, doc, name, params] = m as unknown as (string | undefined)[];
    return {name: name ?? "", params: (params ?? "").replace(/\??: [\w<>[\]]+/g, ""), doc: doc ?? ""};
});

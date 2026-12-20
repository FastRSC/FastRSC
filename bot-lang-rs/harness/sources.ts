// The bot scripts the harnesses run and compile: the lab's library and templates, record.ts's own scripts, and
// scripts/*.ts here.

import {readdirSync, readFileSync} from "node:fs";
import {relative} from "node:path";
import {fileURLToPath} from "node:url";
import * as lang from "../../web/frontend/src/lab/bots/game/ready.ts";
import {WILLOWS} from "../../web/frontend/src/lab/bots/game/ready.ts";

export {BANK, WILLOWS} from "../../web/frontend/src/lab/bots/game/ready.ts";
export {lang};

const SCRIPTS = new URL("../../web/frontend/src/lab/bots/scripts/", import.meta.url);
const EDGE = new URL("./scripts/", import.meta.url);

/** A script of the lab's: the library or a template. */
export const source = (name: string) => readFileSync(new URL(name, SCRIPTS), "utf8");

/** The lab's templates the runtime's corpus runs. */
export const TEMPLATES = ["woodcutter.ts", "miner.ts"];

/** Every script of the lab's but the library, by file name, in order. */
export function labScripts(): [string, string][] {
    return readdirSync(SCRIPTS)
        .filter((f) => f.endsWith(".ts") && !f.endsWith(".d.ts") && f !== "library.ts")
        .sort()
        .map((f) => [f, source(f)]);
}

const MODULES = new URL("./modules/", import.meta.url);

/** The entry of modules/, a program of several files. */
export const MODULES_ENTRY = "scripts/main.ts";

/** modules/'s files by path, the entry first. */
export function modulesProgram(): Map<string, string> {
    const dir = fileURLToPath(MODULES);
    const paths = readdirSync(dir, {recursive: true, encoding: "utf8"})
        .filter((f) => f.endsWith(".ts"))
        .map((f) => relative(dir, `${dir}/${f}`))
        .sort((a, b) => (a === MODULES_ENTRY ? -1 : b === MODULES_ENTRY ? 1 : a < b ? -1 : 1));
    return new Map(paths.map((p) => [p, readFileSync(new URL(p, MODULES), "utf8")]));
}

/** scripts/*.ts, by name, in order: they reach every value, fault and mark the runtime has. */
export function edgeScripts(): [string, string][] {
    return readdirSync(EDGE)
        .filter((f) => f.endsWith(".ts"))
        .sort()
        .map((f) => [f.replace(/\.ts$/, ""), readFileSync(new URL(f, EDGE), "utf8")]);
}

/** A woodcutter that clicks its tree every tick, batching or not: the most a script asks of the runtime. */
export const CLICKER = `${source("woodcutter.ts").replace(
    "gather(SceneryId.TREE_WILLOW)",
    "chopNow(SceneryId.TREE_WILLOW)",
)}
function chopNow(trees: SceneryDefs): Action {
    if (inventoryFull()) return done(WARNING);
    const tree = bot.nearestScenery(trees);
    if (!tree) return done(WARNING);
    if (!bot.reachable(tree.x, tree.y)) return done(WARNING);
    return bot.interact(tree);
}
`;

/** lang.test.ts's scripts, as record.ts runs them, staged at the willows (game/ready.ts). */
export const LANG: Record<string, string> = {
    rungs: `export function onTick(): Action {
    return first() ?? second() ?? third() ?? bot.walk(1, 2);
}
function first(): Action {
    return done("Nothing first");
}
function second(): Action {
    if (bot.x > 10) return done(WARNING, "Too far east");
    return done();
}
function third(): Action {
    return bot.x > ${WILLOWS.x} ? idle() : done(WARNING);
}`,
    lists: `export function onTick(): Action {\n    return [bot.walk(1, 1), [done(), bot.walk(2, 2)], done(WARNING), bot.walk(3, 3)];\n}`,
    five: `export function onTick(): Action {\n    return [bot.walk(1, 1), bot.walk(2, 2), bot.walk(3, 3), bot.walk(4, 4), bot.walk(5, 5)];\n}`,
    grid: `let grid = [[1, 2], [3, 4]];
export function onTick(): Action {
    grid = [...grid, [5]];
    if (grid.length > 3) return grid;
    return grid[0][1] == 2 ? idle() : done();
}`,
    shadow: `import {gather} from "@fastrsc/library";
export function onTick(): Action {
    return inventoryFull() ? gather([SceneryId.TREE_WILLOW]) : bot.stop("not full");
}
function inventoryFull() {
    return bot.x == ${WILLOWS.x};
}`,
    explain: `import {have} from "@fastrsc/library";
export function onTick(): Action {
    return bot.wearing([ItemId.RUNE_AXE]) ? done() : have(1, [ItemId.RUNE_AXE], true);
}`,
    forever: `export function onTick(): Action {\n    while (true) {}\n}`,
    hints: `export function onTick(): Action {
    let n = 0;
    for (const x of [1, 2, 3]) n += x;
    switch (n) {
        case 6:
            break;
    }
    if (n > 5 && n < 3 && bot.x > 0) return idle();
    return n == 6 ? done() : idle();
}
function unused(): Action {
    return done();
}`,
    chop: `import {gather} from "@fastrsc/library";\nexport function onTick(): Action {\n    return gather(SceneryId.TREE_WILLOW);\n}`,
};

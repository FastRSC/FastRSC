// The bot scripts the harnesses run and compile: the lab's library and templates, record.ts's own scripts, and
// scripts/*.ts here.

import {readdirSync, readFileSync} from "node:fs";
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

/** scripts/*.ts, by name, in order: they reach every value, fault and mark the runtime has. */
export function edgeScripts(): [string, string][] {
    return readdirSync(EDGE)
        .filter((f) => f.endsWith(".ts"))
        .sort()
        .map((f) => [f.replace(/\.ts$/, ""), readFileSync(new URL(f, EDGE), "utf8")]);
}

/** A woodcutter that clicks its tree every tick, batching or not: the most a script asks of the runtime. */
export const CLICKER = `${source("woodcutter.ts")
    .replace('gather("Willow Tree")', 'chopNow("Willow Tree")')
    .replace("import {bot, done, idle, stop,", "import {bot, done, idle, interact, stop, WARNING, type SceneryNames,")}
function chopNow(trees: SceneryNames): Action {
    if (inventoryFull()) return done(WARNING);
    const tree = bot.nearestScenery(trees);
    if (!tree.exists) return done(WARNING);
    if (!bot.reachable(tree.x, tree.y)) return done(WARNING);
    return interact(tree);
}
`;

/** lang.test.ts's scripts, as record.ts runs them, staged at the willows (game/ready.ts). */
const BOT = 'import {bot, done, idle, walk, WARNING, type Action} from "@fastrsc/bot";\n';
export const LANG: Record<string, string> = {
    rungs: `${BOT}export function onTick(): Action {
    return first() ?? second() ?? third() ?? walk(1, 2);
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
    lists: `${BOT}export function onTick(): Action {\n    return [walk(1, 1), [done(), walk(2, 2)], done(WARNING), walk(3, 3)];\n}`,
    five: `${BOT}export function onTick(): Action {\n    return [walk(1, 1), walk(2, 2), walk(3, 3), walk(4, 4), walk(5, 5)];\n}`,
    grid: `${BOT}let grid = [[1, 2], [3, 4]];
export function onTick(): Action {
    grid = [...grid, [5]];
    if (grid.length > 3) return grid;
    return grid[0][1] == 2 ? idle() : done();
}`,
    shadow: `import {bot, stop, type Action} from "@fastrsc/bot";
import {gather} from "@fastrsc/library";
export function onTick(): Action {
    return inventoryFull() ? gather(["Willow Tree"]) : stop("not full");
}
function inventoryFull() {
    return bot.x == ${WILLOWS.x};
}`,
    explain: `${BOT}import {have} from "@fastrsc/library";
export function onTick(): Action {
    return bot.wearing(["rune Axe"]) ? done() : have(1, ["rune Axe"], true);
}`,
    forever: `${BOT}export function onTick(): Action {\n    while (true) {}\n}`,
    hints: `${BOT}export function onTick(): Action {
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
    chop: `import {gather} from "@fastrsc/library";\n${BOT}export function onTick(): Action {\n    return gather(["Willow Tree"]);\n}`,
};

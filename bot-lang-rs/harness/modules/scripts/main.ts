// A program of several files: a library file with state of its own, two that call each other, the built-in library,
// and a constant and a scriptConfig read from other files.

import {gather} from "@fastrsc/library";
import {laps, limit, tally} from "../lib/count";
import {isEven} from "../lib/even";
import {scriptConfig as base} from "./base";

export const scriptConfig = {lab: {...base.lab, stats: {Woodcut: 30}}};

let ticks = 0;

export function onTick(): Action {
    ticks += 1;
    if (isEven(ticks % 10)) return tally() ?? gather(SceneryId.TREE_WILLOW);
    return laps() > limit * 20 ? done("enough laps") : gather(SceneryId.TREE_WILLOW);
}

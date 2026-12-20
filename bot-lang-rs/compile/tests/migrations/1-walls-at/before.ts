// The first wall at a tile is the first of the walls at it.

import {walkTo} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {};

function doorAt(x: number, y: number): Wall | undefined {
    return bot.wallAt(x, y, WallDef.DOOR); // a door, or none
}

export function onTick() {
    const gate = bot.wallAt<WallDef>(
        bot.x, // here
        bot.y - 1,
    );
    if (bot.wallAt(1, 2)?.def === WallDef.DOOR) return walkTo(1, 2);
    const open = (bot.wallAt(3, 4) ?? doorAt(5, 6)) !== undefined;
    // bot.wallAt in a comment, and "bot.wallAt(1, 2)" in a string, are text.
    const said = "bot.wallAt(1, 2)";
    const many = bot.wallsAt(7, 8)[0];
    if (gate && open && said && many) return idle();
    return idle();
}

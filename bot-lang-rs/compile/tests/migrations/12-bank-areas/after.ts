import {Bank as Banks} from "@fastrsc/library";

const zanaris = Banks.ZANARIS;
const inside = (x: number, y: number) =>
    x >= Banks.ZANARIS.areas[0].x0 && x <= Banks.ZANARIS.areas[0].x1 && y >= Banks.ZANARIS.areas[0].y0 && y <= Banks.ZANARIS.areas[0].y1;

export function onTick(): Action {
    // A rectangle of one's own keeps its corners.
    const mine = {x0: 1, y0: 2, x1: 3, y1: 4};
    return inside(bot.x, bot.y) && mine.x0 < zanaris.x ? bot.openBank(zanaris) : idle();
}

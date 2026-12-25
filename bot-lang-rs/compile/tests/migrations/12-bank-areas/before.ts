import {Bank as Banks} from "@fastrsc/library";

const zanaris = Banks.ZANARIS;
const inside = (x: number, y: number) =>
    x >= Banks.ZANARIS.x0 && x <= Banks.ZANARIS.x1 && y >= Banks.ZANARIS.y0 && y <= Banks.ZANARIS.y1;

export function onTick(): Action {
    // A rectangle of one's own keeps its corners.
    const mine = {x0: 1, y0: 2, x1: 3, y1: 4};
    return inside(bot.x, bot.y) && mine.x0 < zanaris.x ? bot.openBank(zanaris) : idle();
}

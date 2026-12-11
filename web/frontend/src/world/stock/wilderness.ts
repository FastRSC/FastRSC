// The wilderness's level at the bottom right (drawGame, :5497-5521) and the warning as the character nears it
// (drawDialogWildWarn, :4773-4811). Line numbers are Client_Base orsc/mudclient.java's at 273e630b6.
import type {StockAssets} from "./assets.ts";
import type {Surface} from "./surface.ts";

/**
 * How deep in the wilderness the client reckons a tile (:5498-5502): 2203 less its row past the world's offset of 1776
 * less 944 a floor above 0, and -50 from x 336 east.
 */
export function wildernessDepth(x: number, z: number): number {
    if (x + 2304 >= 2640) return -50;
    const plane = Math.trunc(z / 944);
    return 2203 - (z + 1776 - 944 * plane);
}

/** Whether a tile is in the wilderness, as the client's inWild has it (:5504). */
export function inWilderness(x: number, z: number): boolean {
    return wildernessDepth(x, z) > 0;
}

/** In the wilderness, the skull and its level, a level each 6 rows (:5503-5509). */
export function drawWildernessLevel(s: Surface, a: StockAssets, depth: number): void {
    if (depth <= 0) return;
    const gameWidth = s.width;
    const gameHeight = s.height - 12;
    s.drawSprite(a.gui("GUI:10"), gameWidth - 59, gameHeight - 56);
    s.drawStringCentered("Wilderness", gameWidth - 47, gameHeight - 20, 0xffff00, 1);
    s.drawStringCentered(`Level: ${Math.trunc(depth / 6) + 1}`, gameWidth - 47, gameHeight - 7, 0xffff00, 1);
}

const LINES: readonly [string, number][] = [
    ["If you go much further north you will enter the", -44],
    ["wilderness. This a very dangerous area where", -31],
    ["other players can attack you!", -18],
    ["The further north you go the more dangerous it", 4],
    ["becomes, but the more treasure you will find.", 17],
    ["In the wilderness an indicator at the bottom-right", 39],
    ["of the screen will show the current level of danger", 52],
];

/** The warning, shown once a session as the character comes within 10 rows of the wilderness. */
export class WildWarning {
    /** showUiWildWarn: 0 not yet, 1 shown, 2 done with for the session. */
    state = 0;

    /** A frame at `depth` (:5510-5520): in the wilderness first, never; within 10 rows of it, shown. */
    note(depth: number): void {
        if (depth > 0 && this.state === 0) this.state = 2;
        if (this.state === 0 && depth > -10 && depth <= 0) this.state = 1;
    }

    /**
     * drawDialogWildWarn (:4773-4811): closed by a click on its last line or outside the box, and by the pointer
     * leaving the box. It takes every click.
     */
    draw(s: Surface, x: number, y: number, click: number): void {
        const half = Math.trunc(s.width / 2);
        const middle = Math.trunc((s.height - 12) / 2);
        s.drawBox(half - 170, middle - 90, 340, 180, 0);
        s.drawBoxBorder(half - 170, 340, middle - 90, 180, 0xffffff);
        s.drawStringCentered("Warning! Proceed with caution", half, middle - 70, 0xff0000, 4);
        for (const [text, dy] of LINES) s.drawStringCentered(text, half, middle + dy, 0xffffff, 1);
        const onClose = y > middle + 62 && y <= middle + 74 && x > half - 75 && x < half + 75;
        s.drawStringCentered("Click here to close window", half, middle + 74, onClose ? 0xff0000 : 0xffffff, 1);
        const outside = x < half - 170 || x > half + 170 || y < middle - 90 || y > middle + 90;
        if (click !== 0 && onClose) this.state = 2;
        if (outside) this.state = 2;
    }
}

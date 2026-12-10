// The client's scrolling list (Client_Base orsc/graphics/gui/Panel.java), as its tabs use it.
import {rgb, type Surface, type Sprite} from "./surface.ts";

const COLOR_A = rgb(114, 114, 176);
const COLOR_B = rgb(14, 14, 62);
const COLOR_C = rgb(200, 208, 232);
const COLOR_D = rgb(96, 129, 184);
const COLOR_E = rgb(53, 95, 115);

/** A list's place: its box, font and colours (Panel.addScrollingList). */
export interface ListBox {
    x: number;
    y: number;
    width: number;
    height: number;
    font: number;
    /** The tabs' lists: white entries, grey under the pointer, where the others are black and white. */
    alternativeColour: boolean;
}

/** A list's scroll, which the client keeps per list. */
export interface ListScroll {
    scroll: number;
    dragging: boolean;
}

export interface Pointer {
    x: number;
    y: number;
    /** The button held: 0 none, 1 the left. */
    down: number;
    /**
     * Lines to scroll the list under the pointer by, which the first list drawn under it takes: the mouse wheel's, and
     * a swipe's on touch, as the Android client's swipes scroll the open panel's list (InputImpl.java:136-141).
     */
    wheel?: number;
}

/**
 * Panel.renderScrollingList (:856) with its scrollbar (Panel.renderScrollbar, :836): draws `entries` and answers the
 * entry under the pointer, or -1. A drag on the bar scrolls as the client's does.
 */
export function drawScrollingList(
    s: Surface,
    box: ListBox,
    entries: string[],
    state: ListScroll,
    pointer: Pointer,
    arrowUp: Sprite,
    arrowDown: Sprite,
): number {
    const {x, y, width, height, font} = box;
    const lineHeight = s.fontHeight(font);
    const maxLines = Math.trunc(height / lineHeight);
    let scroll = state.scroll;
    const count = entries.length;
    const wheel = pointer.wheel ?? 0;
    if (wheel !== 0 && pointer.x >= x && pointer.x < x + width && pointer.y >= y && pointer.y < y + height) {
        pointer.wheel = 0;
        scroll = Math.max(0, Math.min(count - maxLines, scroll + wheel));
        state.scroll = scroll;
    }
    if (count <= maxLines) {
        scroll = 0;
        state.scroll = 0;
    } else {
        const barX = width - 12 + x;
        let dragger = Math.trunc((maxLines * (height - 27)) / count);
        if (dragger < 6) dragger = 6;
        if (pointer.down === 1 && pointer.x >= barX && 12 + barX >= pointer.x) {
            if (y < pointer.y && pointer.y < 12 + y && scroll > 0) scroll--;
            if (pointer.y > height - 12 + y && pointer.y < y + height && scroll < count - maxLines) scroll++;
            state.scroll = scroll;
        }
        if (
            pointer.down === 1 &&
            ((pointer.x >= barX && 12 + barX >= pointer.x) ||
                (pointer.x >= barX - 12 && barX + 24 >= pointer.x && state.dragging))
        ) {
            if (pointer.y > 12 + y && y - (12 - height) > pointer.y) {
                state.dragging = true;
                const at = pointer.y - 12 - (y + Math.trunc(dragger / 2));
                scroll = Math.trunc((count * at) / (height - 24));
                if (scroll < 0) scroll = 0;
                if (count - maxLines < scroll) scroll = count - maxLines;
                state.scroll = scroll;
            }
        } else {
            state.dragging = false;
        }
        const draggerY = Math.trunc(((height - dragger - 27) * scroll) / (count - maxLines));
        s.drawBoxBorder(barX, 12, y, height, 0);
        s.drawSprite(arrowUp, 1 + barX, y + 1);
        s.drawSprite(arrowDown, 1 + barX, height - 12 + y);
        s.drawLineHoriz(barX, 13 + y, 12, 0);
        s.drawLineHoriz(barX, y - 13 + height, 12, 0);
        s.drawVerticalGradient(1 + barX, 14 + y, 11, height - 27, COLOR_B, COLOR_A);
        s.drawBox(barX + 3, 14 + y + draggerY, 7, dragger, COLOR_D);
        s.drawLineVert(barX + 2, y + draggerY + 14, COLOR_C, dragger);
        s.drawLineVert(barX + 10, 14 + draggerY + y, COLOR_E, dragger);
    }
    let selected = -1;
    const whitespace = height - lineHeight * maxLines;
    let lineY = Math.trunc((lineHeight * 5) / 6) + y + Math.trunc(whitespace / 2);
    for (let line = scroll; line < count; line++) {
        let colour = box.alternativeColour ? 0xffffff : 0;
        if (
            pointer.x >= 2 + x &&
            pointer.x <= s.stringWidth(font, entries[line]) + 2 + x &&
            pointer.y - 2 <= lineY &&
            pointer.y - 2 > lineY - lineHeight
        ) {
            colour = box.alternativeColour ? 0x808080 : 0xffffff;
            selected = line;
        }
        s.drawColoredString(x + 2, lineY, entries[line], font, colour);
        lineY += lineHeight;
        if (lineY >= height + y) break;
    }
    return selected;
}

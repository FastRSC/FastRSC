// The option menu (drawDialogOptionsMenu, Client_Base orsc/mudclient.java:3693-3792) and the server's message box
// (drawDialogServerMessage, :3794-3839). Line numbers are mudclient.java's unless a comment names another file.
import type {Frame} from "./screen.ts";
import {rgb, type Surface} from "./surface.ts";

/** The dialogue's answers, drawn at the top left as the client draws them; a click anywhere answers. */
export class OptionMenu {
    /** One frame: the PC client's layout, or with `touch` the Android client's (:3697-3742). */
    draw(f: Frame, touch: boolean): void {
        const options = f.model.menu;
        if (options === null) return;
        if (touch) this.drawTouch(f, options);
        else this.drawPc(f, options);
    }

    /**
     * The keys `1` to `9` answer, as the custom client's do where the realm has keyboard shortcuts (:12629-12643).
     * Answers whether the key was used.
     */
    key(k: string, f: Frame): boolean {
        const options = f.model.menu;
        if (options === null || f.model.flags.keyboardShortcuts <= 0 || !/^[1-9]$/.test(k)) return false;
        const option = Number(k) - 1;
        if (option >= options.length) return false;
        f.host.command({kind: "answer", option});
        return true;
    }

    /**
     * :3743-3788: font 1, a line each 12 px from y 12, the line's width and 9 px; where the realm's keyboard shortcuts
     * are above 1, each line numbered "(1) " and its width 24 px more.
     */
    private drawPc(f: Frame, options: string[]): void {
        const {s, pointer} = f;
        const startY = 0;
        const numbered = f.model.flags.keyboardShortcuts > 1;
        const on = (i: number): boolean =>
            pointer.x < s.stringWidth(1, options[i]) + (numbered ? 24 : 9) &&
            pointer.y > startY + 2 + i * 12 &&
            pointer.y < startY + 2 + i * 12 + 12;
        if (f.click === 0) {
            for (let i = 0; i < options.length; i++) {
                const text = (numbered ? `(${i + 1}) ` : "") + options[i];
                s.drawString(text, 6, i * 12 + 12 + startY, on(i) ? 0xff0000 : 0xffff, 1);
            }
            return;
        }
        let option = -1;
        for (let i = 0; i < options.length; i++) {
            if (on(i)) {
                option = i;
                break;
            }
        }
        f.host.command({kind: "answer", option});
        f.click = 0;
    }

    /** :3697-3742: font 6, a line each 20 px from y 25, x 5, as wide as the widest line and 15 px. */
    private drawTouch(f: Frame, options: string[]): void {
        const {s, pointer} = f;
        const startY = 25;
        const startX = 5;
        const spread = 20;
        let highest = 0;
        for (const text of options) highest = Math.max(highest, s.stringWidth(6, text) + 15);
        const on = (i: number): boolean =>
            pointer.x > startX &&
            pointer.x < startX + highest &&
            pointer.y > startY + i * spread - 15 &&
            pointer.y < startY + i * spread;
        if (f.click !== 0) {
            let option = -1;
            for (let i = 0; i < options.length; i++) {
                if (on(i)) {
                    option = i;
                    break;
                }
            }
            f.host.command({kind: "answer", option});
            f.click = 0;
            return;
        }
        const numbered = f.model.flags.keyboardShortcuts > 1;
        for (let i = 0; i < options.length; i++) {
            const text = (numbered ? `(${i + 1})` : "") + options[i];
            s.drawString(text, startX + 10, startY + i * spread, on(i) ? 0xff0000 : 0xffff, 6);
        }
    }
}

/** The combat style menu's box, drawn from x 7, y 15 in five rows of 20 (drawDialogCombatStyle, :2963-3008). */
export function combatStyleWidth(touch: boolean): number {
    return touch ? 140 : 175;
}

/**
 * drawDialogCombatStyle (:2963-3008), shown while the character fights (C_FIGHT_MENU 1, the client's default,
 * :7609-7612): a click on a style's row chooses it, the style the client chose red until the server says another.
 */
export class CombatStyleMenu {
    private chosen: {style: number; over: number | null} | null = null;

    draw(f: Frame, touch: boolean): void {
        const {s, pointer, model} = f;
        const sx = 7;
        const sy = 15;
        const width = combatStyleWidth(touch);
        if (this.chosen !== null && this.chosen.over !== model.combatStyle) this.chosen = null;
        if (f.click !== 0) {
            for (let row = 1; row < 5; row++) {
                if (
                    sx < pointer.x &&
                    pointer.x < width + sx &&
                    pointer.y > row * 20 + sy &&
                    row * 20 + sy + 20 > pointer.y
                ) {
                    f.click = 0;
                    this.chosen = {style: row - 1, over: model.combatStyle};
                    f.host.command({kind: "combat_style", style: row - 1});
                    break;
                }
            }
        }
        const style = this.chosen?.style ?? model.combatStyle ?? 0;
        for (let row = 0; row < 5; row++) {
            const colour = 1 + style === row ? rgb(255, 0, 0) : rgb(190, 190, 190);
            s.drawBoxAlpha(sx, sy + row * 20, width, 20, colour, 128);
            s.drawLineHoriz(sx, sy + row * 20, width, 0);
            s.drawLineHoriz(sx, 20 + sy + row * 20, width, 0);
        }
        const x = Math.trunc(width / 2) + sx;
        s.drawStringCentered(`${touch ? "C" : "Select c"}ombat style`, x, 16 + sy, 0xffffff, 3);
        s.drawStringCentered(`Controlled (+1 ${touch ? "all" : "of each"})`, x, sy + 36, 0, 3);
        s.drawStringCentered(`Aggressive (+3 ${touch ? "str" : "strength"})`, x, 56 + sy, 0, 3);
        s.drawStringCentered(`Accurate   (+3 ${touch ? "att" : "attack"})`, x, sy + 76, 0, 3);
        s.drawStringCentered(`Defensive  (+3 ${touch ? "def" : "defense"})`, x, sy + 96, 0, 3);
    }
}

/** The server's message box: 400 wide, 100 high or the big one 300, centred; it takes every click. */
export class MessageBox {
    draw(f: Frame): void {
        const box = f.model.box;
        if (box === null) return;
        const {s, pointer} = f;
        const width = 400;
        const height = box.big ? 300 : 100;
        const xr = Math.trunc((s.width - width) / 2);
        const yr = Math.trunc((s.height - height) / 2);
        s.drawBox(xr, yr, width, height, 0);
        s.drawBoxBorder(xr, width, yr, height, 0xffffff);
        drawWrappedCenteredString(s, box.text, xr + 256 - 56, yr + 17, width - 40, 1, 0xffffff, true);
        const lineY = Math.trunc((s.height + height - 23) / 2);
        const over = lineY - 12 < pointer.y && lineY >= pointer.y && pointer.x > xr + 50 && pointer.x < xr + 350;
        s.drawStringCentered("Click here to close window", xr + 256 - 56, lineY, over ? 0xff0000 : 0xffffff, 1);
        if (f.click === 1 && over) f.host.command({kind: "box_close"});
        f.click = 0;
    }
}

/**
 * GraphicsController.drawWrappedCenteredString (orsc/graphics/two/GraphicsController.java:806-899), centred, without
 * the custom client's fixed overhead chat: lines broken at the last space before `wrapWidth`, and at `%`.
 */
export function drawWrappedCenteredString(
    s: Surface,
    str: string,
    x: number,
    y: number,
    wrapWidth: number,
    font: number,
    colour: number,
    newLineOnPercent: boolean,
): void {
    let width = 0;
    let lastLineTerm = 0;
    let lastBreak = 0;
    for (let i = 0; i < str.length; i++) {
        if (str[i] === "@" && i + 4 < str.length && str[i + 4] === "@") {
            i += 4;
        } else if (str[i] === "~" && i + 4 < str.length && str[i + 4] === "~") {
            i += 4;
        } else {
            width += s.stringWidth(font, str[i]);
        }
        if (str[i] === " ") lastBreak = i;
        if (str[i] === "%" && newLineOnPercent) {
            width = 1000;
            lastBreak = i;
        }
        if (width > wrapWidth) {
            let lineEndsAt = lastBreak;
            if (lastBreak <= lastLineTerm) lineEndsAt = lastBreak = i;
            s.drawStringCentered(str.substring(lastLineTerm, lineEndsAt), x, y, colour, font);
            // The loop's step then passes over the character after the break unmeasured, as the client's does.
            lastLineTerm = i = 1 + lastBreak;
            y += s.fontHeight(font);
            width = 0;
        }
    }
    if (width > 0) s.drawStringCentered(str.substring(lastLineTerm), x, y, colour, font);
}

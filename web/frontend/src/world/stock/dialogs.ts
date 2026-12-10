// The option menu (drawDialogOptionsMenu, Client_Base orsc/mudclient.java:3693-3792) and the server's message box
// (drawDialogServerMessage, :3794-3839). Line numbers are mudclient.java's unless a comment names another file.
import type {Frame} from "./screen.ts";
import type {Surface} from "./surface.ts";

/** The dialogue's answers, drawn at the top left as the client draws them; a click anywhere answers. */
export class OptionMenu {
    /** One frame: the PC client's layout, or with `touch` the Android client's (:3697-3742). */
    draw(f: Frame, touch: boolean): void {
        const options = f.model.menu;
        if (options === null) return;
        if (touch) this.drawTouch(f, options);
        else this.drawPc(f, options);
    }

    /** The keys `1` to `9` answer, as the custom client's do (:12629-12643). Answers whether the key was used. */
    key(k: string, f: Frame): boolean {
        const options = f.model.menu;
        if (options === null || !/^[1-9]$/.test(k)) return false;
        const option = Number(k) - 1;
        if (option >= options.length) return false;
        f.host.command({kind: "answer", option});
        return true;
    }

    /** :3743-3788: font 1, a line each 12 px from y 12, the line's width and 9 px. */
    private drawPc(f: Frame, options: string[]): void {
        const {s, pointer} = f;
        const startY = 0;
        const on = (i: number): boolean =>
            pointer.x < s.stringWidth(1, options[i]) + 9 &&
            pointer.y > startY + 2 + i * 12 &&
            pointer.y < startY + 2 + i * 12 + 12;
        if (f.click === 0) {
            for (let i = 0; i < options.length; i++) {
                s.drawString(options[i], 6, i * 12 + 12 + startY, on(i) ? 0xff0000 : 0xffff, 1);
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
        for (let i = 0; i < options.length; i++) {
            s.drawString(options[i], startX + 10, startY + i * spread, on(i) ? 0xff0000 : 0xffff, 6);
        }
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

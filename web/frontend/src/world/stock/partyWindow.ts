// The party window (Client_Base com/openrsc/interfaces/misc/PartyGUI.java at 273e630b6): shown by the party's arrival
// and hidden by leaving it (mudclient.java:16387-16393, PacketHandler.java:735-741), so shown while in a party. Its
// "Party" button, which opens the party's setup, its header, which the right button drags, and its members' names and
// levels, crowns, skulls, swords, damage bubbles and hits bars.
import type {StockAssets} from "./assets.ts";
import type {PartyMember} from "../own/client.ts";
import type {GuiModel} from "./model.ts";
import type {Pointer} from "./panel.ts";
import type {Surface} from "./surface.ts";

/** pMemDTimeout's 500 frames of the client's 20 ms game loop (PartyGUI.java:55-57, mudclient.java:11867-11881). */
const DAMAGED_MS = 500 * 20;

/** The icons' GUIparts (EntityHandler.java:431-470) and crown (:507), drawn 14 × 14. */
const SKULL = "GUI:10";
const DAMAGE_TAKEN = "GUI:9";
const SWORD = "GUI:32";
const CROWN = "crowns:1";

/** The button's NComponent (PartyGUI.java:502-511): at 20, 0 in the window, 75 × 15. */
const BUTTON = {x: 20, y: 0, width: 75, height: 15};
/** headerComponent (PartyGUI.java:467-470): at 0, 0 in the window, 142 × 15, under the button. */
const HEADER = {x: 0, y: 0, width: 142, height: 15};
/** partyGuiComponent's width (PartyGUI.java:19, :32-41). */
const WINDOW_WIDTH = 130;

/** Where the window opens: partyGuiComponent's place (PartyGUI.java:21), from the client's game size. */
export function partyWindowAt(width: number, height: number): {x: number; y: number} {
    return {x: Math.trunc((width - 175) / 20), y: height - 12 - 310};
}

/** NComponent.mouseCursorOnComponent (:306-308): its far edges in. */
function onBox(box: {x: number; y: number; width: number; height: number}, x: number, y: number): boolean {
    return x >= box.x && y >= box.y && x <= box.x + box.width && y <= box.y + box.height;
}

/** Math.round of the hits missing in percent (PartyGUI.java:69-74): NaN, of no maximum, rounds to 0. */
function missing(cur: number, max: number): number {
    const p = ((max - cur) / max) * 100;
    return Number.isNaN(p) ? 0 : Math.floor(p + 0.5);
}

export class PartyWindow {
    /** When each member was last seen damaged (pMemD), for its 500 frames. */
    private damagedAt: (number | undefined)[] = [];
    /** Where the header's drag put the window; null where it opens. */
    private moved: {x: number; y: number} | null = null;
    /** partyGuiComponent's height, which the members' count sets as they are drawn (PartyGUI.java:31-42). */
    private height = 37;

    /** The window's place on a game of `width` × `height`. */
    at(width: number, height: number): {x: number; y: number} {
        return this.moved ?? partyWindowAt(width, height);
    }

    /** Whether a point is on the button or the header under it, which take the mouse from the world. */
    onHeader(width: number, height: number, x: number, y: number): boolean {
        const at = this.at(width, height);
        return onBox({...HEADER, x: at.x + HEADER.x, y: at.y + HEADER.y}, x, y);
    }

    private onButton(width: number, height: number, x: number, y: number): boolean {
        const at = this.at(width, height);
        return onBox({...BUTTON, x: at.x + BUTTON.x, y: at.y + BUTTON.y}, x, y);
    }

    /** Whether a member's damage bubble still shows at `now`, so the page draws frames for it. */
    animating(now: number): boolean {
        return this.damagedAt.some((t) => t !== undefined && now - t < DAMAGED_MS);
    }

    /**
     * mainComponent.checkMouseInput (mudclient.java:12344-12349, NComponent.java:252-272), each frame: a left click on
     * the button opens the party's setup and closes the open tab (PartyGUI.java:512-519); else the right button held on
     * the header puts the window's middle under the pointer, 5 px above it, kept from the right and bottom edges and the
     * left (:476-500). Whether the mouse was taken.
     */
    input(width: number, height: number, model: GuiModel, pointer: Pointer, click: number, open: () => void): boolean {
        if (!model.party) return false;
        const {x, y} = pointer;
        if (click === 1 && this.onButton(width, height, x, y)) {
            open();
            return true;
        }
        if (pointer.down !== 2 || !this.onHeader(width, height, x, y)) return false;
        let newX = x - Math.trunc(HEADER.width / 2);
        let newY = y - 5;
        const right = newX + WINDOW_WIDTH;
        const bottom = newY + this.height;
        if (right > width) newX -= right - width;
        if (bottom > height - 12) newY -= bottom - (height - 12);
        if (newX < 0) newX = 0;
        this.moved = {x: newX, y: newY};
        return true;
    }

    /** NComponent.renderComponent (:171-208) of the window: the button, then the members (PartyGUI.java:23-463). */
    draw(s: Surface, a: StockAssets, model: GuiModel, pointer: Pointer, now: number): void {
        if (!model.party) return;
        const at = this.at(s.width, s.height);
        const bx = at.x + BUTTON.x;
        const by = at.y + BUTTON.y;
        const hovered = this.onButton(s.width, s.height, pointer.x, pointer.y);
        s.drawBoxAlpha(bx, by, BUTTON.width, BUTTON.height, hovered ? 0xffffff : 0x454545, 128);
        s.drawBoxBorder(bx, BUTTON.width, by, BUTTON.height, hovered ? 0x454545 : 0xffffff);
        // setFontColor(0xFFFFFF, 0xFF00000): the hovered colour's low 24 bits.
        s.drawStringCentered(
            "Party",
            bx + Math.trunc(BUTTON.width / 2),
            by + s.fontHeight(0),
            hovered ? 0xf00000 : 0xffffff,
            0,
        );
        this.drawMembers(s, a, model, at.x + 25, at.y + 20, now);
    }

    private drawMembers(s: Surface, a: StockAssets, model: GuiModel, x: number, y: number, now: number): void {
        const count = model.partyCount;
        if (count < 1 || count > 5) return;
        this.height = 37 + 20 * (count - 1);
        // The client's arrays hold every slot; a seed's or a stream's may stop short of the count.
        const members: readonly (PartyMember | undefined)[] = model.partyMembers;
        const shown = count;
        for (let i = 0; i < shown; i++) {
            if ((members[i]?.damaged ?? 0) > 0) this.damagedAt[i] = now;
        }
        const damaged = (i: number) => {
            const t = this.damagedAt[i];
            return t !== undefined && now - t < DAMAGED_MS;
        };
        const icon = (location: string, dx: number, dy: number) =>
            s.drawSpriteSized(a.gui(location), x + dx, y + dy, 14, 14);
        const skull = (i: number) => {
            if ((members[i]?.skull ?? 0) > 0) icon(SKULL, 58, -6 + 19 * i);
        };
        const sword = (i: number) => {
            if ((members[i]?.inCombat ?? 0) > 0) icon(SWORD, 45, -6 + 20 * i);
        };
        const bubble = (i: number) => {
            if (damaged(i)) icon(DAMAGE_TAKEN, 84, -6 + 20 * i);
        };
        const crown = (i: number) => {
            if (members[i]?.rank === 1) icon(CROWN, 71, -6 + 20 * i);
        };
        const name = (i: number) => {
            const m = members[i];
            s.drawString(`@yel@${m?.name ?? ""}@whi@-${m?.level ?? 0}`, x - 20, y + 6 + 20 * i, 0xffffff, 0);
        };
        const bar = (i: number) => {
            const m = members[i];
            s.drawBox(x - 20, y + 8 + 20 * i, 100, 4, 0xff0000);
            if (!damaged(i))
                s.drawBox(x - 20, y + 8 + 20 * i, 100 - missing(m?.curHp ?? 0, m?.maxHp ?? 0), 4, 0x00ff00);
        };
        const each = (f: (i: number) => void) => {
            for (let i = 0; i < shown; i++) f(i);
        };
        // Each count's own order (:31-462), which decides what is drawn over what.
        if (count === 1) {
            skull(0);
            sword(0);
            bubble(0);
            name(0);
            crown(0);
            bar(0);
        } else if (count === 2) {
            each(crown);
            each(skull);
            each(bubble);
            each(sword);
            name(0);
            bar(0);
            name(1);
            bar(1);
        } else if (count <= 5) {
            each(bubble);
            each(bar);
            each(crown);
            each(skull);
            each(sword);
            each(name);
        }
    }
}

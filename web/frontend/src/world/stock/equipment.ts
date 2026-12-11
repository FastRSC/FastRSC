// The inventory tab with the equipment tab (Client_Base orsc/mudclient.java drawUiTab1, :8135-8432, under
// S_WANT_EQUIPMENT_TAB): the inventory and the paper doll behind their toggle. Line numbers are mudclient.java's unless
// a comment names another file.
import type {StockAssets} from "./assets.ts";
import {drawItem, itemName} from "./items.ts";
import {AMOUNT_X, type Command, type GuiModel, type InvSlot} from "./model.ts";
import type {Frame} from "./screen.ts";
import {rgb, type Sprite, type Surface} from "./surface.ts";

/** The client's inventory size (m_cl, :497). */
const INVENTORY_SLOTS = 30;
/** S_PLAYER_SLOT_COUNT (orsc/Config.java:70). */
export const EQUIPMENT_SLOTS = 11;
/** Where each equipment slot is drawn in the paper doll (:87-88). */
export const SLOT_X = [98, 98, 98, 153, 43, 43, 98, 98, 43, 153, 153];
export const SLOT_Y = [5, 85, 125, 85, 85, 165, 165, 45, 45, 45, 165];
/** equipmentStatNames (:89). */
export const EQUIPMENT_STAT_NAMES = ["Armour", "WeaponAim", "WeaponPower", "Magic", "Prayer"];
/** clearBox and selectedBox (:334-335). */
const CLEAR_BOX = rgb(181, 181, 181);
const SELECTED_BOX = rgb(220, 220, 220);

/** An empty equipment slot's sprite: EQUIPSLOT_HELM's onwards (EntityHandler.java:394-404, GUI:28 to GUI:38). */
export function equipSlotSprite(a: StockAssets, slot: number): Sprite {
    return a.gui(`GUI:${28 + slot}`);
}

/**
 * GraphicsController.drawSpriteClipping (:2501) with a colourTransform of opacity `opacity` and white
 * (plot_tran_scale_with_mask, :2774-2800), for a sprite drawn at its own box size, as every caller of the equipment tab
 * and the custom bank draws one. Over a pixel drawn translucent or not at all it keeps its coverage, as the surface does.
 * `dummy` is the call's last int, which picks the rows an interlaced surface draws (Surface.skipsRow).
 */
export function drawSpriteTransform(
    s: Surface,
    sprite: Sprite,
    x: number,
    y: number,
    colorMask: number,
    blueMask: number,
    opacity: number,
    dummy = 1,
): void {
    if (colorMask === 0) colorMask = 0xffffff;
    if (blueMask === 0) blueMask = 0xffffff;
    if (sprite.requiresShift) {
        x += sprite.xShift;
        y += sprite.yShift;
    }
    let rows = sprite.height;
    let src = 0;
    if (y < s.clipTop) {
        rows -= s.clipTop - y;
        src += (s.clipTop - y) * sprite.width;
        y = s.clipTop;
    }
    if (y + rows >= s.clipBottom) rows -= 1 + y + rows - s.clipBottom;
    let first = x;
    let count = sprite.width;
    let skip = 0;
    if (first < s.clipLeft) {
        skip = s.clipLeft - first;
        count -= skip;
        first = s.clipLeft;
    }
    if (first + count >= s.clipRight) count -= count + first - s.clipRight;
    const inverse = 256 - opacity;
    for (let r = 0; r < rows; r++) {
        if (s.skipsRow(y + r, y, dummy)) continue;
        const row = src + r * sprite.width + skip;
        for (let c = 0; c < count; c++) {
            const v = sprite.pixels[row + c];
            if (v === 0) continue;
            let red = (v >> 16) & 255;
            let green = (v >> 8) & 255;
            let blue = v & 255;
            if (red === green && green === blue) {
                red = (((colorMask >> 16) & 255) * red) >> 8;
                green = (((colorMask >> 8) & 255) * green) >> 8;
                blue = ((colorMask & 255) * blue) >> 8;
            } else if (blueMask !== 0xffffff && red === green && blue !== red) {
                const shifter = red * blue;
                red = (((blueMask >> 16) & 255) * shifter) >> 16;
                green = (((blueMask >> 8) & 255) * shifter) >> 16;
                blue = ((blueMask & 255) * shifter) >> 16;
            }
            red = (red * 255) >> 8;
            green = (green * 255) >> 8;
            blue = (blue * 255) >> 8;
            const i = (y + r) * s.width + first + c;
            const cover = s.cover[i];
            const p = s.pixels[i];
            if (cover === 256) {
                s.pixels[i] = rgb(
                    (red * opacity + ((p >> 16) & 255) * inverse) >> 8,
                    (green * opacity + ((p >> 8) & 255) * inverse) >> 8,
                    (blue * opacity + (p & 255) * inverse) >> 8,
                );
            } else if (cover === 0) {
                s.pixels[i] = rgb(red, green, blue);
                s.cover[i] = opacity;
            } else {
                const under = (cover * inverse) >> 8;
                const total = opacity + under;
                const mix = (n: number, o: number): number => Math.round((n * opacity + o * under) / total);
                s.pixels[i] = rgb(mix(red, (p >> 16) & 255), mix(green, (p >> 8) & 255), mix(blue, p & 255));
                s.cover[i] = total;
            }
        }
    }
}

/** The inventory grid (:8158-8207): 5 by 6 slots of 49 by 34, a wielded item's slot red without the equipment tab. */
export function drawInventoryGrid(s: Surface, a: StockAssets, model: GuiModel, left: number, top: number): void {
    const inv = model.inventory;
    for (let i = 0; i < INVENTORY_SLOTS; i++) {
        const x = left + (i % 5) * 49;
        const y = Math.trunc(i / 5) * 34 + top;
        const slot = inv[i] as InvSlot | undefined;
        if (!model.flags.equipmentTab && slot?.wielded === true) s.drawBoxAlpha(x, y, 49, 34, 0xff0000, 128);
        else s.drawBoxAlpha(x, y, 49, 34, CLEAR_BOX, 128);
        if (slot !== undefined) drawItem(s, a, model, slot.id, slot.noted, x, y, slot.amount, 0xffff00);
    }
    for (let i = 1; i <= 4; i++) s.drawLineVert(left + i * 49, top, 0, (INVENTORY_SLOTS / 5) * 34);
    for (let i = 1; i <= INVENTORY_SLOTS / 5 - 1; i++) s.drawLineHoriz(left, top + i * 34, 245, 0);
}

/** The inventory slot under the pointer at `x`, `y` in a surface `width` wide, or -1 (:8209-8213). */
export function inventorySlotAt(model: GuiModel, width: number, x: number, y: number, top: number): number {
    const mx = 248 + (x - width);
    const my = y - top;
    if (mx < 0 || my < 0 || mx >= 248 || my >= (INVENTORY_SLOTS / 5) * 34) return -1;
    const index = Math.trunc(my / 34) * 5 + Math.trunc(mx / 49);
    return index < model.inventory.length ? index : -1;
}

/** Low and high level alchemy, which nature rune protection keeps off the nature runes (:8228). */
const ALCHEMY = new Set([10, 28]);

/**
 * The right-click entries of inventory slot `index`, as drawUiTab1 adds them (:8221-8285): with an item or a spell
 * chosen, its use or cast on this one. `android` for the Android client's, which is never authenticSettings.
 */
export function inventoryMenu(
    model: GuiModel,
    index: number,
    add: (label: string, actor: string, priority: number, command: Command) => void,
    android = false,
): void {
    const slot = model.inventory[index];
    const info = model.item(slot.id);
    const actor = "@lre@" + itemName(info, false, true);
    const actorNoted = "@lre@" + itemName(info, slot.noted, model.flags.certAsNotes);
    const t = model.targeting ?? null;
    if (t?.kind === "spell") {
        // Curse and enfeeble on talismans, where the realm has runecraft (:8224-8226).
        if (t.type === 3 || (model.flags.runecraft && (t.spell === 9 || t.spell === 44))) {
            // Nature rune protection, off where the settings are the authentic ones; on until the options say (:8227-8230,
            // Config.java:47).
            const guarded =
                !(model.flags.authenticSettings && !android) && model.settings?.natureRuneProtection !== false;
            if (guarded && ALCHEMY.has(t.spell) && info?.name === "Nature-Rune") return;
            add(`Cast ${t.name} on`, actor, 600, {kind: "cast_item", spell: t.spell, slot: index});
        }
        return;
    }
    if (t?.kind === "item") {
        add(`Use ${t.name} with`, actorNoted, 610, {kind: "use_on_item", slot: t.index, target: index});
        return;
    }
    if (slot.wielded && !model.flags.equipmentTab) {
        add("Remove", actor, 620, {kind: "inv_unequip", slot: index});
    } else if (info?.wearable === true && !slot.noted) {
        add(info.wield ? "Wield" : "Wear", actor, 630, {kind: "inv_equip", slot: index});
    }
    if (info?.command != null && !slot.noted) {
        const commands = info.command.split(",");
        for (let p = commands.length - 1; p >= 0; p--) {
            add(commands[p], actor, 640, {kind: "inv_command", slot: index, command: p});
        }
        if (model.flags.dropX && commands[0].toLowerCase() === "bury") {
            add("Bury All", actor, 641, {kind: "inv_command_all", slot: index});
        }
    }
    add("Use", actorNoted, 650, {kind: "inv_use", slot: index});
    add("Drop", actorNoted, 660, {kind: "inv_drop", slot: index});
    if (model.flags.dropX) {
        add("Drop X", actorNoted, 661, {kind: "inv_drop_x", slot: index, amount: AMOUNT_X});
        add("Drop All", actorNoted, 662, {kind: "inv_drop_all", slot: index});
    }
    add("Examine", actorNoted, 3600, {kind: "inv_examine", id: slot.id, noted: slot.noted});
}

/**
 * Whether the pointer at `x`, `y` has left the inventory panel's box, which closes it (handleTabUIClick, :14188-14201):
 * left of `width − 248`, or below 36 + 6 × 34, or with the equipment tab below 90 + 6 × 34, whichever tab is shown.
 */
export function inventoryTabCloses(width: number, x: number, y: number, equipmentTab: boolean): boolean {
    const bottom = (equipmentTab ? 90 : 36) + (INVENTORY_SLOTS / 5) * 34;
    return x < width - 248 || bottom < y;
}

/** The inventory panel with the equipment tab, and which of its two tabs is shown (tabEquipmentIndex, :513). */
export class EquipmentInventory {
    /** 0 the inventory, 1 the equipment. */
    tabEquipmentIndex = 0;
    /** Driven by touch: the Android client's menus. */
    android = false;

    draw(f: Frame): void {
        const {s, a, model} = f;
        const left = s.width - 248;
        let top = 36;
        s.drawSprite(a.gui("GUI:1"), left, 3);
        if (this.tabEquipmentIndex === 0) {
            drawInventoryGrid(s, a, model, left, top);
            const index = inventorySlotAt(model, s.width, f.pointer.x, f.pointer.y, top);
            if (index !== -1) inventoryMenu(model, index, (l, actor, p, c) => f.menu(l, actor, p, c), this.android);
        } else {
            this.drawEquipment(f, left, top);
        }
        top += 228;
        s.drawBoxAlpha(left, top - 24, 122, 24, this.tabEquipmentIndex === 1 ? SELECTED_BOX : CLEAR_BOX, 128);
        s.drawBoxAlpha(left + 122, top - 24, 123, 24, this.tabEquipmentIndex === 0 ? SELECTED_BOX : CLEAR_BOX, 128);
        s.drawStringCentered("Equipment", left + 60, top - 7, 0, 4);
        s.drawStringCentered("Inventory", left + 183, top - 7, 0, 4);
        s.drawLineHoriz(left, top - 24, 245, 0);
        s.drawLineVert(left + 122, top - 24, 0, 24);
        const {x: mx, y: my} = f.pointer;
        if (f.click === 1 && mx >= left && my <= top && my >= top - 24 && mx <= left + 245) {
            if (this.tabEquipmentIndex === 0 && mx < left + 122) this.tabEquipmentIndex = 1;
            else if (this.tabEquipmentIndex === 1 && mx >= left + 122) this.tabEquipmentIndex = 0;
            f.click = 0;
        }
    }

    /** The paper doll (:8290-8395); the items-kept-on-death button is drawn as on a realm with it, Kimchi. */
    private drawEquipment(f: Frame, left: number, top: number): void {
        const {s, a, model} = f;
        s.drawBoxAlpha(left, top, 245, 204, CLEAR_BOX, 128);
        s.drawBoxAlpha(left, top + 228, 245, 45, CLEAR_BOX, 128);
        drawSpriteTransform(s, a.gui("GUI:43"), left + 10, top + 10, 0, 0, 0x80);
        for (let i = 0; i < EQUIPMENT_SLOTS; i++) {
            const x = left + SLOT_X[i];
            const y = top + SLOT_Y[i];
            const held = model.equipment.get(i);
            if (held === undefined) {
                drawSpriteTransform(s, equipSlotSprite(a, i), x, y, 0, 0, 0x80);
                continue;
            }
            drawSpriteTransform(s, a.gui("GUI:39"), x, y, 0, 0, 0xc0);
            const art = a.item(held.id);
            if (art !== null) {
                s.drawSpriteClipping(
                    art.sprite,
                    x,
                    y,
                    art.sprite.boxWidth,
                    art.sprite.boxHeight,
                    art.mask,
                    art.blueMask,
                );
            }
            if (model.item(held.id)?.stackable === true) s.drawString(String(held.amount), x + 2, y + 11, 0xffff00, 1);
        }
        const stats = model.equipmentStats ?? [0, 0, 0, 0, 0];
        for (let k = 0; k < 3; k++) {
            s.drawString(`${EQUIPMENT_STAT_NAMES[k]}:@yel@${stats[k]}`, left + 42, top + 243 + k * 13, 0xffffff, 1);
            if (k < 2) {
                const line = `${EQUIPMENT_STAT_NAMES[k + 3]}:@yel@${stats[k + 3]}`;
                s.drawString(line, 244 / 2 + left + 35, top + 243 + k * 13, 0xffffff, 1);
            }
            s.drawLineHoriz(left, top + 228, 245, 0);
        }
        const {x: mx, y: my} = f.pointer;
        if ((f.click !== 1 && f.click !== 2) || my <= top) return;
        for (let j = 0; j < EQUIPMENT_SLOTS; j++) {
            const x = left + SLOT_X[j];
            const y = top + SLOT_Y[j];
            if (mx < x || mx >= x + 48 || my < y || my >= y + 32) continue;
            const held = model.equipment.get(j);
            if (held === undefined) continue;
            if (f.click === 1) {
                f.host.command({kind: "equipment_remove", slot: j});
                f.click = 0;
                return;
            }
            // The entries in the client's order (:8360-8376), their priorities MenuItemAction's.
            const info = model.item(held.id);
            const actor = "@lre@" + (info?.name ?? "");
            f.menu("Remove", actor, 619, {kind: "equipment_remove", slot: j});
            const commands = info?.command?.split(",") ?? [];
            commands.forEach((label, p) => {
                f.menu(label, actor, 642, {kind: "equipment_command", slot: j, command: p});
            });
            f.menu("Use", actor, 651, {kind: "equipment_use", slot: j});
            f.menu("Drop", actor, 663, {kind: "equipment_drop", slot: j});
            f.menu("Examine", actor, 3600, {kind: "inv_examine", id: held.id, noted: false});
            return;
        }
    }
}

// The stock shop screen (drawDialogShop, Client_Base orsc/mudclient.java:3841-4142), and what §13.5 of
// docs/2026-12-09-map-client.md adds in a strip flush under its frame: the pointed-at item's buy price for 1, 5 and 10
// and the count held. Line numbers are mudclient.java's unless a comment names another file.
import {drawItemPicture, itemName} from "./items.ts";
import {AMOUNT_X, inventoryCount, type GuiModel, type Shop} from "./model.ts";
import type {Frame} from "./screen.ts";
import type {Surface} from "./surface.ts";

const WIDTH = 408;
const HEIGHT = 246;
const BACKGROUND = 0x989898;
const SLOTS = 40;
/** The strip under the frame for the additions. */
const EXTRA = 16;
/** The quantities the additions price. */
const AMOUNTS = [1, 5, 10];

/** A shop slot as the client holds it: shopCategoryID, shopItemCount, shopItemPrice and shopItemNoted. */
export interface ShopSlot {
    /** -1 for an empty slot. */
    id: number;
    amount: number;
    /** The stock the shop holds at rest, against which its prices move. */
    base: number;
    noted: boolean;
}

/**
 * GenUtil.computeItemCost (orsc/util/GenUtil.java:153): what `amount` of an item cost from a shop holding `stock` of
 * the `base` it holds at rest, one unit at a time, the stock moving by one with each. Integers wrap as Java's do.
 */
export function shopPrice(
    basePrice: number,
    base: number,
    modifier: number,
    buying: boolean,
    amount: number,
    stock: number,
    sensitivity: number,
): number {
    let cost = 0;
    for (let k = 0; k < amount; k++) {
        let offset = Math.imul(sensitivity, base + (buying ? k : -k) - stock);
        if (offset < -100) offset = -100;
        else if (offset > 100) offset = 100;
        let scaling = modifier + offset;
        if (scaling < 10) scaling = 10;
        cost = (cost + Math.trunc(Math.imul(basePrice, scaling) / 100)) | 0;
    }
    return cost;
}

/**
 * The shop's sensitivity to its stock. A family whose packet does not carry it sends its stock's offset alone, which
 * the client prices one to one (rsc-c src/ui/shop.c:36-45).
 */
function sensitivityOf(shop: Shop): number {
    return shop.sensitivity ?? 1;
}

/** getInventoryCount(id, isNote) (:11673): `noted` null counts both. */
function heldCount(model: GuiModel, id: number, noted: boolean | null): number {
    if (noted === null) return inventoryCount(model, id);
    let count = 0;
    for (const slot of model.inventory) {
        if (slot.id !== id || slot.noted !== noted) continue;
        count += model.item(id)?.stackable === true || slot.noted ? slot.amount : 1;
    }
    return count;
}

/**
 * The 40 slots as PacketHandler.showShopDialog fills them (orsc/PacketHandler.java:2500-2557): the shop's items, then
 * from the last slot back the inventory's items a general store has none of, and in any shop the notes of its items.
 */
export function shopSlots(model: GuiModel, shop: Shop): ShopSlot[] {
    const slots: ShopSlot[] = [];
    for (let i = 0; i < SLOTS; i++) slots.push({id: -1, amount: 0, base: 0, noted: false});
    const count = Math.min(shop.items.length, SLOTS);
    for (let i = 0; i < count; i++) {
        const item = shop.items[i];
        slots[i] = {id: item.id, amount: item.amount, base: item.base, noted: false};
    }
    let last = SLOTS - 1;
    for (const inv of model.inventory) {
        if (count > last) break;
        if (!(shop.general || (inv.noted && slots.some((s) => s.id === inv.id)))) continue;
        const found = slots.some((s) => s.id === inv.id && s.noted === inv.noted);
        if (inv.id === 10) continue;
        if (!found) {
            slots[last] = {id: inv.id & 32767, amount: 0, base: 0, noted: inv.noted};
            last--;
        }
    }
    return slots;
}

/** getShopItemCount (:4127): with bank notes, the stock of every slot of the item. */
function stockOf(model: GuiModel, slots: ShopSlot[], index: number): number {
    if (!model.flags.bankNotes) return slots[index].amount;
    let count = 0;
    for (const s of slots) if (s.id === slots[index].id) count += s.amount;
    return count;
}

/** The screen's top left: the client centres its 408 by 246 in its screen (:3941-3942). */
export function shopOrigin(s: Surface): {x: number; y: number} {
    return {x: Math.trunc((s.width - WIDTH) / 2), y: Math.trunc((s.height - HEIGHT) / 2)};
}

/** The shop screen, with what the client keeps between frames. */
export class ShopScreen {
    /** shopSelectedItemIndex and shopSelectedItemType. */
    selected = -1;
    selectedType = -2;
    private slots: ShopSlot[] = [];
    private filledFrom: Shop["items"] | null = null;

    /** One frame of drawDialogShop. */
    draw(f: Frame): void {
        const shop = f.model.shop;
        if (shop === null) {
            this.filledFrom = null;
            return;
        }
        if (this.filledFrom !== shop.items) {
            // The client fills its slots as each shop packet arrives, so it is done once for each list of items.
            this.filledFrom = shop.items;
            this.slots = shopSlots(f.model, shop);
            if (this.selected >= 0 && this.selected < SLOTS && this.selectedType !== this.slots[this.selected].id) {
                this.selected = -1;
                this.selectedType = -2;
            }
        }
        const {s, model} = f;
        const slots = this.slots;
        const {x: mouseX, y: mouseY} = f.pointer;
        const {x: xr, y: yr} = shopOrigin(s);

        if (f.click !== 0) {
            f.click = 0;
            const mlx = mouseX - xr;
            const mly = mouseY - yr;
            // The additions' strip is outside the client's frame, where a click closes the shop; on it a click does
            // nothing.
            const onStrip = mlx >= 0 && mlx < WIDTH && mly >= HEIGHT && mly < HEIGHT + EXTRA;
            if (!onStrip) {
                if (mlx < 0 || mly < 12 || mlx >= WIDTH || mly >= HEIGHT) {
                    f.host.command({kind: "shop_close"});
                    return;
                }
                this.clickSlots(f, mlx, mly);
            }
        }

        s.drawBox(xr, yr, 408, 12, 192);
        s.drawBoxAlpha(xr, 12 + yr, 408, 17, BACKGROUND, 160);
        s.drawBoxAlpha(xr, yr + 29, 8, 170, BACKGROUND, 160);
        s.drawBoxAlpha(xr + 399, 29 + yr, 9, 170, BACKGROUND, 160);
        s.drawBoxAlpha(xr, 199 + yr, 408, 47, BACKGROUND, 160);
        s.drawString("Buying and selling items", xr + 1, yr + 10, 0xffffff, 1);
        const close = mouseX > 320 + xr && yr <= mouseY && mouseX < xr + 408 && mouseY < yr + 12;
        drawStringRight(s, "Close window", xr + 406, yr + 10, close ? 0xff0000 : 0xffffff, 1);
        s.drawString("Shops stock in green", 2 + xr, 24 + yr, 0x00ff00, 1);
        s.drawString("Number you own in blue", xr + 135, yr + 24, 0x00ffff, 1);
        s.drawString(`Your money: ${heldCount(model, 10, null)}gp`, 280 + xr, 24 + yr, 0xffff00, 1);

        let hovered = -1;
        let slot = 0;
        for (let row = 0; row < 5; row++) {
            for (let column = 0; column < 8; column++, slot++) {
                const sx = column * 49 + 7 + xr;
                const sy = yr + 28 + row * 34;
                s.drawBoxAlpha(sx, sy, 49, 34, this.selected === slot ? 0xff0000 : 0xd0d0d0, 160);
                s.drawBoxBorder(sx, 50, sy, 35, 0);
                const item = slots[slot];
                if (item.id === -1) continue;
                const held = heldCount(model, item.id, item.noted);
                const asNote = model.flags.bankNotes && held > 0 && item.noted;
                drawItemPicture(s, f.a, model, item.id, asNote, sx, sy);
                s.drawString(String(item.amount), 1 + sx, 10 + sy, 0x00ff00, 1);
                drawStringRight(s, String(held), 47 + sx, 10 + sy, 0x00ffff, 1);
                if (mouseX > sx && mouseX < sx + 49 && mouseY > sy && mouseY < sy + 34) hovered = slot;
            }
        }

        s.drawLineHoriz(5 + xr, yr + 222, 398, 0);
        const selectedId = this.selected === -1 ? -1 : slots[this.selected].id;
        if (this.selected === -1) {
            s.drawStringCentered("Select an object to buy or sell", 204 + xr, 214 + yr, 0xffff00, 3);
        } else if (selectedId !== -1) {
            this.drawRows(f, xr, yr);
        }

        s.drawBoxAlpha(xr, yr + HEIGHT, WIDTH, EXTRA, BACKGROUND, 160);
        const pointed = hovered !== -1 ? hovered : selectedId !== -1 ? this.selected : -1;
        if (pointed !== -1) this.drawAdditions(f, shop, pointed, xr, yr + HEIGHT + 12);
    }

    /** The click on the frame (:3855-3933): a slot selects; the rows' buttons buy and sell. */
    private clickSlots(f: Frame, mlx: number, mly: number): void {
        const slots = this.slots;
        let slot = 0;
        for (let row = 0; row < 5; row++) {
            for (let column = 0; column < 8; column++, slot++) {
                const sx = column * 49 + 7;
                const sy = row * 34 + 28;
                if (mlx > sx && 49 + sx > mlx && mly > sy && sy + 34 > mly && slots[slot].id !== -1) {
                    this.selected = slot;
                    this.selectedType = slots[slot].id;
                }
            }
        }
        if (this.selected < 0) return;
        const id = slots[this.selected].id;
        if (id === -1) return;
        const count = slots[this.selected].amount;
        if (count > 0 && mly >= 204 && mly <= 215) {
            const amount = buttonAt(mlx);
            if (amount !== 0) f.host.command({kind: "shop_buy", id, amount});
        }
        if (heldCount(f.model, id, null) > 0 && mly >= 229 && mly <= 240) {
            const amount = buttonAt(mlx);
            if (amount !== 0) f.host.command({kind: "shop_sell", id, amount});
        }
    }

    /** The buy and sell rows of the selected item (:4011-4120). */
    private drawRows(f: Frame, xr: number, yr: number): void {
        const {s, model} = f;
        const shop = f.model.shop;
        if (shop === null) return;
        const item = this.slots[this.selected];
        const info = model.item(item.id);
        const basePrice = info?.basePrice ?? 0;
        const sensitivity = sensitivityOf(shop);
        const {x: mouseX, y: mouseY} = f.pointer;
        const count = stockOf(model, this.slots, this.selected);
        const button = (label: string, x0: number, x1: number, tx: number, y: number, inRow: boolean): void => {
            const over = inRow && mouseX > xr + x0 && mouseX < xr + x1;
            s.drawString(label, xr + tx, y, over ? 0xff0000 : 0xffffff, 3);
        };
        if (count <= 0) {
            s.drawStringCentered("This item is not currently available to buy", 204 + xr, 214 + yr, 0xffff00, 3);
        } else {
            const cost = shopPrice(basePrice, item.base, shop.buyModifier, true, 1, count, sensitivity);
            s.drawString(`${info?.name ?? ""}: buy for ${cost}gp each`, 2 + xr, yr + 214, 0xffff00, 1);
            const inRow = 204 + yr <= mouseY && yr + 215 >= mouseY;
            s.drawString("Buy:", xr + 285, 214 + yr, 0xffffff, 3);
            button("1", 318, 330, 320, 214 + yr, inRow);
            if (count >= 5) button("5", 333, 345, 335, 214 + yr, inRow);
            if (count >= 10) button("10", 348, 365, 350, 214 + yr, inRow);
            if (count >= 50) button("50", 368, 385, 370, 214 + yr, inRow);
            button("X", 388, 400, 390, 214 + yr, inRow);
        }
        const held = heldCount(model, item.id, null);
        if (held <= 0) {
            s.drawStringCentered("You do not have any of this item to sell", xr + 204, 239 + yr, 0xffff00, 3);
        } else {
            const cost = shopPrice(basePrice, item.base, shop.sellModifier, false, 1, count, sensitivity);
            const name = itemName(info, item.noted, model.flags.certAsNotes);
            s.drawString(`${name}: sell for ${cost}gp each`, 2 + xr, yr + 239, 0xffff00, 1);
            const inRow = mouseY >= yr + 229 && yr + 240 >= mouseY;
            s.drawString("Sell:", xr + 285, yr + 239, 0xffffff, 3);
            button("1", 318, 330, 320, 239 + yr, inRow);
            if (held >= 5) button("5", 333, 345, 335, 239 + yr, inRow);
            if (held >= 10) button("10", 348, 365, 350, 239 + yr, inRow);
            if (held >= 50) button("50", 368, 385, 370, 239 + yr, inRow);
            button("X", 388, 400, 390, 239 + yr, inRow);
        }
    }

    /**
     * The additions for slot `index`: its name and the count held, in the blue of the shop's "Number you own", and the
     * buy price for each of 1, 5 and 10 the client offers a button for, as the server sums it unit by unit.
     */
    private drawAdditions(f: Frame, shop: Shop, index: number, xr: number, y: number): void {
        const {s, model, host} = f;
        const item = this.slots[index];
        const info = model.item(item.id);
        const name = itemName(info, item.noted, model.flags.certAsNotes);
        s.drawString(`${name}: @cya@${host.num(inventoryCount(model, item.id))}`, xr + 2, y, 0xffffff, 1);
        const count = stockOf(model, this.slots, index);
        const prices: string[] = [];
        for (const n of AMOUNTS) {
            if (count < n) break;
            const cost = shopPrice(
                info?.basePrice ?? 0,
                item.base,
                shop.buyModifier,
                true,
                n,
                count,
                sensitivityOf(shop),
            );
            prices.push(`${n}: @yel@${host.num(cost)}gp`);
        }
        if (prices.length > 0) drawStringRight(s, `Buy ${prices.join("@whi@ ")}`, xr + 406, y, 0xffffff, 1);
    }
}

/** The quantity of the row's button under `mlx` (:3876-3893, :3922); AMOUNT_X for "X"; 0 for none. */
function buttonAt(mlx: number): number {
    if (mlx > 318 && mlx < 330) return 1;
    if (mlx > 333 && mlx < 345) return 5;
    if (mlx > 348 && mlx < 365) return 10;
    if (mlx > 368 && mlx < 385) return 50;
    if (mlx > 388 && mlx < 400) return AMOUNT_X;
    return 0;
}

/** GraphicsController.b (orsc/graphics/two/GraphicsController.java:1233, :724): a string ending at `x`. */
function drawStringRight(s: Surface, str: string, x: number, y: number, colour: number, font: number): void {
    s.drawString(str, x - s.stringWidth(font, str), y, colour, font);
}

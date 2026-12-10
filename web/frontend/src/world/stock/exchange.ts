// The stock trade and duel screens: drawDialogTrade, drawTradeConfirmDialog, drawDialogDuel and drawDialogDuelConfirm
// (Client_Base orsc/mudclient.java at 273e630b6, whose line numbers these are unless a comment names another file), and
// what §13.5 of docs/2026-12-09-map-client.md adds: each offer's value under its grid, and beside "Your Offer" the
// inventory's free slots after the exchange.
import type {StockAssets} from "./assets.ts";
import {drawItem, itemName} from "./items.ts";
import {AMOUNT_X, type Command, type Exchange, type GuiModel, type Offer} from "./model.ts";
import type {Frame} from "./screen.ts";
import {rgb, type Surface} from "./surface.ts";

/** The client's inventory size (m_cl, :497). */
const INVENTORY_SLOTS = 30;
const FRAME = 0x989898;
const SLOT = 0xd0d0d0;
const ALPHA = 160;
/** clearBox and selectedBox (:334-335). */
const CLEAR_BOX = rgb(181, 181, 181);
const SELECTED_BOX = rgb(220, 220, 220);
/** The menus' actions' priorities (orsc/enumerations/MenuItemAction.java:57-60); each menu holds one kind. */
const TRADE_OFFER = 1;
const TRADE_REMOVE = 2;
const DUEL_STAKE = 3;
const DUEL_REMOVE = 4;

/**
 * The dialogs' top left: the client draws them at 22, 36 of its 512 by 346 screen (:4391-4392), here centred on the
 * surface.
 */
export function exchangeOrigin(s: Surface): {x: number; y: number} {
    return {x: Math.trunc(s.width / 2) - 256 + 22, y: Math.trunc(s.height / 2) - 173 + 36};
}

/** An offer's value: each item's base price times its amount. */
export function offerValue(model: GuiModel, offers: readonly Offer[]): number {
    let total = 0;
    for (const o of offers) total += (model.item(o.id)?.basePrice ?? 0) * o.amount;
    return total;
}

/**
 * The inventory's free slots once `give` has left it and `take` has come in: a stack (stackable or noted) is one slot,
 * kept while some of it stays and shared by a stack of the same item coming in; any other item is a slot each.
 */
export function freeSlotsAfter(model: GuiModel, give: readonly Offer[], take: readonly Offer[]): number {
    const stacked = (id: number, noted: boolean): boolean => noted || model.item(id)?.stackable === true;
    const key = (id: number, noted: boolean): string => `${id}:${noted}`;
    const given = new Map<string, number>();
    for (const o of give) given.set(key(o.id, o.noted), (given.get(key(o.id, o.noted)) ?? 0) + o.amount);
    const stacks = new Set<string>();
    let used = 0;
    for (const slot of model.inventory) {
        const k = key(slot.id, slot.noted);
        const left = given.get(k) ?? 0;
        if (stacked(slot.id, slot.noted)) {
            if (slot.amount > left) {
                used++;
                stacks.add(k);
            }
        } else if (left > 0) {
            given.set(k, left - 1);
        } else {
            used++;
        }
    }
    for (const o of take) {
        const k = key(o.id, o.noted);
        if (!stacked(o.id, o.noted)) {
            used += o.amount;
        } else if (!stacks.has(k)) {
            used++;
            stacks.add(k);
        }
    }
    return INVENTORY_SLOTS - used;
}

/** StringUtil.formatItemCount (orsc/util/StringUtil.java:93), as the confirm screens show an amount. */
export function formatItemCount(count: number): string {
    let str = String(count);
    for (let i = str.length - 3; i > 0; i -= 3) str = `${str.substring(0, i)},${str.substring(i)}`;
    if (str.length > 8) return `@gre@${str.substring(0, str.length - 8)} million @whi@(${str})`;
    if (str.length > 4) return `@cya@${str.substring(0, str.length - 4)}K @whi@(${str})`;
    return str;
}

/** The first of `list`'s entries of an item, and how many of it the list holds there (:4336-4349). */
function firstOf(model: GuiModel, list: readonly Offer[], id: number, noted: boolean): {first: number; count: number} {
    let first = -1;
    let count = 0;
    for (let i = 0; i < list.length; i++) {
        if (list[i].id !== id || list[i].noted !== noted) continue;
        if (first < 0) first = i;
        if (model.item(id)?.stackable === true || list[i].noted) {
            count = list[i].amount;
            break;
        }
        count++;
    }
    return {first, count};
}

/**
 * A right click's menu on an item (:4214-4236, :4259-4282, :3205-3226, :3251-3274). A chosen entry acts on the list's
 * first entry of the item, "All" on what the list holds of it then (:4326-4386).
 */
function itemMenu(
    f: Frame,
    list: readonly Offer[],
    index: number,
    verb: string,
    priority: number,
    command: (index: number, amount: number) => Command,
): void {
    const {id, noted} = list[index];
    const actor = "@lre@" + itemName(f.model.item(id), noted, f.model.flags.certAsNotes);
    const {first, count} = firstOf(f.model, list, id, noted);
    const entries: [string, number][] = [
        ["1", 1],
        ["5", 5],
        ["10", 10],
        ["All", count],
        ["X", AMOUNT_X],
    ];
    for (const [label, amount] of entries) f.menu(`${verb} ${label}`, actor, priority, command(first, amount));
}

/** The worn items in slot order, as getEquipmentItems lists them (:18339-18357). */
function wornItems(model: GuiModel): {id: number; amount: number}[] {
    const slots = [...model.equipment.keys()].sort((p, q) => p - q);
    return slots.map((slot) => model.equipment.get(slot)).filter((i) => i !== undefined);
}

/**
 * What the equipment grid's "Stake" sends (:3014-3071): the client finds the item's first unnoted copy in the
 * inventory, and stakes the worn item at that inventory index (duelStakeItem, :11405-11411), which sends nothing
 * where no copy is held or the index is past the worn items.
 */
function equipmentStake(model: GuiModel, id: number): Command | null {
    const index = model.inventory.findIndex((i) => i.id === id && !i.noted);
    if (index < 0 || index >= model.equipment.size) return null;
    return {kind: "duel_offer_equipment", index, amount: 1};
}

/** The item under the pointer's line at the foot of the offer screens (:4528-4533), its description the client's. */
function describe(a: StockAssets, model: GuiModel, o: Offer): string {
    const name = itemName(model.item(o.id), o.noted, model.flags.certAsNotes);
    // ItemDef.asNote's descriptions (com/openrsc/client/entityhandling/defs/ItemDef.java:90-94).
    let description = a.description(o.id);
    if (o.noted) {
        description = model.flags.certAsNotes
            ? "Swap this note at any bank for the equivalent item."
            : "Each certificate exchangable at any bank for the equivalent item";
    }
    return `${name}: @whi@${description}`;
}

/** An offer's items in a grid of 4 columns from `x`, `y`; answers the line naming the item under the pointer. */
function drawOffer(f: Frame, offers: readonly Offer[], x: number, y: number): string | null {
    let hovered: string | null = null;
    const {x: mx, y: my} = f.pointer;
    for (let i = 0; i < offers.length; i++) {
        const o = offers[i];
        const sx = x + (i % 4) * 49;
        const sy = y + Math.trunc(i / 4) * 34;
        drawItem(f.s, f.a, f.model, o.id, o.noted, sx, sy, o.amount, 0xffff00);
        if (sx < mx && mx < sx + 48 && sy < my && my < sy + 32) hovered = describe(f.a, f.model, o);
    }
    return hovered;
}

/** The inventory in the right-hand grid (:4451-4488). */
function drawInventory(f: Frame, xr: number, yr: number): void {
    f.model.inventory.forEach((slot, i) => {
        const x = xr + 217 + (i % 5) * 49;
        const y = yr + 31 + Math.trunc(i / 5) * 34;
        drawItem(f.s, f.a, f.model, slot.id, slot.noted, x, y, slot.amount, 0xffff00);
    });
}

/** A number we add, yellow in font 1, its right edge at `right`. */
function drawAdded(f: Frame, text: string, right: number, y: number): void {
    f.s.drawString(text, right - f.s.stringWidth(1, text), y, 0xffffff, 1);
}

/** The accept and decline buttons and the accepts' lines of the offer screens (:4436-4449). */
function drawButtons(f: Frame, e: Exchange, xr: number, yr: number): void {
    const s = f.s;
    if (!e.accepted) s.drawSprite(f.a.gui("GUI:22"), xr + 217, yr + 238);
    s.drawSprite(f.a.gui("GUI:23"), xr + 394, yr + 238);
    if (e.otherAccepted) {
        s.drawStringCentered("Other player", xr + 341, yr + 246, 0xffffff, 1);
        s.drawStringCentered("has accepted", xr + 341, yr + 256, 0xffffff, 1);
    }
    if (e.accepted) {
        s.drawStringCentered("Waiting for", xr + 252, yr + 246, 0xffffff, 1);
        s.drawStringCentered("other player", xr + 252, yr + 256, 0xffffff, 1);
    }
}

/** A confirm screen's list of one side's items (:7271-7284). */
function drawConfirmList(f: Frame, offers: readonly Offer[] | null, x: number, yr: number): void {
    // A family not sent its own offer has no list for it.
    if (offers === null) return;
    offers.forEach((o, i) => {
        const info = f.model.item(o.id);
        let line = info?.name ?? "";
        if (info?.stackable === true || o.noted) {
            line += `${o.noted ? " (Noted)" : ""} x ${formatItemCount(o.amount)}`;
        }
        f.s.drawStringCentered(line, x, yr + 42 + i * 12, 0xffffff, 1);
    });
    if (offers.length === 0) f.s.drawStringCentered("Nothing!", x, yr + 42, 0xffffff, 1);
}

/** The trade screen, both stages. */
export class TradeScreen {
    /** One frame of the trade's open screen. */
    draw(f: Frame): void {
        const trade = f.model.trade;
        if (trade === null) return;
        if (trade.stage === "offer") this.offer(f, trade);
        else this.confirm(f, trade);
    }

    /** drawDialogTrade (:4143). */
    private offer(f: Frame, t: Exchange): void {
        const {s, model} = f;
        const {x: xr, y: yr} = exchangeOrigin(s);
        const mine = t.mine ?? [];
        const mx = f.pointer.x - xr;
        const my = f.pointer.y - yr;
        const send = (c: Command): void => f.host.command(c);
        if (f.click !== 0) {
            if (mx >= 0 && my >= 0 && mx < 468 && my < 262) {
                if (f.click === 1) {
                    if (mx > 216 && my > 30 && mx < 462 && my < 235) {
                        const slot = Math.trunc((my - 31) / 34) * 5 + Math.trunc((mx - 217) / 49);
                        if (slot < model.inventory.length) send({kind: "trade_offer", slot, amount: 1});
                    }
                    if (mx > 8 && my > 30 && mx < 205 && my < 133) {
                        const index = Math.trunc((my - 31) / 34) * 4 + Math.trunc((mx - 9) / 49);
                        if (index < mine.length) send({kind: "trade_remove", index, amount: 1});
                    }
                    if (mx >= 217 && my >= 238 && mx <= 286 && my <= 259) send({kind: "trade_accept"});
                    if (mx >= 394 && my >= 238 && mx < 463 && my < 259) {
                        send({kind: "trade_decline"});
                        f.click = 0;
                        return;
                    }
                    f.click = 0;
                } else if (f.click === 2) {
                    let menu = false;
                    if (mx > 216 && my > 30 && mx < 462 && my < 235) {
                        const slot = Math.trunc((my - 31) / 34) * 5 + Math.trunc((mx - 217) / 49);
                        if (slot < model.inventory.length) {
                            const inv = model.inventory.map((i) => ({id: i.id, amount: i.amount, noted: i.noted}));
                            itemMenu(f, inv, slot, "Offer", TRADE_OFFER, (i, amount) => ({
                                kind: "trade_offer",
                                slot: i,
                                amount,
                            }));
                            menu = true;
                        }
                    }
                    if (mx > 8 && my > 30 && mx < 205 && my < 133) {
                        const index = Math.trunc((mx - 9) / 49) + Math.trunc((my - 31) / 34) * 4;
                        if (index < mine.length) {
                            itemMenu(f, mine, index, "Remove", TRADE_REMOVE, (i, amount) => ({
                                kind: "trade_remove",
                                index: i,
                                amount,
                            }));
                            menu = true;
                        }
                    }
                    // The right click stays for the menu to open on (the client's own menuTrade, :4220).
                    if (!menu) f.click = 0;
                }
            } else {
                send({kind: "trade_decline"});
                f.click = 0;
                return;
            }
        }

        s.drawBox(xr, yr, 468, 12, 192);
        s.drawBoxAlpha(xr, yr + 12, 468, 18, FRAME, ALPHA);
        s.drawBoxAlpha(xr, yr + 30, 8, 248, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 205, yr + 30, 11, 248, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 462, yr + 30, 6, 248, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 133, 197, 22, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 258, 197, 20, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 216, yr + 235, 246, 43, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 30, 197, 103, SLOT, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 155, 197, 103, SLOT, ALPHA);
        s.drawBoxAlpha(xr + 216, yr + 30, 246, 205, SLOT, ALPHA);
        for (let i = 0; i < 4; i++) s.drawLineHoriz(xr + 8, yr + 30 + i * 34, 197, 0);
        for (let i = 0; i < 4; i++) s.drawLineHoriz(xr + 8, yr + 155 + i * 34, 197, 0);
        for (let i = 0; i < 7; i++) s.drawLineHoriz(xr + 216, yr + 30 + i * 34, 246, 0);
        for (let i = 0; i < 6; i++) {
            if (i < 5) s.drawLineVert(xr + 8 + i * 49, yr + 30, 0, 103);
            if (i < 5) s.drawLineVert(xr + 8 + i * 49, yr + 155, 0, 103);
            s.drawLineVert(xr + 216 + i * 49, yr + 30, 0, 205);
        }
        s.drawString(`Trading with: ${t.withName ?? ""}`, xr + 1, yr + 10, 0xffffff, 1);
        s.drawString("Your Offer", xr + 9, yr + 27, 0xffffff, 4);
        s.drawString("Opponent's Offer", xr + 9, yr + 152, 0xffffff, 4);
        s.drawString("Your Inventory", xr + 216, yr + 27, 0xffffff, 4);
        drawButtons(f, t, xr, yr);
        drawInventory(f, xr, yr);
        const hoveredMine = drawOffer(f, mine, xr + 9, yr + 31);
        const hovered = drawOffer(f, t.theirs, xr + 9, yr + 156) ?? hoveredMine;
        if (hovered !== null) s.drawString(hovered, xr + 8, yr + 273, 0xffff00, 1);

        // The additions: the values in the strips under the grids, the free slots beside "Your Offer".
        if (t.mine !== null) {
            drawAdded(f, `@yel@${f.host.num(offerValue(model, t.mine))}`, xr + 203, yr + 152);
            const free = freeSlotsAfter(model, t.mine, t.theirs);
            drawAdded(f, `Free slots: @yel@${f.host.num(free)}`, xr + 203, yr + 27);
        }
        if (hovered === null) drawAdded(f, `@yel@${f.host.num(offerValue(model, t.theirs))}`, xr + 203, yr + 273);
    }

    /** drawTradeConfirmDialog (:7254). */
    private confirm(f: Frame, t: Exchange): void {
        const s = f.s;
        const {x: xr, y: yr} = exchangeOrigin(s);
        const {x: mx, y: my} = f.pointer;
        s.drawBox(xr, yr, 468, 16, 192);
        s.drawBoxAlpha(xr, yr + 16, 468, 246, FRAME, ALPHA);
        s.drawStringCentered(`Please confirm your trade with @yel@${t.withName ?? ""}`, xr + 234, yr + 12, 0xffffff, 1);
        s.drawStringCentered("You are about to give:", xr + 117, yr + 30, 0xffff00, 1);
        drawConfirmList(f, t.mine, xr + 117, yr);
        s.drawStringCentered("In return you will receive:", xr + 351, yr + 30, 0xffff00, 1);
        drawConfirmList(f, t.theirs, xr + 351, yr);
        s.drawStringCentered("Are you sure you want to do this?", xr + 234, yr + 200, 0x00ffff, 4);
        s.drawStringCentered(
            "There is NO WAY to reverse a trade if you change your mind.",
            xr + 234,
            yr + 215,
            0xffffff,
            1,
        );
        s.drawStringCentered("Remember that not all players are trustworthy", xr + 234, yr + 230, 0xffffff, 1);
        if (t.accepted) {
            s.drawStringCentered("Waiting for other player...", xr + 234, yr + 250, 0xffff00, 1);
        } else {
            s.drawSprite(f.a.gui("GUI:22"), xr - 35 + 118, yr + 238);
            s.drawSprite(f.a.gui("GUI:23"), xr + 352 - 35, yr + 238);
        }
        if (f.click !== 1) return;
        f.click = 0;
        if (mx < xr || my < yr || mx > xr + 468 || my > yr + 262) f.host.command({kind: "trade_decline"});
        if (mx >= xr + 118 - 35 && mx <= xr + 118 + 70 && my >= yr + 238 && my <= yr + 238 + 21) {
            f.host.command({kind: "trade_confirm"});
        }
        if (mx >= xr + 352 - 35 && mx <= xr + 423 && my >= yr + 238 && my <= yr + 238 + 21) {
            f.host.command({kind: "trade_decline"});
        }
    }
}

/** The duel screen, both stages, with what the client keeps between frames. */
export class DuelScreen {
    /** stakeOfferEquipMode: the right-hand grid shows the equipment, with the equipment tab. */
    equipMode = false;

    /** One frame of the duel's open screen. */
    draw(f: Frame): void {
        const duel = f.model.duel;
        if (duel === null) return;
        if (duel.stage === "offer") this.offer(f, duel);
        else this.confirm(f, duel);
    }

    /** drawDialogDuel (:3011). */
    private offer(f: Frame, d: Exchange): void {
        const {s, model} = f;
        const {x: xr, y: yr} = exchangeOrigin(s);
        const mine = d.mine ?? [];
        const rules = d.rules ?? [false, false, false, false];
        const mx = f.pointer.x - xr;
        const my = f.pointer.y - yr;
        const send = (c: Command): void => f.host.command(c);
        const left = f.click === 1;
        // A click of either button in the toggles' row is theirs alone (:3089-3097); a left click still acts below.
        if (my >= 239 && my <= 257 && f.click !== 0 && model.flags.equipmentTab) {
            if (mx >= 320 && mx <= 348) this.equipMode = false;
            else if (mx >= 348 && mx <= 376) this.equipMode = true;
            f.click = 0;
        }
        if (mx >= 0 && my >= 0 && mx < 468 && my < 262) {
            if (left) {
                if (mx > 216 && my > 30 && mx < 462 && my < 235) {
                    const slot = Math.trunc((mx - 217) / 49) + Math.trunc((my - 31) / 34) * 5;
                    // In equipment mode the slot indexes the worn items (duelStakeItem, :11405-11411).
                    if (this.equipMode) {
                        if (slot < model.equipment.size) send({kind: "duel_offer_equipment", index: slot, amount: 1});
                    } else if (slot < model.inventory.length) {
                        send({kind: "duel_offer", slot, amount: 1});
                    }
                }
                if (mx > 8 && my > 30 && mx < 205 && my < 129) {
                    const index = Math.trunc((mx - 9) / 49) + Math.trunc((my - 31) / 34) * 4;
                    if (index < mine.length) send({kind: "duel_remove", index, amount: 1});
                }
                const boxes: [number, number][] = [
                    [93, 221],
                    [93, 240],
                    [191, 221],
                    [191, 240],
                ];
                boxes.forEach(([bx, by], rule) => {
                    if (mx >= bx && my >= by && mx <= bx + 11 && my <= by + 11) {
                        send({kind: "duel_rule", rule, on: !rules[rule]});
                    }
                });
                if (mx >= 217 && my >= 238 && mx <= 286 && my <= 259) send({kind: "duel_accept"});
                if (mx >= 394 && my >= 238 && mx < 463 && my < 259) {
                    send({kind: "duel_decline"});
                    f.click = 0;
                    return;
                }
                f.click = 0;
            }
            if (f.click === 2) {
                let menu = false;
                if (mx > 216 && my > 30 && mx < 462 && my < 235) {
                    const slot = Math.trunc((mx - 217) / 49) + Math.trunc((my - 31) / 34) * 5;
                    if (this.equipMode) {
                        const worn = wornItems(model);
                        if (slot < worn.length) {
                            const id = worn[slot].id;
                            const actor = "@lre@" + itemName(model.item(id), false, model.flags.certAsNotes);
                            f.menu("Stake", actor, DUEL_STAKE, equipmentStake(model, id));
                            menu = true;
                        }
                    } else if (slot < model.inventory.length) {
                        const inv = model.inventory.map((i) => ({id: i.id, amount: i.amount, noted: i.noted}));
                        itemMenu(f, inv, slot, "Stake", DUEL_STAKE, (i, amount) => ({
                            kind: "duel_offer",
                            slot: i,
                            amount,
                        }));
                        menu = true;
                    }
                }
                if (mx > 8 && my > 30 && mx < 205 && my < 133) {
                    const index = Math.trunc((mx - 9) / 49) + Math.trunc((my - 31) / 34) * 4;
                    if (index < mine.length) {
                        itemMenu(f, mine, index, "Remove", DUEL_REMOVE, (i, amount) => ({
                            kind: "duel_remove",
                            index: i,
                            amount,
                        }));
                        menu = true;
                    }
                }
                // The right click stays for the menu to open on (the client's own menuDuel, :3210).
                if (!menu) f.click = 0;
            }
        } else if (f.click !== 0) {
            send({kind: "duel_decline"});
            f.click = 0;
            return;
        }

        s.drawBox(xr, yr, 468, 12, 0xc90b1d);
        s.drawBoxAlpha(xr, yr + 12, 468, 18, FRAME, ALPHA);
        s.drawBoxAlpha(xr, yr + 30, 8, 248, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 205, yr + 30, 11, 248, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 462, yr + 30, 6, 248, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 99, 197, 24, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 192, 197, 23, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 258, 197, 20, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 216, yr + 235, 246, 43, FRAME, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 30, 197, 69, SLOT, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 123, 197, 69, SLOT, ALPHA);
        s.drawBoxAlpha(xr + 8, yr + 215, 197, 43, SLOT, ALPHA);
        s.drawBoxAlpha(xr + 216, yr + 30, 246, 205, SLOT, ALPHA);
        for (let i = 0; i < 3; i++) s.drawLineHoriz(xr + 8, yr + 30 + i * 34, 197, 0);
        for (let i = 0; i < 3; i++) s.drawLineHoriz(xr + 8, yr + 123 + i * 34, 197, 0);
        for (let i = 0; i < 7; i++) s.drawLineHoriz(xr + 216, yr + 30 + i * 34, 246, 0);
        for (let i = 0; i < 6; i++) {
            if (i < 5) {
                s.drawLineVert(xr + 8 + i * 49, yr + 30, 0, 69);
                s.drawLineVert(xr + 8 + i * 49, yr + 123, 0, 69);
            }
            s.drawLineVert(xr + 216 + i * 49, yr + 30, 0, 205);
        }
        s.drawLineHoriz(xr + 8, yr + 215, 197, 0);
        s.drawLineHoriz(xr + 8, yr + 257, 197, 0);
        s.drawLineVert(xr + 8, yr + 215, 0, 43);
        s.drawLineVert(xr + 204, yr + 215, 0, 43);
        s.drawString(`Preparing to duel with: ${d.withName ?? ""}`, xr + 1, yr + 10, 0xffffff, 1);
        s.drawString("Your Stake", xr + 9, yr + 27, 0xffffff, 4);
        s.drawString("Opponent's Stake", xr + 9, yr + 120, 0xffffff, 4);
        s.drawString("Duel Options", xr + 9, yr + 212, 0xffffff, 4);
        s.drawString("Your Inventory", xr + 216, yr + 27, 0xffffff, 4);
        s.drawString("No retreating", xr + 9, yr + 231, 0xffff00, 3);
        s.drawString("No magic", xr + 9, yr + 250, 0xffff00, 3);
        s.drawString("No prayer", xr + 110, yr + 231, 0xffff00, 3);
        s.drawString("No weapons", xr + 110, yr + 250, 0xffff00, 3);
        if (model.flags.equipmentTab) {
            s.drawBoxAlpha(xr + 320, yr + 239, 28, 28, this.equipMode ? CLEAR_BOX : SELECTED_BOX, ALPHA);
            s.drawBoxAlpha(xr + 348, yr + 239, 28, 28, this.equipMode ? SELECTED_BOX : CLEAR_BOX, ALPHA);
            s.drawSpriteClipping(f.a.gui("GUI:40"), xr + 320, yr + 239, 28, 28, 0, 0);
            s.drawSpriteClipping(f.a.gui("GUI:41"), xr + 348, yr + 239, 28, 28, 0, 0);
        }
        if (this.equipMode) this.drawEquipment(f, xr, yr);
        else drawInventory(f, xr, yr);
        const box = (x: number, y: number, on: boolean): void => {
            s.drawBoxBorder(xr + x, 11, yr + y, 11, 0xffff00);
            if (on) s.drawBox(xr + x + 2, yr + y + 2, 7, 7, 0xffff00);
        };
        box(93, 221, rules[0]);
        box(93, 240, rules[1]);
        box(191, 221, rules[2]);
        box(191, 240, rules[3]);
        drawButtons(f, d, xr, yr);
        const hoveredMine = drawOffer(f, mine, xr + 9, yr + 31);
        const hovered = drawOffer(f, d.theirs, xr + 9, yr + 124) ?? hoveredMine;
        if (hovered !== null) s.drawString(hovered, xr + 8, yr + 273, 0xffff00, 1);

        // The additions: the values in the strips under the grids, beside "Your Stake" the free slots after a win,
        // which keeps the stake and takes the opponent's.
        if (d.mine !== null) drawAdded(f, `@yel@${f.host.num(offerValue(model, d.mine))}`, xr + 203, yr + 120);
        drawAdded(f, `@yel@${f.host.num(offerValue(model, d.theirs))}`, xr + 203, yr + 212);
        drawAdded(f, `Free slots: @yel@${f.host.num(freeSlotsAfter(model, [], d.theirs))}`, xr + 203, yr + 27);
    }

    /** The equipment in the right-hand grid (:3376-3393), each stack's amount the inventory slot's of its place. */
    private drawEquipment(f: Frame, xr: number, yr: number): void {
        wornItems(f.model).forEach((item, i) => {
            const x = xr + 217 + (i % 5) * 49;
            const y = yr + 31 + Math.trunc(i / 5) * 34;
            drawItem(f.s, f.a, f.model, item.id, false, x, y, f.model.inventory.at(i)?.amount ?? 0, 0xffff00);
        });
    }

    /** drawDialogDuelConfirm (:3569). */
    private confirm(f: Frame, d: Exchange): void {
        const s = f.s;
        const {x: xr, y: yr} = exchangeOrigin(s);
        const {x: mx, y: my} = f.pointer;
        const rules = d.rules ?? [false, false, false, false];
        s.drawBox(xr, yr, 468, 16, 192);
        s.drawBoxAlpha(xr, yr + 16, 468, 246, FRAME, ALPHA);
        s.drawStringCentered(`Please confirm your duel with @yel@${d.withName ?? ""}`, xr + 234, yr + 12, 0xffffff, 1);
        s.drawStringCentered("Your stake:", xr + 117, yr + 30, 0xffff00, 1);
        drawConfirmList(f, d.mine, xr + 117, yr);
        s.drawStringCentered("Your opponent's stake:", xr + 351, yr + 30, 0xffff00, 1);
        drawConfirmList(f, d.theirs, xr + 351, yr);
        const rule = (on: boolean, may: string, not: string, y: number): void => {
            if (on) s.drawStringCentered(not, xr + 234, yr + y, 0xff0000, 1);
            else s.drawStringCentered(may, xr + 234, yr + y, 0x00ff00, 1);
        };
        rule(rules[0], "You can retreat from this duel", "No retreat is possible!", 180);
        rule(rules[1], "Magic may be used", "Magic cannot be used", 192);
        rule(rules[2], "Prayer may be used", "Prayer cannot be used", 204);
        rule(rules[3], "Weapons may be used", "Weapons cannot be used", 216);
        s.drawStringCentered("If you are sure click 'Accept' to begin the duel", xr + 234, yr + 230, 0xffffff, 1);
        if (d.accepted) {
            s.drawStringCentered("Waiting for other player...", xr + 234, yr + 250, 0xffff00, 1);
        } else {
            s.drawSprite(f.a.gui("GUI:22"), xr + 83, yr + 238);
            s.drawSprite(f.a.gui("GUI:23"), xr - 35 + 352, yr + 238);
        }
        if (f.click !== 1) return;
        f.click = 0;
        // A click outside sends the trade's decline, as the client does (:3655-3658).
        if (xr > mx || my < yr || xr + 468 < mx || my > yr + 262) f.host.command({kind: "trade_decline"});
        if (xr + 118 - 35 <= mx && mx <= xr + 118 + 70 && yr + 238 <= my && my <= yr + 238 + 21) {
            f.host.command({kind: "duel_confirm"});
        }
        if (xr - 35 + 352 <= mx && mx <= xr + 353 + 70 && yr + 238 <= my && my <= yr + 259) {
            f.host.command({kind: "duel_decline"});
        }
    }
}

// The stock bank screen (Client_Base com/openrsc/interfaces/misc/BankInterface.java), and what §13.5 of
// docs/2026-12-09-map-client.md adds under its frame: the search, the hovered item's value and the bank's total.
import type {StockAssets} from "./assets.ts";
import type {GuiHost} from "./gui.ts";
import {AMOUNT_X, inventoryCount, type Bank, type BankItem, type GuiModel, type ItemInfo} from "./model.ts";
import type {Surface} from "./surface.ts";

const WIDTH = 408;
const BACKGROUND = 0x989898;
const PAGE = 48;
/** The strip under the frame for the additions. */
const EXTRA = 16;

/** What the bank screen keeps between frames, and the frame's pointer. */
export interface BankUi {
    pointer: {x: number; y: number};
    click: number;
    bankPage: number;
    bankSelected: number;
    bankSearch: string;
    bankSearchFocused: boolean;
    /** The amount the prompt last withdrew (CustomBankInterface.lastXAmount), which the custom bank's menu offers. */
    lastXAmount?: number;
}

export type BankHost = Pick<GuiHost, "command" | "num">;

/** The screen's top left: BankInterface centres its 408 by 334 in the client's screen (:239-240). */
export function bankOrigin(s: Surface): {x: number; y: number} {
    return {x: Math.trunc(s.width / 2) - WIDTH / 2, y: Math.trunc(s.height / 2) - 334 / 2 + 20};
}

/** Whether an item's name matches the search: every word of it, in any case. */
export function matches(info: ItemInfo | null, search: string): boolean {
    const words = search
        .toLowerCase()
        .split(/\s+/)
        .filter((w) => w.length > 0);
    if (words.length === 0) return true;
    const name = (info?.name ?? "").toLowerCase();
    return words.every((w) => name.includes(w));
}

/** The bank's value: each item's base price times its amount. */
export function bankValue(model: GuiModel, items: BankItem[]): number {
    let total = 0;
    for (const i of items) total += (model.item(i.id)?.basePrice ?? 0) * i.amount;
    return total;
}

/** The slots: the bank's items, then the inventory's the bank has none of (BankInterface.onRender, :52-65). */
function slotsOf(model: GuiModel, bank: Bank): BankItem[] {
    const out = [...bank.items];
    const ids = new Set(bank.items.map((i) => i.id));
    for (const slot of model.inventory) {
        if (ids.has(slot.id)) continue;
        ids.add(slot.id);
        out.push({id: slot.id, amount: 0});
    }
    return out;
}

/** One frame of the bank screen. */
export function drawBankScreen(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    bank: Bank,
    ui: BankUi,
    host: BankHost,
): void {
    const items = slotsOf(model, bank);
    const {x: mouseX, y: mouseY} = ui.pointer;
    const {x: rx, y: ry} = bankOrigin(s);
    const members = model.flags.membersWorld;
    if (ui.bankPage > 0 && items.length <= 48) ui.bankPage = 0;
    if (ui.bankPage > 1 && items.length <= 96) ui.bankPage = 1;
    if (ui.bankPage > 2 && items.length <= 144) ui.bankPage = 2;
    if (ui.bankSelected >= items.length) ui.bankSelected = -1;

    if (ui.click === 1) {
        const sx = mouseX - rx;
        const sy = mouseY - ry;
        if (sx >= 0 && sy >= 16 && sx < 408 && sy < 280) {
            if (!bank.memory) {
                selectSlot(model, items, ui, sx, sy);
                if (ui.bankSelected > -1) transaction(model, items, ui, host, sx, sy);
            }
            ui.bankSearchFocused = false;
        } else if (sx >= 0 && sx < 408 && sy >= 280 && sy < 280 + EXTRA) {
            ui.bankSearchFocused = true;
        } else if (members && sy <= 16 && sx >= 50 && sx <= 310 && mouseY > Math.trunc(s.height / 2) - 146) {
            const page = Math.trunc((sx - 50) / 65);
            if (items.length > PAGE * page) ui.bankPage = page;
        } else {
            host.command({kind: "bank_close"});
            return;
        }
    }

    s.drawBox(rx, ry, 408, 12, 192);
    s.drawBoxAlpha(rx, ry + 12, 408, 17, BACKGROUND, 160);
    s.drawBoxAlpha(rx, ry + 29, 8, 204, BACKGROUND, 160);
    s.drawBoxAlpha(rx + 399, ry + 29, 9, 204, BACKGROUND, 160);
    s.drawBoxAlpha(rx, ry + 233, 408, 47, BACKGROUND, 160);
    s.drawString("Bank", rx + 1, ry + 10, 0xffffff, 1);
    if (members) drawPageButtons(s, items.length, ui, rx, ry);
    const close = mouseX > rx + 320 && mouseY >= ry + 3 && mouseX < rx + 408 && mouseY < ry + 15;
    s.drawString("Close window", rx + 326, ry + 10, close ? 0xff0000 : 0xffffff, 1);
    s.drawString("Number in bank in green", rx + 7, ry + 24, 0x00ff00, 1);
    s.drawString("Number held in blue", rx + 289, ry + 24, 0x00ffff, 1);

    const hovered = drawItems(s, a, model, items, ui, rx, ry);
    s.drawLineHoriz(rx + 5, ry + 256, WIDTH - 8, 0);
    if (!bank.memory) {
        if (ui.bankSelected !== -1) {
            drawQuantities(s, model, items, ui, rx, ry);
        } else {
            s.drawStringCentered("Select an object to withdraw or deposit", rx + 204, ry + 248, 0xffff00, 3);
        }
    }

    // The additions, in a strip of the frame's grey flush under it.
    s.drawBoxAlpha(rx, ry + 280, 408, EXTRA, BACKGROUND, 160);
    const cursor = ui.bankSearchFocused ? "*" : "";
    s.drawString(`Search: @yel@${ui.bankSearch}${cursor}`, rx + 2, ry + 292, 0xffffff, 1);
    const total = `Value: @yel@${host.num(bankValue(model, bank.items))}`;
    s.drawString(total, rx + 406 - s.stringWidth(1, total), ry + 292, 0xffffff, 1);
    if (hovered !== null) {
        const info = model.item(hovered.id);
        const line = `${info?.name ?? ""}: @yel@${host.num((info?.basePrice ?? 0) * hovered.amount)}`;
        s.drawStringCentered(line, rx + 204, ry + 292, 0xffffff, 1);
    }
}

function drawPageButtons(s: Surface, count: number, ui: BankUi, rx: number, ry: number): void {
    const {x: mx, y: my} = ui.pointer;
    let margin = 50;
    const pages = count > 144 ? 4 : count > 96 ? 3 : count > 48 ? 2 : 0;
    for (let page = 0; page < pages; page++) {
        let colour = 0xffffff;
        if (ui.bankPage === page) colour = 0xff0000;
        else if (mx > rx + margin && my >= ry + 4 && mx < rx + margin + 65 && my < ry + 16) colour = 0xffff00;
        s.drawString(`<page ${page + 1}>`, rx + margin, ry + 10, colour, 1);
        margin += 65;
    }
}

/** BankInterface.drawBankItems (:315); the slots the search leaves out dimmed. Answers the item under the pointer. */
function drawItems(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    items: BankItem[],
    ui: BankUi,
    rx: number,
    ry: number,
): BankItem | null {
    let hovered: BankItem | null = null;
    let index = ui.bankPage * PAGE;
    for (let row = 0; row < 6; row++) {
        for (let col = 0; col < 8; col++, index++) {
            const x = rx + 7 + col * 49;
            const y = ry + 28 + row * 34;
            s.drawBoxAlpha(x, y, 49, 34, ui.bankSelected === index ? 0xff0000 : 0xd0d0d0, 160);
            s.drawBoxBorder(x, 50, y, 35, 0);
            if (index >= items.length) continue;
            const item = items[index];
            const held = inventoryCount(model, item.id);
            if (item.amount <= 0 && held <= 0) continue;
            const art = a.item(item.id);
            if (art !== null) s.drawSpriteClipping(art.sprite, x, y, 48, 32, art.mask, art.blueMask);
            s.drawString(String(item.amount), x + 1, y + 10, 0x00ff00, 1);
            s.drawString(String(held), x + 47 - s.stringWidth(1, String(held)), y + 29, 0x00ffff, 1);
            if (!matches(model.item(item.id), ui.bankSearch)) s.drawBoxAlpha(x, y, 49, 34, 0, 160);
            if (ui.pointer.x > x && ui.pointer.x < x + 49 && ui.pointer.y > y && ui.pointer.y < y + 34) hovered = item;
        }
    }
    return hovered;
}

/** BankInterface.selectSlot (:118). */
function selectSlot(model: GuiModel, items: BankItem[], ui: BankUi, sx: number, sy: number): void {
    let index = ui.bankPage * PAGE;
    for (let row = 0; row < 6; row++) {
        for (let col = 0; col < 8; col++, index++) {
            const x = 7 + col * 49;
            const y = 28 + row * 34;
            if (sx > x && sx < x + 49 && sy > y && sy < y + 34) {
                if (index < items.length) {
                    const item = items[index];
                    if (item.amount > 0 || inventoryCount(model, item.id) > 0) ui.bankSelected = index;
                }
                return;
            }
        }
    }
}

/** BankInterface.checkTransaction (:145), authentic: the quantity a click on a row's button would move. */
function transaction(model: GuiModel, items: BankItem[], ui: BankUi, host: BankHost, sx: number, sy: number): void {
    const item = items[ui.bankSelected];
    const amount = item.amount;
    const held = inventoryCount(model, item.id);
    const at = (x0: number, x1: number, y0: number): boolean => sx >= x0 && sx < x1 && sy >= y0 && sy <= y0 + 11;
    const withdraw = (n: number): void => host.command({kind: "bank_withdraw", id: item.id, amount: n, noted: false});
    const deposit = (n: number): void => host.command({kind: "bank_deposit", id: item.id, amount: n, uncert: false});
    if (at(220, 250, 240)) withdraw(1);
    else if (held >= 1 && at(220, 250, 265)) deposit(1);
    else if (amount >= 5 && at(250, 280, 240)) withdraw(5);
    else if (amount >= 10 && at(280, 305, 240)) withdraw(10);
    else if (amount >= 50 && at(305, 335, 240)) withdraw(50);
    else if (at(340, 368, 240)) withdraw(AMOUNT_X);
    else if (at(370, 400, 240)) withdraw(Number.MAX_SAFE_INTEGER);
    else if (held >= 5 && at(250, 280, 265)) deposit(5);
    else if (held >= 10 && at(280, 305, 265)) deposit(10);
    else if (held >= 50 && at(305, 335, 265)) deposit(50);
    else if (at(340, 368, 265)) deposit(AMOUNT_X);
    else if (at(370, 400, 265)) deposit(Number.MAX_SAFE_INTEGER);
}

/** BankInterface.drawQuantityButtons (:393), authentic. */
function drawQuantities(s: Surface, model: GuiModel, items: BankItem[], ui: BankUi, rx: number, ry: number): void {
    const item = items[ui.bankSelected];
    const name = model.item(item.id)?.name ?? "";
    const {x: mx, y: my} = ui.pointer;
    const over = (x0: number, x1: number, y0: number): boolean =>
        mx >= rx + x0 && my >= ry + y0 && mx < rx + x1 && my <= ry + y0 + 11;
    const row = (y: number, label: string, have: number): void => {
        s.drawString(`${label} ${name}`, rx + 2, ry + y + 8, 0xffffff, 1);
        const button = (text: string, x0: number, x1: number, tx: number, shown: boolean): void => {
            if (shown) s.drawString(text, rx + tx, ry + y + 8, over(x0, x1, y) ? 0xff0000 : 0xffffff, 1);
        };
        button("One", 220, 250, 222, true);
        button("Five", 250, 280, 252, have >= 5);
        button("10", 280, 305, 282, have >= 10);
        button("50", 305, 335, 307, have >= 50);
        button("X", 340, 368, 346, true);
        button("All", 370, 400, 370, true);
    };
    if (item.amount > 0) row(240, "Withdraw", item.amount);
    const held = inventoryCount(model, item.id);
    if (held > 0) row(265, "Deposit", held);
}

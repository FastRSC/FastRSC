// The custom bank screen (Client_Base com/openrsc/interfaces/misc/CustomBankInterface.java, S_WANT_CUSTOM_BANKS), and
// what §13.5 of docs/2026-12-09-map-client.md adds to it: the search dims in place, the hovered item's value in a strip
// flush under the frame, and the bank memory without the transaction controls. Line numbers are CustomBankInterface's
// unless a comment names another file.
import type {StockAssets, ItemArt} from "./assets.ts";
import {bankValue, matches, type BankHost, type BankUi} from "./bank.ts";
import {
    drawSpriteTransform,
    equipSlotSprite,
    EQUIPMENT_SLOTS,
    EQUIPMENT_STAT_NAMES,
    SLOT_X,
    SLOT_Y,
} from "./equipment.ts";
import {itemName} from "./items.ts";
import {AMOUNT_X, inventoryCount, type Bank, type BankItem, type GuiModel, type InvSlot} from "./model.ts";
import {drawScrollingList, type ListScroll, type Pointer} from "./panel.ts";
import {rgb, type Surface} from "./surface.ts";

const WIDTH = 509;
const HEIGHT = 331;
/** fontSize (:21), off Android. */
const FONT = 1;
/** presetCount (:24). */
const PRESETS = 2;
/** S_PLAYER_INVENTORY_SLOTS (orsc/Config.java). */
const INVENTORY_SLOTS = 30;
/** equipmentViewOrder (:23). */
const EQUIPMENT_VIEW_ORDER = [0, 1, 2, 7, 4, 3, 8, 9, 5, 6, 10];
/** bankItemSelector (:46): the first item of each tab. */
const TAB_FIRST = [0, 0, 40, 80, 120, 160, 200];
const BOX = 0xd0d0d0;
const BOX_GREYED = 0x101010;
const BUTTON = 0x5a5a55;
const BUTTON_ON = 0x7e1f1c;
const BUTTON_OUTER = 0x2d2c24;
const BUTTON_INNER = 0x706452;
const LABEL = 0xf89922;
const MENU_HOVER = 0xfdff21;
/** The strip under the frame for the hovered item's value. */
const EXTRA = 16;
/** BankUtil.isCert (orsc/util/BankUtil.java:7-18). */
const CERTS = new Set([
    517, 518, 519, 520, 521, 528, 529, 530, 531, 532, 533, 534, 535, 536, 628, 629, 630, 631, 711, 712, 713, 1270, 1271,
    1272, 1273, 1274, 1275,
]);

/** What the custom bank keeps between frames, beside the bank state the stock one shares. */
interface CustomState {
    list: ListScroll;
    rightClickMenu: boolean;
    menuX: number;
    menuY: number;
    selectedBankSlot: number;
    selectedInventorySlot: number;
    selectedEquipmentSlot: number;
    selectedPresetTab: number;
    /** 0 none, 1 swap, 2 insert. */
    organizeMode: number;
    equipmentMode: boolean;
    swapNoteMode: boolean;
    lastSearch: string;
    /** The preset editor is open in place of the bank (:74-78). */
    presetMode: boolean;
    /** The editor's preset slot, kept while it is closed (:28). */
    selectedPresetSlot: number;
    /** The bank index being dragged, or -1 (:42). */
    draggingBankSlot: number;
    /** The inventory slot being dragged, or -1 (draggingInventoryID, :41). */
    draggingInventorySlot: number;
    /** Frames the button has been held, as mouseButtonDownTime counts it with a bank open (orsc/mudclient.java:12317-12322). */
    downTime: number;
}

const states = new WeakMap<BankUi, CustomState>();

function stateOf(ui: BankUi): CustomState {
    let st = states.get(ui);
    if (st === undefined) {
        st = {
            list: {scroll: 0, dragging: false},
            rightClickMenu: false,
            menuX: 0,
            menuY: 0,
            selectedBankSlot: -1,
            selectedInventorySlot: -1,
            selectedEquipmentSlot: -1,
            selectedPresetTab: -1,
            organizeMode: 0,
            equipmentMode: false,
            swapNoteMode: false,
            lastSearch: ui.bankSearch,
            presetMode: false,
            selectedPresetSlot: 0,
            draggingBankSlot: -1,
            draggingInventorySlot: -1,
            downTime: 0,
        };
        states.set(ui, st);
    }
    return st;
}

/** The screen's top left: centred in the client's screen, 3 px up (:66-67). */
export function customBankOrigin(s: Surface): {x: number; y: number} {
    return {x: Math.trunc((s.width - WIDTH) / 2), y: Math.trunc((s.height - HEIGHT) / 2) - 3};
}

/** mudclient.formatStackAmount (orsc/mudclient.java:838). */
function formatStackAmount(n: number): string {
    if (n < 100000) return String(n);
    if (n < 10000000) return `@whi@${Math.trunc(n / 1000)}K`;
    return `@gre@${Math.trunc(n / 1000000)}M`;
}

/**
 * The bank's size as the server sends it (mudclient.bankItemsMax, orsc/mudclient.java:17014): a members' world with
 * custom banks holds ItemId.maxCustom (ItemId.java:1661), a free one 48 (World.getMaxBankSize).
 */
function bankItemsMax(model: GuiModel): number {
    return model.flags.membersWorld ? 1592 : 48;
}

/** One frame of the custom bank screen; same contract as bank.ts's drawBankScreen. */
export function drawCustomBankScreen(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    bank: Bank,
    ui: BankUi,
    host: BankHost,
): void {
    const st = stateOf(ui);
    const items = bank.items;
    const memory = bank.memory;
    const equipmentTab = model.flags.equipmentTab;
    const {x: mx, y: my} = ui.pointer;
    const pointer: Pointer = {x: mx, y: my, down: (ui.pointer as Partial<Pointer>).down ?? 0};
    st.downTime = pointer.down !== 0 ? st.downTime + 1 : 0;
    if (memory) {
        st.equipmentMode = false;
        st.rightClickMenu = false;
        st.presetMode = false;
        st.draggingBankSlot = -1;
        st.draggingInventorySlot = -1;
    }
    if (st.draggingBankSlot >= items.length) st.draggingBankSlot = -1;
    if (st.draggingInventorySlot >= model.inventory.length) st.draggingInventorySlot = -1;
    if (ui.bankSearch !== st.lastSearch) {
        // Typing in the search shows the first tab (keyDown, :1231-1233).
        if (ui.bankSearch !== "") ui.bankPage = 0;
        st.lastSearch = ui.bankSearch;
    }
    const {x, y} = customBankOrigin(s);
    if (st.presetMode) {
        drawPresetEditor(s, a, model, ui, st, host, x, y);
        ui.click = 0;
        return;
    }
    const fsh = s.fontHeight(FONT);
    const resetVar = (): void => {
        ui.bankSearch = "";
        st.lastSearch = "";
        ui.bankSearchFocused = false;
        st.swapNoteMode = false;
    };

    s.drawBox(x, y, WIDTH, 21, 192);
    s.drawBoxAlpha(x, y + 21, WIDTH, 309, 0x989898, 160);
    s.drawBoxBorder(x, WIDTH, y, 331, 0);
    // calculateWealth (:1446) leaves out untradeable items; the realm's item defs here do not say which those are.
    const wealth = String(bankValue(model, items));
    s.drawString(`Total wealth: ${wealth} gp`, x + (196 - 4 * wealth.length), y + 15, 0xffff00, 1);
    const closeHover = mx > x + 415 && my >= y && mx < x + WIDTH && my < y + 12 + 9;
    if (!memory) drawPresets(s, a, ui, st, host, x, y);
    s.drawString("Close Window", x + 401 + 19, y + 15, closeHover ? 0xff0000 : 0xffffff, 1);
    drawTabs(s, a, ui, items, x, y);

    s.drawString("Search for item:", x + 371 + 7, y + 33, 0xffffff, 1);
    s.drawBoxAlpha(x + 371 + 6, y + 36, 120, 18, 0x222222, 255);
    s.drawBoxBorder(x + 371 + 6, 120, y + 36, 18, 0x474843);

    const modeWidth = equipmentTab ? 55 : 75;
    const modeOffset = x + (equipmentTab ? 162 : 112);
    if (ui.click !== 0) {
        // The strip under the frame counts as the frame, so that a click on it does not close the bank.
        if (mx > x + WIDTH || mx < x || my > y + HEIGHT + EXTRA || my < y) {
            if (!st.rightClickMenu) {
                resetVar();
                host.command({kind: "bank_close"});
                return;
            }
        }
        if (!st.rightClickMenu) {
            if (mx >= x + 420 && my >= y && mx < x + WIDTH && my < y + 12 + 9) {
                resetVar();
                host.command({kind: "bank_close"});
                return;
            }
            if (!memory) settingsClick(ui, st, host, equipmentTab, mx, my, x, y, modeOffset, modeWidth);
        }
    }

    let start = (ui.bankPage - 1) * 40;
    const rows = Math.trunc((items.length - 1) / 10) + 1;
    if (ui.bankPage === 0) {
        start = st.list.scroll * 10;
        if (Math.trunc(start / 10) > rows - 4) st.list.scroll = Math.trunc(start / 10) - 1;
    }

    let hovered: {id: number; amount: number} | null = null;
    let countDrawn = false;
    for (let row = 0; row < 4; row++) {
        for (let col = 0; col < 10; col++) {
            const item = start >= 0 && start < items.length ? items[start] : null;
            const info = item === null ? null : model.item(item.id);
            const wieldable = info?.wearable === true;
            const dx = x + 6 + col * 49;
            const dy = y + 57 + row * 34;
            s.drawBoxAlpha(dx, dy, 49, 34, !st.equipmentMode || (item !== null && wieldable) ? BOX : BOX_GREYED, 160);
            s.drawBoxBorder(dx, 50, dy, 35, 0);
            if (item === null) continue;
            // The dragged item under the pointer, drawn again over each slot that holds an item (:347-370).
            if (st.draggingBankSlot !== -1 && ui.bankSearch === "") {
                const dragged = items[st.draggingBankSlot];
                const draggedArt = a.item(dragged.id);
                if (draggedArt !== null) {
                    const {sprite, mask, blueMask} = draggedArt;
                    s.drawSpriteClipping(sprite, mx, my, 48, 32, mask, blueMask);
                }
                s.drawString(formatStackAmount(dragged.amount), mx, my, 0x00ff00, 1);
            }
            const greyed = st.equipmentMode && !wieldable;
            // The dragged item's own slot is left empty (:375).
            if (st.draggingBankSlot !== start) {
                const art = a.item(item.id);
                if (art !== null) {
                    // Drawn twice, as the client does for an item that is not a note (:376, :390).
                    drawArt(s, art, dx, dy, greyed);
                    drawArt(s, art, dx, dy, greyed);
                }
                if (mx >= dx && mx <= dx + 48 && my >= dy && my <= dy + 32) {
                    s.drawString(String(item.amount), dx + 1, dy + 10, 0x00ff00, 1);
                } else {
                    s.drawString(formatStackAmount(item.amount), dx + 1, dy + 10, greyed ? 0x404040 : 0x00ff00, 1);
                }
            }
            if (!matches(info, ui.bankSearch)) s.drawBoxAlpha(dx, dy, 49, 34, 0, 160);
            const over = mx > dx && mx < dx + 49 && my > dy && my < dy + 34;
            // Rearranging drags instead, but not while searching (:405-418).
            const rearranging = st.organizeMode > 0 && ui.bankSearch === "";
            if (over && !st.rightClickMenu && !memory && rearranging) {
                // A drag starts on the frame the left button goes down, and drops on whichever slot with an item is
                // under the pointer once it is up, however far from the bank it was let go.
                if (st.downTime > 0 && pointer.down === 1) {
                    if (st.downTime < 2) st.draggingBankSlot = start;
                } else if (st.draggingBankSlot > -1) {
                    const insert = st.organizeMode === 2;
                    host.command({kind: "bank_rearrange", from: st.draggingBankSlot, to: start, insert});
                    st.draggingBankSlot = -1;
                    ui.click = 0;
                }
            } else if (over && !st.rightClickMenu && !memory && ui.click === 1) {
                st.selectedBankSlot = start;
                if (st.equipmentMode && wieldable) {
                    host.command({kind: "bank_wield", index: start});
                    st.selectedBankSlot = -1;
                    st.rightClickMenu = false;
                } else if (!st.equipmentMode) {
                    withdraw(model, st, ui, host, items, 1);
                }
            }
            if (over && !memory && ui.click === 2) {
                st.selectedBankSlot = start;
                if (!st.equipmentMode || wieldable) {
                    st.menuX = mx;
                    st.menuY = my;
                    st.rightClickMenu = true;
                }
                ui.click = 0;
            }
            if (over) {
                s.drawString(info?.name ?? "", x + 7, y + 15, 0xffffff, 1);
                hovered = item;
            } else if (
                !countDrawn &&
                (mx <= x + 6 || mx >= x + 496 || my <= y + 57 || (my >= y + 193 && my <= y + 227) || my >= y + 329)
            ) {
                countDrawn = true;
                const count = String(items.length);
                s.drawString(count, x + 7, y + 15, 0xffffff, 1);
                s.drawLineVert(x + 13 + s.stringWidth(0, count), y + 6, 0xffffff, 10);
                s.drawString(String(bankItemsMax(model)), x + 17 + s.stringWidth(0, count), y + 15, 0xffffff, 1);
            }
            start++;
        }
    }

    // bank.drawPanel (:463): the first tab's scrollbar, then the search's text.
    if (ui.bankPage === 0) {
        const box = {x: x + 4, y: y + 57, width: WIDTH - 5, height: 137, font: 7, alternativeColour: true};
        const lines = new Array<string>(rows).fill("");
        drawScrollingList(s, box, lines, st.list, pointer, a.gui("GUIutil:0"), a.gui("GUIutil:1"));
    }
    const fx = x + 375 + 6;
    const fy = y + 44;
    if (ui.click === 1 && fx <= mx && fy - 9 <= my && mx <= fx + 110 && fy + 9 >= my) ui.bankSearchFocused = true;
    const field = ui.bankSearch + (ui.bankSearchFocused ? "*" : "");
    s.drawString(field, fx, fy + Math.trunc(s.fontHeight(0) / 3), 0xffffff, 0);

    const settingsY = y + 206;
    if (!memory) drawSettings(s, a, model, st, x, settingsY, modeOffset, modeWidth);
    if (equipmentTab && st.equipmentMode) {
        drawBankEquipment(s, a, model, ui, st, host, x, y, settingsY);
    } else {
        const held = drawInventory(s, a, model, ui, st, host, memory, pointer.down, x, y);
        if (held !== null) hovered = held;
    }

    s.drawBoxAlpha(x, y + HEIGHT, WIDTH, EXTRA, 0x989898, 160);
    if (hovered !== null) {
        const info = model.item(hovered.id);
        const line = `${info?.name ?? ""}: @yel@${host.num((info?.basePrice ?? 0) * hovered.amount)}`;
        s.drawStringCentered(line, x + Math.trunc(WIDTH / 2), y + HEIGHT + 12, 0xffffff, 1);
    }
    if (st.rightClickMenu) drawMenu(s, model, ui, st, host, items, fsh);
}

function drawArt(s: Surface, art: ItemArt, x: number, y: number, greyed: boolean): void {
    if (greyed) drawSpriteTransform(s, art.sprite, x, y, art.mask, art.blueMask, 0x60);
    else s.drawSpriteClipping(art.sprite, x, y, 48, 32, art.mask, art.blueMask);
}

/** The preset buttons and their gear (:118-142), whose click opens the preset editor (:126-129). */
function drawPresets(
    s: Surface,
    a: StockAssets,
    ui: BankUi,
    st: CustomState,
    host: BankHost,
    x: number,
    y: number,
): void {
    const {x: mx, y: my} = ui.pointer;
    const px = x + 380 - PRESETS * 17;
    const py = y + 3;
    if (mx >= px && mx < px + PRESETS * 17 && my >= py && my < py + 17) {
        if (ui.click === 0) {
            st.selectedPresetTab = Math.trunc((mx - px) / 17);
        } else if (st.selectedPresetTab !== -1) {
            host.command({kind: "bank_preset_load", preset: st.selectedPresetTab});
            ui.click = 0;
        }
    } else if (ui.click === 1 && mx > x + 380 && mx < x + 420 && my >= y && my < y + 12 + 9) {
        st.presetMode = true;
    } else {
        st.selectedPresetTab = -1;
    }
    for (let p = 0; p < PRESETS; p++) {
        s.drawBoxAlpha(px + 17 * p, py, 17, 17, st.selectedPresetTab === p ? BUTTON_ON : BUTTON, 160);
        s.drawBoxBorder(px + 17 * p, 17, py, 17, 0);
        s.drawString(String(p + 1), px + 17 * p + 6, py + s.fontHeight(FONT), 0xffffff, 1);
    }
    // Its dummy 0 (CustomBankInterface.java:140-141): interlaced, every other row from its first.
    drawSpriteTransform(s, a.gui("GUI:42"), x + 390, y + 3, 0, 0, 0xcc, 0);
}

/**
 * renderPresetEdit (:1315-1460), drawn in the bank's place: the selected preset's inventory and equipment, the preset
 * slots to pick from, and under them the line whose click saves the inventory and equipment to the selected slot.
 */
function drawPresetEditor(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    ui: BankUi,
    st: CustomState,
    host: BankHost,
    x: number,
    y: number,
): void {
    const {x: mx, y: my} = ui.pointer;
    const columns = 5;
    const rows = INVENTORY_SLOTS / columns;
    const invX = x + WIDTH - columns * 49 - 2;
    const invY = y + 21;
    const buttonWidth = Math.trunc(WIDTH / PRESETS);
    const buttonsY = invY + rows * 34;
    s.drawBox(x, y, WIDTH, 21, 192);
    s.drawBoxAlpha(x, y + 21, WIDTH, 309, 0x989898, 160);
    s.drawBoxBorder(x, WIDTH, y, 331, 0);
    s.drawString("Assign Presets", x + 208, y + 15, 0xffffff, FONT);
    let colour = 0xffffff;
    if (mx > x + WIDTH || mx < x || my > y + HEIGHT || my < y) {
        if (ui.click !== 0) st.presetMode = false;
    } else if (mx >= x + 420 && mx <= x + 420 + s.stringWidth(FONT, "Close Window") && my >= y && my < y + 15) {
        if (ui.click !== 0) st.presetMode = false;
        else colour = 0xff0000;
    } else if (my >= buttonsY + 1 && my < buttonsY + 35) {
        // The frame's last two columns give slot 2, which the client's next frame fails on (presets[2], :1365): ignored.
        const slot = Math.trunc((mx - x) / buttonWidth);
        if (ui.click !== 0 && slot < PRESETS) st.selectedPresetSlot = slot;
    } else if (my >= buttonsY + 35) {
        if (ui.click !== 0) host.command({kind: "bank_preset_save", preset: st.selectedPresetSlot});
    }
    s.drawString("Close Window", x + 420, y + 15, colour, FONT);
    const labelWidth = s.stringWidth(FONT, "Preset Slot 1");
    for (let i = 0; i < PRESETS; i++) {
        const bx = x + i * buttonWidth;
        s.drawBoxAlpha(bx, buttonsY + 1, buttonWidth, 33, st.selectedPresetSlot === i ? BUTTON_ON : 0x989898, 160);
        s.drawBoxBorder(bx, buttonWidth, buttonsY, 34, 0);
        const lx = x + Math.trunc(buttonWidth / 2) + buttonWidth * i - Math.trunc(labelWidth / 2);
        s.drawString(`Preset Slot ${i + 1}`, lx, buttonsY + 21, 0xffffff, FONT);
    }
    const save = "Click here to save your inventory and equipment to the currently selected preset slot";
    s.drawString(save, x + 10, buttonsY + 75, 0, FONT);
    for (let i = 0; i < columns; i++) s.drawLineVert(invX + i * 49, invY, 0, rows * 34);
    for (let i = 0; i < rows + 1; i++) s.drawLineHoriz(invX, invY + i * 34, columns * 49, 0);
    const preset = model.bankPresets?.[st.selectedPresetSlot] ?? null;
    const fsh = s.fontHeight(FONT);
    for (let i = 0; i < INVENTORY_SLOTS; i++) {
        const cx = invX + (i % columns) * 49 + 1;
        const cy = invY + Math.trunc(i / columns) * 34 + 1;
        s.drawBoxAlpha(cx, cy, 48, 33, rgb(181, 181, 181), 128);
        const item = preset?.inventory[i] ?? null;
        if (item === null) continue;
        const art = a.item(item.id);
        if (item.noted) {
            if (model.flags.certAsNotes) {
                s.drawSpriteClipping(a.note.sprite, cx, cy, 48, 32, a.note.mask, a.note.blueMask);
                if (art !== null) s.drawSpriteClipping(art.sprite, cx + 6, cy + 6, 33, 23, art.mask, art.blueMask);
            } else {
                const cert = a.certificate;
                s.drawSpriteClipping(cert.sprite, cx, cy, 48, 32, cert.mask, cert.blueMask);
            }
        } else if (art !== null) {
            s.drawSpriteClipping(art.sprite, cx, cy, 48, 32, art.mask, art.blueMask);
        }
        if (model.item(item.id)?.stackable === true || item.noted) {
            s.drawString(String(item.amount), cx, cy - 4 + fsh, 0xffff00, 1);
        }
    }
    for (let i = 0; i < EQUIPMENT_SLOTS; i++) {
        const ex = x + SLOT_X[i];
        const ey = y + 21 + SLOT_Y[i];
        const item = preset?.equipment[i] ?? null;
        if (item === null) {
            drawSpriteTransform(s, equipSlotSprite(a, i), ex, ey, 0, 0, 0x80);
            continue;
        }
        drawSpriteTransform(s, a.gui("GUI:39"), ex, ey, 0, 0, 0xc0);
        const art = a.item(item.id);
        if (art !== null) {
            const {boxWidth, boxHeight} = art.sprite;
            s.drawSpriteClipping(art.sprite, ex, ey, boxWidth, boxHeight, art.mask, art.blueMask);
        }
        if (model.item(item.id)?.stackable === true) s.drawString(String(item.amount), ex + 2, ey + 11, 0xffff00, 1);
    }
}

/** The tabs: ALL, then one for each 40 items with its first item's picture (:146-212). */
function drawTabs(s: Surface, a: StockAssets, ui: BankUi, items: BankItem[], x: number, y: number): void {
    const {x: mx, y: my} = ui.pointer;
    const n = items.length;
    let pages = 0;
    if (n > 0 && n <= 40) {
        if (ui.bankPage === 2) ui.bankPage = 1;
        pages = 1;
    } else if (n > 40 && n <= 80) {
        if (ui.bankPage === 3) ui.bankPage = 2;
        pages = 2;
    } else if (n > 80 && n <= 120) {
        if (ui.bankPage === 4) ui.bankPage = 3;
        pages = 3;
    } else if (n > 120 && n <= 160) {
        if (ui.bankPage === 5) ui.bankPage = 4;
        pages = 4;
    } else if (n > 160 && n <= 200) {
        if (ui.bankPage === 6) ui.bankPage = 5;
        pages = 5;
    } else if (n > 200) {
        pages = 6;
    }
    const anyItem = items.some((i) => i.id > 0);
    let tabX = x + 6;
    const tabY = y + 23;
    for (let tab = 0; tab < pages + 1; tab++) {
        s.drawBoxAlpha(tabX, tabY, 48, 32, tab === ui.bankPage ? 0x989898 : BUTTON, 192);
        s.drawBoxBorder(tabX, 49, tabY, 32, BUTTON_OUTER);
        s.drawBoxBorder(tabX + 1, 47, tabY + 1, 30, BUTTON_INNER);
        if (tab !== 0) {
            const art = anyItem ? a.item(items[TAB_FIRST[tab]].id) : null;
            if (art !== null) s.drawSpriteClipping(art.sprite, tabX, tabY, 48, 32, art.mask, art.blueMask);
            s.drawString(String(tab), tabX + 2, tabY + 12, 0xffffff, 3);
        } else {
            s.drawString("ALL", tabX + 15, tabY + 20, 0xffffff, 1);
        }
        if (ui.click !== 0 && mx > tabX && my >= tabY && mx < tabX + 48 && my < tabY + 32) {
            ui.bankSearch = "";
            ui.bankPage = tab;
            ui.click = 0;
        }
        tabX += 51;
    }
}

/** The settings row's clicks (:239-275). */
function settingsClick(
    ui: BankUi,
    st: CustomState,
    host: BankHost,
    equipmentTab: boolean,
    mx: number,
    my: number,
    x: number,
    y: number,
    modeOffset: number,
    modeWidth: number,
): void {
    const row = my >= y + 206 && my <= y + 220;
    const toggle = my > y + 197 && my < y + 225;
    const reset = (): void => {
        st.selectedInventorySlot = -1;
        st.selectedEquipmentSlot = -1;
        ui.bankSelected = -1;
        st.selectedBankSlot = -1;
        st.rightClickMenu = false;
    };
    if (mx >= x + 8 && mx <= x + 83 && row) {
        // sendDepositAllEquipment, sendDepositAllInventory (:1186-1201).
        host.command({kind: "bank_deposit_all", from: st.equipmentMode ? "equipment" : "inventory"});
        st.rightClickMenu = false;
        if (st.equipmentMode) st.selectedEquipmentSlot = -1;
        else st.selectedInventorySlot = -1;
        ui.click = 0;
    } else if (equipmentTab && mx >= modeOffset - 68 && mx < modeOffset - 40 && toggle) {
        st.equipmentMode = false;
        reset();
    } else if (equipmentTab && mx >= modeOffset - 40 && mx < modeOffset - 12 && toggle) {
        st.equipmentMode = true;
        reset();
        st.swapNoteMode = false;
    } else if (mx >= x + 349 && mx <= x + 422 && row) {
        st.swapNoteMode = false;
    } else if (!st.equipmentMode && mx >= x + 423 && mx <= x + 498 && row) {
        st.swapNoteMode = true;
    } else if (mx >= modeOffset && mx <= modeOffset + modeWidth && row) {
        st.organizeMode = 1;
    } else if (mx >= modeOffset + modeWidth && mx <= modeOffset + 2 * modeWidth && row) {
        st.organizeMode = 2;
    } else if (mx >= modeOffset + 2 * modeWidth && mx <= modeOffset + 3 * modeWidth && row) {
        st.organizeMode = 0;
    }
}

function button(s: Surface, x: number, y: number, width: number, on: number): void {
    s.drawBoxAlpha(x, y - 1, width, 16, on, 192);
    s.drawBoxBorder(x, width, y - 1, 16, BUTTON_OUTER);
}

/** The settings row (:472-522): Deposit All, the bag and helm toggles, the rearrange modes, withdraw as. */
function drawSettings(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    st: CustomState,
    x: number,
    settingsY: number,
    modeOffset: number,
    modeWidth: number,
): void {
    button(s, x + 6, settingsY, 75, BUTTON);
    s.drawBoxBorder(x + 7, 73, settingsY, 14, BUTTON_INNER);
    s.drawString("Deposit All", x + 12, settingsY + 11, 0xffffff, 1);
    if (model.flags.equipmentTab) {
        s.drawBoxAlpha(modeOffset - 68, settingsY - 10, 28, 28, st.equipmentMode ? BUTTON : BUTTON_ON, 192);
        s.drawBoxAlpha(modeOffset - 40, settingsY - 10, 28, 28, st.equipmentMode ? BUTTON_ON : BUTTON, 192);
        s.drawBoxBorder(modeOffset - 68, 28, settingsY - 10, 28, BUTTON_OUTER);
        s.drawBoxBorder(modeOffset - 67, 26, settingsY - 9, 26, BUTTON_INNER);
        s.drawBoxBorder(modeOffset - 40, 28, settingsY - 10, 28, BUTTON_OUTER);
        s.drawBoxBorder(modeOffset - 39, 26, settingsY - 9, 26, BUTTON_INNER);
        // Their dummy 0 (CustomBankInterface.java:485-489).
        s.drawSpriteClipping(a.gui("GUI:40"), modeOffset - 67, settingsY - 10, 26, 26, 0, 0, 0);
        s.drawSpriteClipping(a.gui("GUI:41"), modeOffset - 39, settingsY - 10, 26, 26, 0, 0, 0);
    }
    s.drawString("Rearrange mode:", x + 190, settingsY - 3, LABEL, 1);
    const textStart = modeOffset + Math.trunc(modeWidth / 2) - 14;
    button(s, modeOffset, settingsY, modeWidth, st.organizeMode === 1 ? BUTTON_ON : BUTTON);
    s.drawBoxBorder(modeOffset + 1, modeWidth - 2, settingsY, 14, BUTTON_INNER);
    s.drawString("Swap", textStart, settingsY + 11, 0xffffff, 1);
    button(s, modeOffset + modeWidth - 1, settingsY, modeWidth, st.organizeMode === 2 ? BUTTON_ON : BUTTON);
    s.drawBoxBorder(modeOffset + modeWidth, modeWidth - 2, settingsY, 14, BUTTON_INNER);
    s.drawString("Insert", textStart + modeWidth - 3, settingsY + 11, 0xffffff, 1);
    button(s, modeOffset + 2 * (modeWidth - 1), settingsY, modeWidth, st.organizeMode === 0 ? BUTTON_ON : BUTTON);
    s.drawBoxBorder(modeOffset + 2 * modeWidth - 1, modeWidth - 2, settingsY, 14, BUTTON_INNER);
    s.drawString("None", textStart + 2 * modeWidth, settingsY + 11, 0xffffff, 1);
    s.drawString("Withdraw as:", x + 378 + 14, settingsY - 3, LABEL, 1);
    button(s, x + 423 - 75, settingsY, 75, st.swapNoteMode ? BUTTON : BUTTON_ON);
    s.drawBoxBorder(x + 424 - 75, 73, settingsY, 14, BUTTON_INNER);
    s.drawString("Item", x + 26 + 423 - 75, settingsY + 11, 0xffffff, 1);
    button(s, x + 422, settingsY, 75, st.equipmentMode ? BOX_GREYED : st.swapNoteMode ? BUTTON_ON : BUTTON);
    s.drawBoxBorder(x + 423, 73, settingsY, 14, BUTTON_INNER);
    if (model.flags.certAsNotes) s.drawString("Note", x + 26 + 422, settingsY + 11, 0xffffff, 1);
    else s.drawString("Certificate", x + 26 + 406, settingsY + 11, 0xffffff, 1);
}

/** An inventory item's picture at `x`, `y`: a note's or certificate's under it where it is noted (:651-674). */
function drawHeld(s: Surface, a: StockAssets, model: GuiModel, slot: InvSlot, x: number, y: number): void {
    const art = a.item(slot.id);
    if (slot.noted) {
        if (model.flags.certAsNotes) {
            s.drawSpriteClipping(a.note.sprite, x, y, 48, 32, a.note.mask, a.note.blueMask);
            if (art !== null) s.drawSpriteClipping(art.sprite, x + 7, y + 8, 29, 19, art.mask, art.blueMask);
        } else {
            const cert = a.certificate;
            s.drawSpriteClipping(cert.sprite, x, y, 48, 32, cert.mask, cert.blueMask);
        }
    } else if (art !== null) {
        s.drawSpriteClipping(art.sprite, x, y, 48, 32, art.mask, art.blueMask);
    }
}

/** The inventory under the bank, 10 by 3 (:616-735). Answers the slot under the pointer, for its value. */
function drawInventory(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    ui: BankUi,
    st: CustomState,
    host: BankHost,
    memory: boolean,
    down: number,
    x: number,
    y: number,
): InvSlot | null {
    const {x: mx, y: my} = ui.pointer;
    let hovered: InvSlot | null = null;
    let index = 0;
    for (let row = 0; row < 3; row++) {
        for (let col = 0; col < 10; col++, index++) {
            const dx = x + 6 + col * 49;
            const dy = y + 190 + 35 + row * 34;
            s.drawBoxAlpha(dx, dy, 49, 34, BOX, 160);
            s.drawBoxBorder(dx, 50, dy, 35, 0);
            // The dragged item under the pointer, drawn again over each slot, without its amount (:625-648).
            if (st.draggingInventorySlot !== -1)
                drawHeld(s, a, model, model.inventory[st.draggingInventorySlot], mx, my);
            const slot = model.inventory[index] as InvSlot | undefined;
            if (slot !== undefined) {
                drawHeld(s, a, model, slot, dx, dy);
                if (slot.noted || model.item(slot.id)?.stackable === true) {
                    if (mx >= dx && mx <= dx + 48 && my >= dy && my <= dy + 32) {
                        s.drawString(String(slot.amount), dx + 1, dy + 10, 0x00ff00, 1);
                    } else {
                        s.drawString(formatStackAmount(slot.amount), dx + 1, dy + 10, 0x00ffff, 1);
                    }
                }
            }
            const over = mx > dx && mx < dx + 49 && my > dy && my < dy + 34;
            if (over && !st.rightClickMenu && !memory) {
                if (ui.click === 2) {
                    if (slot !== undefined) {
                        st.selectedInventorySlot = index;
                        st.menuX = mx;
                        st.menuY = my;
                        st.rightClickMenu = true;
                        ui.click = 0;
                    }
                } else if (st.organizeMode > 0) {
                    // As the bank's drag (:703-716), but any slot under the released button ends it, sending only on one
                    // with an item.
                    if (st.downTime > 0 && down === 1) {
                        if (st.downTime < 2 && slot !== undefined) st.draggingInventorySlot = index;
                    } else {
                        if (st.draggingInventorySlot > -1 && slot !== undefined) {
                            const insert = st.organizeMode === 2;
                            const from = st.draggingInventorySlot;
                            host.command({kind: "bank_inventory_rearrange", from, to: index, insert});
                            ui.click = 0;
                        }
                        st.draggingInventorySlot = -1;
                    }
                } else if (ui.click === 1 && slot !== undefined) {
                    st.selectedInventorySlot = index;
                    deposit(model, st, ui, host, 1, false);
                }
            }
            if (over && slot !== undefined) {
                const name = itemName(model.item(slot.id), slot.noted, model.flags.certAsNotes);
                s.drawString(name, x + 7, y + 15, 0xffffff, 0);
                hovered = slot;
            }
        }
    }
    return hovered;
}

/** The equipment in the bank's equipment mode (:525-613): a left click unequips to the bank. */
function drawBankEquipment(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    ui: BankUi,
    st: CustomState,
    host: BankHost,
    x: number,
    y: number,
    settingsY: number,
): void {
    let xOffset = x + 20;
    let yOffset = settingsY + 20;
    s.drawBoxAlpha(x + 6, yOffset - 1, Math.trunc((WIDTH - 16) / 2), 104, BOX, 192);
    s.drawBoxAlpha(xOffset + 231, yOffset - 1, Math.trunc((WIDTH - 16) / 2) + 1, 104, 0, 192);
    s.drawBoxBorder(x + 6, WIDTH - 16, yOffset - 1, 104, 0);
    s.drawLineVert(xOffset + 231, yOffset - 1, 0, 104);
    const stats = model.equipmentStats ?? [0, 0, 0, 0, 0];
    for (let k = 0; k < 3; k++) {
        s.drawString(`${EQUIPMENT_STAT_NAMES[k]}:@yel@${stats[k]}`, xOffset + 249, yOffset + 26 + k * 13, 0xffffff, 1);
        if (k < 2) {
            const line = `${EQUIPMENT_STAT_NAMES[k + 3]}:@yel@${stats[k + 3]}`;
            s.drawString(line, xOffset + 348, yOffset + 26 + k * 13, 0xffffff, 1);
        }
        s.drawLineHoriz(xOffset, yOffset + 228, 245, 0);
    }
    for (let i = 0; i < EQUIPMENT_SLOTS; i++) {
        const slot = EQUIPMENT_VIEW_ORDER[i];
        const held = model.equipment.get(slot);
        if (held === undefined) {
            drawSpriteTransform(s, equipSlotSprite(a, slot), xOffset, yOffset, 0, 0, 0x80);
        } else {
            const art = a.item(held.id);
            drawSpriteTransform(s, a.gui("GUI:39"), xOffset, yOffset, art?.mask ?? 0, 0, 0xc0);
            if (art !== null) {
                const {boxWidth, boxHeight} = art.sprite;
                s.drawSpriteClipping(art.sprite, xOffset, yOffset, boxWidth, boxHeight, art.mask, art.blueMask);
            }
            if (model.item(held.id)?.stackable === true) {
                s.drawString(String(held.amount), xOffset, yOffset + 15, 0xffff00, 1);
            }
        }
        if (i % 4 === 3) {
            xOffset = x + 20;
            yOffset += 35;
        } else {
            xOffset += 55;
        }
    }
    if (st.selectedEquipmentSlot !== -1) return;
    const {x: mx, y: my} = ui.pointer;
    const xDiff = mx - (x + 20);
    const yDiff = my - (settingsY + 20);
    // `xDiff < x + 234` compares the offset with the screen's x (:583), as the client does.
    if (!(xDiff % 55 < 49 && xDiff >= 0 && xDiff < x + 234 && yDiff >= 0 && yDiff <= 105)) return;
    const at = Math.trunc(xDiff / 55) + Math.trunc(yDiff / 35) * 4;
    if (at >= EQUIPMENT_SLOTS) {
        st.rightClickMenu = false;
        return;
    }
    const slot = EQUIPMENT_VIEW_ORDER[at];
    const held = model.equipment.get(slot);
    if (held === undefined) {
        st.rightClickMenu = false;
    } else {
        s.drawString(model.item(held.id)?.name ?? "", x + 7, y + 15, 0xffffff, 1);
        if (ui.click === 2) {
            st.selectedEquipmentSlot = slot;
            st.menuX = mx;
            st.menuY = my;
            st.rightClickMenu = true;
        } else if (ui.click === 1) {
            host.command({kind: "bank_unequip", slot});
            st.rightClickMenu = false;
        }
    }
    ui.click = 0;
}

/**
 * sendWithdraw (:1202): at most the bank's amount, as a note with "Withdraw as" Note or Certificate where the realm
 * sends the byte (S_WANT_BANK_NOTES, :1211-1212).
 */
function withdraw(
    model: GuiModel,
    st: CustomState,
    ui: BankUi,
    host: BankHost,
    items: BankItem[],
    amount: number,
): void {
    const item = items[st.selectedBankSlot];
    const noted = st.swapNoteMode && model.flags.bankNotes;
    host.command({kind: "bank_withdraw", id: item.id, amount: Math.min(amount, item.amount), noted});
    st.rightClickMenu = false;
    st.selectedBankSlot = -1;
    ui.click = 0;
}

/** sendDeposit (:1160): at most the inventory's count; `uncert` the Uncert+Deposit lines'. */
function deposit(model: GuiModel, st: CustomState, ui: BankUi, host: BankHost, amount: number, uncert: boolean): void {
    const id = model.inventory[st.selectedInventorySlot].id;
    const held = inventoryCount(model, id);
    host.command({kind: "bank_deposit", id, amount: Math.min(amount, held), uncert});
    st.rightClickMenu = false;
    ui.click = 0;
    if (held < 1) st.selectedInventorySlot = -1;
}

/** A menu line: its label and what a click on it does. */
type Line = [string, () => void];

/** The right-click menu (:738-1109): the bank item's withdrawals, the inventory item's deposits, the equipment's. */
function drawMenu(
    s: Surface,
    model: GuiModel,
    ui: BankUi,
    st: CustomState,
    host: BankHost,
    items: BankItem[],
    fsh: number,
): void {
    const {x: mx, y: my} = ui.pointer;
    const width = s.width;
    const height = s.height;
    const close = (): void => {
        st.rightClickMenu = false;
    };
    const inX = (menuWidth: number): boolean => mx > st.menuX && mx < st.menuX + menuWidth;
    const inBounds = (menuWidth: number, menuHeight: number): boolean =>
        mx >= st.menuX - 10 && mx <= st.menuX + menuWidth + 5 && my >= st.menuY - 5 && my <= st.menuY + menuHeight + 20;
    const clamp = (menuWidth: number, menuHeight: number): void => {
        if (st.menuX + menuWidth >= width) st.menuX = width - menuWidth - 5;
        if (st.menuY + menuHeight + 15 >= height) st.menuY = height - menuHeight - 25;
    };
    const sel = st.selectedBankSlot;
    const selInfo = sel > -1 && sel < items.length ? model.item(items[sel].id) : null;
    const wieldable = selInfo?.wearable === true;
    // The amount the prompt last withdrew, offered again where it is none of the menu's own (:741, :848).
    const lastX = ui.lastXAmount ?? 0;
    const offersLastX = lastX > 1 && lastX !== 5 && lastX !== 10 && lastX !== 50;
    let offset = 7;
    if (offersLastX) offset++;
    if (sel > -1 && !st.equipmentMode && wieldable) offset++;
    let menuHeight = fsh * offset + 5;
    let menuWidth = s.stringWidth(FONT, "Withdraw-All-But-1") + 8;
    if (st.equipmentMode) menuHeight = fsh + 5;

    if (sel > -1 && sel < items.length) {
        const name = selInfo?.name ?? "";
        menuWidth = Math.max(menuWidth, s.stringWidth(FONT, name) + 8);
        clamp(menuWidth, menuHeight);
        if (!inBounds(menuWidth, menuHeight)) {
            close();
            st.selectedBankSlot = -1;
            return;
        }
        if (10 + s.stringWidth(FONT, name) > menuWidth) menuWidth = 10 + s.stringWidth(FONT, name);
        const {menuX, menuY} = st;
        s.drawBoxAlpha(menuX, menuY, menuWidth + 2, menuHeight + 20, 0x5c5548, 255);
        s.drawBoxAlpha(menuX + 1, menuY + 1, menuWidth, FONT + 18, 0, 255);
        s.drawBoxBorder(menuX + 1, menuWidth, menuY + 18, menuHeight + 1, 0);
        s.drawString(name, menuX + 4, menuY + FONT + 15, 0xffffff, FONT);
        const take = (n: number) => (): void => withdraw(model, st, ui, host, items, n);
        const wield: Line = [
            "Wield",
            () => {
                host.command({kind: "bank_wield", index: sel});
                st.selectedBankSlot = -1;
                close();
            },
        ];
        const lines: Line[] = st.equipmentMode || wieldable ? [wield] : [];
        if (!st.equipmentMode) {
            lines.push(["Withdraw-1", take(1)], ["Withdraw-5", take(5)], ["Withdraw-10", take(10)]);
            // The prompt's withdrawal ends as the others do, the selection cleared (sendWithdraw, :1216).
            lines.push(["Withdraw-50", take(50)]);
            if (offersLastX) {
                // Here "All" comes before "All-But-1" (:937-946).
                lines.push([`Withdraw-${lastX}`, take(lastX)], ["Withdraw-X", take(AMOUNT_X)]);
                lines.push(["Withdraw-All", take(Number.MAX_SAFE_INTEGER)]);
                lines.push(["Withdraw-All-But-1", take(items[sel].amount - 1)]);
            } else {
                lines.push(["Withdraw-X", take(AMOUNT_X)]);
                lines.push(["Withdraw-All-But-1", take(items[sel].amount - 1)]);
                lines.push(["Withdraw-All", take(Number.MAX_SAFE_INTEGER)]);
            }
        }
        // The first withdrawal's line starts a pixel higher than the others' (:812, :821).
        const first = wieldable && !st.equipmentMode ? 1 : 0;
        drawLines(s, lines, menuX, menuY + 20, fsh, (j) => (j > first ? 1 : 0), inX(menuWidth), ui, my);
    } else if (st.selectedInventorySlot > -1) {
        const slot = model.inventory[st.selectedInventorySlot] as InvSlot | undefined;
        if (slot === undefined) {
            close();
            st.selectedInventorySlot = -1;
            return;
        }
        // S_WANT_CERT_DEPOSIT, on where the custom bank is (Kimchi).
        const cert = CERTS.has(slot.id);
        menuHeight = fsh * (cert ? 8 : 6);
        menuWidth = s.stringWidth(FONT, cert ? "Uncert+Deposit-All" : "Deposit-All") + 8;
        const name = model.item(slot.id)?.name ?? "";
        menuWidth = Math.max(menuWidth, s.stringWidth(FONT, name) + 8);
        clamp(menuWidth, menuHeight);
        if (!inBounds(menuWidth, menuHeight)) {
            close();
            st.selectedInventorySlot = -1;
            return;
        }
        const {menuX, menuY} = st;
        s.drawBoxAlpha(menuX, menuY, menuWidth + 2, menuHeight + 20, 0x5c5548, 255);
        s.drawBoxAlpha(menuX + 1, menuY + 1, menuWidth, 16, 0, 255);
        s.drawBoxBorder(menuX + 1, menuWidth, menuY + 18, menuHeight + 1, 0);
        s.drawString(name, menuX + 4, menuY + 13, 0xffffff, FONT);
        const put =
            (n: number, uncert = false) =>
            (): void =>
                deposit(model, st, ui, host, n, uncert);
        // The prompt's deposit is sendDeposit's, in the cert mode its line set (orsc/mudclient.java:5899-5911).
        const lines: Line[] = [
            ["Deposit-1", put(1)],
            ["Deposit-5", put(5)],
            ["Deposit-10", put(10)],
        ];
        lines.push(
            ["Deposit-50", put(50)],
            ["Deposit-X", put(AMOUNT_X)],
            ["Deposit-All", put(Number.MAX_SAFE_INTEGER)],
        );
        if (cert) {
            lines.push(
                ["Uncert+Deposit-X", put(AMOUNT_X, true)],
                ["Uncert+Deposit-All", put(Number.MAX_SAFE_INTEGER, true)],
            );
        }
        drawLines(s, lines, menuX, menuY + 15, fsh, (j) => (j > 0 ? 1 : 0), inX(menuWidth), ui, my);
    } else if (st.selectedEquipmentSlot > -1) {
        const held = model.equipment.get(st.selectedEquipmentSlot);
        if (held === undefined) return;
        const name = model.item(held.id)?.name ?? "";
        menuWidth = Math.max(s.stringWidth(FONT, name) + 8, s.stringWidth(FONT, "Unequip to bank") + 8);
        menuHeight = fsh * 2 + 8;
        const {menuX, menuY} = st;
        s.drawBoxAlpha(menuX, menuY, menuWidth + 1, menuHeight, 0x5c5548, 255);
        s.drawBoxAlpha(menuX + 1, menuY + 1, menuWidth, FONT + 18, 0, 255);
        s.drawBoxBorder(menuX + 1, menuWidth, menuY, menuHeight + 1, 0);
        s.drawString(name, menuX + 4, menuY + FONT + 15, 0xffffff, FONT);
        let colour = 0xffffff;
        if (inX(menuWidth) && my >= menuY + 25 && my < menuY + fsh + 20) {
            if (ui.click === 1) {
                host.command({kind: "bank_unequip", slot: st.selectedEquipmentSlot});
                st.selectedEquipmentSlot = -1;
                close();
            } else if (ui.click === 0) {
                colour = MENU_HOVER;
            }
        } else if (mx < menuX || mx > menuX + menuWidth || my < menuY || my > menuY + menuHeight) {
            close();
            st.selectedEquipmentSlot = -1;
        }
        s.drawString("Unequip to bank", menuX + 4, menuY + fsh + 20, colour, FONT);
    }
}

/**
 * A menu's lines from `top`: line j's box from `top + fsh × j + pad(j)` to `top + fsh × (j + 1)`, its label on the box's
 * last row, yellow under the pointer, its action on a left click.
 */
function drawLines(
    s: Surface,
    lines: Line[],
    menuX: number,
    top: number,
    fsh: number,
    pad: (j: number) => number,
    inX: boolean,
    ui: BankUi,
    my: number,
): void {
    const colours = lines.map((_, j) => {
        const over = inX && my >= top + fsh * j + pad(j) && my < top + fsh * (j + 1);
        return over ? MENU_HOVER : 0xffffff;
    });
    lines.forEach(([label], j) => s.drawString(label, menuX + 4, top + fsh * (j + 1), colours[j], FONT));
    if (ui.click !== 1) return;
    const chosen = colours.indexOf(MENU_HOVER);
    if (chosen !== -1) lines[chosen][1]();
}

// The stock game GUI (docs/2026-12-09-map-client.md §13.4, §13.5): the client's tab bar, its panels and its screens,
// drawn and handled frame by frame as Client_Base's mudclient does (orsc/mudclient.java at 273e630b6). Line numbers
// are that file's unless a comment names another.
import type {StockAssets, SpellDef} from "./assets.ts";
import {drawBankScreen} from "./bank.ts";
import {drawCustomBankScreen} from "./customBank.ts";
import {
    drawInventoryGrid,
    EQUIPMENT_STAT_NAMES,
    EquipmentInventory,
    inventoryMenu,
    inventorySlotAt,
    inventoryTabCloses,
} from "./equipment.ts";
import {MinimapTab} from "./minimap.ts";
import {MessageBox, OptionMenu} from "./dialogs.ts";
import type {Frame, GuiHost} from "./screen.ts";
import {ShopScreen} from "./shop.ts";
import {DuelScreen, exchangeOrigin, TradeScreen} from "./exchange.ts";
import {FriendsTab, OptionsTab} from "./social.ts";
import {inventoryCount, type Command, type GuiModel, type MenuEntry} from "./model.ts";
import {drawScrollingList, type ListScroll, type Pointer} from "./panel.ts";
import {rgb, type Surface} from "./surface.ts";

export const INVENTORY_TAB = 1;
export const MINIMAP_TAB = 2;
export const STATS_TAB = 3;
export const MAGIC_TAB = 4;
export const FRIENDS_TAB = 5;
export const OPTIONS_TAB = 6;

/** The client's skill names (mudclient.loadSkills), short and long, by its flags. */
export function skillNames(flags: {runecraft: boolean; harvesting: boolean}): {short: string[]; long: string[]} {
    const long = ["Attack", "Defense", "Strength", "Hits", "Ranged", "Prayer", "Magic", "Cooking", "Woodcutting"];
    long.push("Fletching", "Fishing", "Firemaking", "Crafting", "Smithing", "Mining", "Herblaw", "Agility", "Thieving");
    if (flags.runecraft) long.push("Runecraft");
    if (flags.harvesting) long.push("Harvesting");
    return {short: long.map((n) => (n === "Woodcutting" ? "Woodcut" : n)), long};
}

/** mudclient.setExperienceArray (:17480): the experience each level after the first needs. */
export function experienceTable(levelLimit: number): number[] {
    const out: number[] = [];
    let experience = 0;
    for (let i = 0; i < levelLimit; i++) {
        const factor = 1 + i;
        experience += Math.trunc(300 * Math.pow(2, factor / 7) + factor);
        out.push(Math.trunc((experience % 0x100000000) / 4));
    }
    return out;
}

export type {GuiHost} from "./screen.ts";

const TAB_NAMES = ["", "inventory", "minimap", "stats", "magic", "friends", "options"];

/** What the GUI shows: the open tab's name, and the open screen's ("bank", "trade-offer", "menu", …), "" for none. */
export function shownOf(gui: StockGui, model: GuiModel): {tab: string; screen: string} {
    const screens: string[] = [];
    if (model.bank !== null) screens.push(model.bank.memory ? "bank-memory" : "bank");
    else if (model.shop !== null) screens.push("shop");
    else if (model.trade !== null) screens.push(`trade-${model.trade.stage}`);
    else if (model.duel !== null) screens.push(`duel-${model.duel.stage}`);
    if (model.menu !== null) screens.push("menu");
    if (model.box !== null) screens.push("box");
    return {tab: TAB_NAMES[gui.showUiTab] ?? "", screen: screens.join(" ")};
}

/** Whether `x`, `y` is on the Android client's keyboard button (mudclient.java:5589-5598). */
export function keyboardButtonAt(width: number, x: number, y: number): boolean {
    const left = width - 241;
    return x >= left && x <= left + 40 && y >= 3 && y <= 35;
}

/** The GUI's own state, as the client keeps it between frames. */
export class StockGui {
    showUiTab = 0;
    magicOrPrayerList = 0;
    playerInfoSubTab = 0;
    readonly pointer: Pointer = {x: -1, y: -1, down: 0, wheel: 0};
    /** The click of this frame: 1 the left button, 2 the right, as mouseButtonClick. */
    click = 0;
    private menu: {x: number; y: number; entries: MenuEntry[]} | null = null;
    private entries: MenuEntry[] = [];
    private readonly magicList: ListScroll = {scroll: 0, dragging: false};
    private readonly questList: ListScroll = {scroll: 0, dragging: false};
    private readonly shop = new ShopScreen();
    private readonly optionMenu = new OptionMenu();
    private readonly messageBox = new MessageBox();
    private readonly trade = new TradeScreen();
    private readonly duel = new DuelScreen();
    /** The trade's or duel's own menu, while it is open. */
    private screenMenu: {x: number; y: number; width: number; entries: MenuEntry[]} | null = null;
    /** The option menu's lines' box, last drawn. */
    private optionLines: {width: number; height: number} | null = null;
    private readonly friends = new FriendsTab();
    private readonly equipment = new EquipmentInventory();
    private readonly minimap = new MinimapTab();
    private readonly options = new OptionsTab();
    private magicScroll = 0;
    private prayerScroll = 0;
    bankPage = 0;
    bankSelected = -1;
    bankSearch = "";
    bankSearchFocused = false;
    /** Driven by touch: the Android client's menu font and keyboard button (§13.4). */
    touch = false;

    /** The right-click menu's font: the Android client's C_MENU_SIZE, 3, on touch (:17718, osConfig.java:13). */
    get menuFont(): number {
        return this.touch ? 3 : 1;
    }

    /** The right-click menu's box with the client's 10-px margin (drawMenu, :6370), or null with none open. */
    menuBox(s: Surface): {x: number; y: number; width: number; height: number} | null {
        const own = this.screenMenu;
        if (own !== null) {
            const height = own.entries.length * (s.fontHeight(1) + 1);
            return {x: own.x - 10, y: own.y - 10, width: own.width + 20, height: height + 20};
        }
        const menu = this.menu;
        if (menu === null) return null;
        const width = menuWidth(s, menu.entries, this.menuFont);
        const height = (menu.entries.length + 1) * (s.fontHeight(this.menuFont) + 1);
        return {x: menu.x - 10, y: menu.y - 10, width: width + 20, height: height + 20};
    }

    /** Whether the pointer at `x`, `y` is on the GUI, which then takes it from the map. */
    wantsPointer(width: number, x: number, y: number, model: GuiModel): boolean {
        if (this.menu !== null || this.screenMenu !== null) return true;
        if (model.box !== null || model.bank !== null || model.shop !== null) return true;
        if (model.trade !== null || model.duel !== null) return true;
        // The option menu takes a click anywhere in the client; here only on its lines, so the map stays usable.
        const lines = this.optionLines;
        if (model.menu !== null && lines !== null && x < lines.width && y < lines.height) return true;
        if (this.showUiTab !== 0) return true;
        if (this.touch && keyboardButtonAt(width, x, y)) return true;
        return x >= width - 200 && x < width - 3 && y >= 3 && y < 35;
    }

    /** Whether a menu or a panel is open, which Escape closes. */
    anythingOpen(): boolean {
        return this.menu !== null || this.screenMenu !== null || this.showUiTab !== 0;
    }

    /** A key pressed, which an open screen takes (the option menu's numbers): whether it took it. */
    key(key: string, s: Surface, a: StockAssets, model: GuiModel, host: GuiHost): boolean {
        if (model.menu === null || model.box !== null || model.bank !== null || model.shop !== null) return false;
        const f: Frame = {s, a, model, host, pointer: this.pointer, click: 0, menu: () => undefined};
        return this.optionMenu.key(key, f);
    }

    closeAll(): void {
        this.menu = null;
        this.screenMenu = null;
        this.showUiTab = 0;
    }

    /** One frame: the GUI drawn into `s` from `model`, the pointer's moves and this frame's click handled. */
    draw(s: Surface, a: StockAssets, model: GuiModel, host: GuiHost): void {
        s.clear();
        s.resetBounds();
        // The bar, translucent, under whatever is open (:5770).
        s.drawSpriteAlpha(a.gui("GUI:0"), s.width - 200, 3, 128);
        if (this.touch) {
            // The Android client's keyboard button (:5588-5606); the page toggles the keyboard as the tap lands.
            const x = s.width - 241;
            s.drawBoxAlpha(x, 3, 40, 32, 0x989898, 160);
            s.drawString("@bla@Key-", x + 9, 17, 0xffffff, 1);
            s.drawString("@bla@board", x + 5, 30, 0xffffff, 1);
            if (this.click !== 0 && keyboardButtonAt(s.width, this.pointer.x, this.pointer.y)) this.click = 0;
        }
        const f: Frame = {
            s,
            a,
            model,
            host,
            pointer: this.pointer,
            click: this.click,
            // Entries are taken only while no menu is open (mustDrawMenu, :7657).
            menu: (label, actor, priority, command) => {
                if (this.menu === null) this.add(label, actor, priority, command);
            },
        };
        // drawUi (:7504): the message box, else the first screen open, else the tabs with the option menu over them.
        const screen = model.box !== null || model.bank !== null || model.shop !== null;
        const exchange = !screen && (model.trade !== null || model.duel !== null);
        if (!exchange) this.screenMenu = null;
        if (exchange) {
            this.menu = null;
            this.showUiTab = 0;
            this.drawExchange(f);
        } else if (screen) {
            this.menu = null;
            this.showUiTab = 0;
            if (model.box !== null) this.messageBox.draw(f);
            else if (model.bank !== null) this.drawBank(s, a, model, host);
            else this.shop.draw(f);
        } else {
            if (model.menu !== null) {
                this.menu = null;
                this.optionMenu.draw(f, this.touch);
                const font = this.touch ? 6 : 1;
                const widest = Math.max(...model.menu.map((o) => s.stringWidth(font, o)));
                this.optionLines = this.touch
                    ? {width: widest + 20, height: 30 + model.menu.length * 20}
                    : {width: widest + 9, height: 16 + model.menu.length * 12};
                this.click = f.click;
            }
            this.handleTabHover(s.width, model.flags.equipmentTab);
            const mustDrawMenu = this.menu === null;
            if (mustDrawMenu) this.entries = [];
            f.click = this.click;
            if (this.showUiTab === INVENTORY_TAB) {
                if (model.flags.equipmentTab) this.equipment.draw(f);
                else this.drawInventory(s, a, model, mustDrawMenu);
            }
            if (this.showUiTab === MINIMAP_TAB) this.minimap.draw(f, mustDrawMenu);
            this.click = f.click;
            if (this.showUiTab === STATS_TAB) this.drawStats(s, a, model);
            if (this.showUiTab === MAGIC_TAB) this.drawMagic(s, a, model, host);
            f.click = this.click;
            if (this.showUiTab === FRIENDS_TAB) this.friends.draw(f, mustDrawMenu);
            if (this.showUiTab === OPTIONS_TAB) this.options.draw(f, mustDrawMenu);
            this.click = f.click;
            // No hover line or menu while the option menu is open (:7698).
            if (model.menu === null) {
                if (this.menu === null) this.topMouseMenu(s, host);
                else this.drawMenu(s, host);
            }
        }
        this.click = 0;
    }

    /**
     * drawDialogTrade (:4143) and drawDialogDuel: the screen's untitled menu (menuTrade, menuDuel: font 1) takes a click
     * on one of its lines first, the screen the rest; a right click on an item opens the menu the screen filled.
     */
    private drawExchange(f: Frame): void {
        const {s, model} = f;
        const lineHeight = s.fontHeight(1) + 1;
        const open = this.screenMenu;
        if (open !== null && this.click !== 0) {
            const chosen = untitledLineAt(open, this.pointer, lineHeight);
            if (chosen >= 0) {
                this.screenMenu = null;
                const command = open.entries[chosen].command;
                if (command !== null) f.host.command(command);
                this.click = 0;
            }
        }
        this.entries = [];
        f.click = this.click;
        if (model.trade !== null) this.trade.draw(f);
        else this.duel.draw(f);
        if (f.click === 2 && this.entries.length > 0) {
            // Placed as the client places it on its 512 × 346 screen (:4237-4253).
            const o = exchangeOrigin(s);
            const left = o.x - 22;
            const top = o.y - 36;
            const width = Math.max(...this.entries.map((e) => 5 + s.stringWidth(1, `${e.label} ${e.actor}`)));
            const height = this.entries.length * lineHeight;
            let x = this.pointer.x - Math.trunc(width / 2);
            let y = this.pointer.y - 7;
            if (x < left) x = left;
            if (y < top) y = top;
            if (y + height > top + 315) y = top + 315 - height;
            if (x + width > left + 510) x = left + 510 - width;
            this.screenMenu = {x, y, width, entries: this.entries};
        }
        const menu = this.screenMenu;
        if (menu === null) return;
        const height = menu.entries.length * lineHeight;
        const {x: mx, y: my} = this.pointer;
        if (mx < menu.x - 10 || my < menu.y - 10 || mx > menu.x + menu.width + 10 || my > menu.y + height + 10) {
            this.screenMenu = null;
            return;
        }
        s.drawBoxAlpha(menu.x, menu.y, menu.width, height, 0xd0d0d0, 160);
        let lineY = lineHeight + menu.y - 3;
        for (const e of menu.entries) {
            const over = menu.x < mx && my > 3 + lineY - lineHeight && my < 3 + lineY && menu.x + menu.width > mx;
            s.drawString(`${e.label} ${e.actor}`, menu.x + 2, lineY, over ? 0xffff00 : 0xffffff, 1);
            lineY += lineHeight;
        }
    }

    /** handleTabUIClick (:14111): hovering an icon opens its panel; leaving the panel's box closes it. */
    private handleTabHover(w: number, equipmentTab: boolean): void {
        const {x, y} = this.pointer;
        const tabs = [INVENTORY_TAB, MINIMAP_TAB, STATS_TAB, MAGIC_TAB, FRIENDS_TAB, OPTIONS_TAB];
        if (this.showUiTab === 0) {
            for (let i = 0; i < tabs.length; i++) {
                if (x >= w - 35 - 33 * i && x < w - 3 - 33 * i && y >= 3 && y < 35) this.showUiTab = tabs[i];
            }
        } else {
            for (let i = 0; i < tabs.length; i++) {
                if (x >= w - 35 - 33 * i && x < w - 3 - 33 * i && y >= 3 && y < 26) this.showUiTab = tabs[i];
            }
        }
        if (this.showUiTab === INVENTORY_TAB && inventoryTabCloses(w, x, y, equipmentTab)) this.showUiTab = 0;
        if (this.showUiTab === STATS_TAB && (w - 199 > x || y > 324)) this.showUiTab = 0;
        if (this.showUiTab === MAGIC_TAB && (w - 199 > x || y > 240)) this.showUiTab = 0;
        if ((this.showUiTab === MINIMAP_TAB || this.showUiTab === FRIENDS_TAB) && (w - 199 > x || y > 240)) {
            this.showUiTab = 0;
        }
        if (this.showUiTab === OPTIONS_TAB && (w - 199 > x || y > 325)) this.showUiTab = 0;
    }

    private add(label: string, actor: string, priority: number, command: Command | null): void {
        this.entries.push({label, actor, priority, command});
    }

    /** drawUiTab1 (:8135): the inventory, without the equipment tab. */
    private drawInventory(s: Surface, a: StockAssets, model: GuiModel, menu: boolean): void {
        const left = s.width - 248;
        s.drawSprite(a.gui("GUI:1"), left, 3);
        drawInventoryGrid(s, a, model, left, 36);
        if (!menu) return;
        const index = inventorySlotAt(model, s.width, this.pointer.x, this.pointer.y, 36);
        if (index !== -1) inventoryMenu(model, index, (l, actor, p, c) => this.add(l, actor, p, c));
    }

    /** drawUiTabPlayerInfo (:11062), with the realm's flags. */
    private drawStats(s: Surface, a: StockAssets, model: GuiModel): void {
        const flags = model.flags;
        const x = s.width - 199;
        const y = 36;
        s.drawSprite(a.gui("GUI:3"), x - 49, 3);
        const width = 196;
        const height = flags.expInfo ? 275 : 262;
        const light = rgb(220, 220, 220);
        const dark = rgb(160, 160, 160);
        s.drawBoxAlpha(x, y, width / 2, 24, this.playerInfoSubTab === 0 ? light : dark, 128);
        s.drawBoxAlpha(x + width / 2, y, width / 2, 24, this.playerInfoSubTab === 0 ? dark : light, 128);
        s.drawBoxAlpha(x, 24 + y, width, height - 12, light, 128);
        s.drawLineHoriz(x, y + 24, width, 0);
        s.drawLineVert(x + width / 2, y, 0, 24);
        s.drawStringCentered("Stats", x + width / 4, y + 16, 0, 4);
        s.drawStringCentered("Quests", x + width / 4 + width / 2, y + 16, 0, 4);
        const {x: mouseX, y: mouseY} = this.pointer;
        if (this.playerInfoSubTab === 0) {
            const names = skillNames(flags);
            const skillCount = names.short.length;
            const stats = model.stats;
            const heightMargin = 72;
            let yOffset = heightMargin + 13;
            let xOffset = x + 5;
            let hovered = -1;
            const leftColLength = Math.floor(skillCount / 2);
            const rightColLength = skillCount - leftColLength;
            s.drawString("Skills", xOffset, heightMargin, 0xffff00, 3);
            if (mouseX >= xOffset && mouseX <= x + 196) {
                if (mouseY >= heightMargin - 13 && mouseY <= heightMargin + 13 * leftColLength - 2) {
                    const column = mouseX > xOffset + width / 2 - 10 ? 1 : 0;
                    const row = Math.floor((mouseY - heightMargin + 13) / 13);
                    hovered = (leftColLength + 1) * column + row - 1;
                    if (!(hovered >= 0 && hovered <= skillCount - 1)) hovered = -1;
                }
            }
            for (let i = 0; i < skillCount; i++) {
                const current = stats?.current[i] ?? 0;
                const base = stats?.base[i] ?? 0;
                s.drawString(
                    `${names.short[i]}:@yel@${current}/${base}`,
                    xOffset,
                    yOffset,
                    hovered === i ? 0xff0000 : 0xffffff,
                    1,
                );
                yOffset += 13;
                if (i + 1 === leftColLength) {
                    xOffset += width / 2 - 10;
                    yOffset = heightMargin;
                }
            }
            if (leftColLength !== rightColLength) xOffset = x + 5;
            s.drawString(`Quest Points:@yel@${model.questPoints ?? 0}`, xOffset, yOffset, 0xffffff, 1);
            if (flags.fatigue) {
                if (xOffset === x + 5) {
                    xOffset += width / 2 - 10;
                } else {
                    yOffset += 13;
                    xOffset = x + 5;
                }
                s.drawString(`Fatigue: @yel@${model.fatigue ?? 0}%`, xOffset, yOffset, 0xffffff, 1);
            }
            yOffset += 20;
            s.drawString("Equipment Status", 5 + x, yOffset, 0xffff00, 3);
            yOffset += 13;
            const equipment = model.equipmentStats ?? [0, 0, 0, 0, 0];
            for (let i = 0; i < 3; i++) {
                s.drawString(`${EQUIPMENT_STAT_NAMES[i]}:@yel@${equipment[i]}`, 5 + x, yOffset, 0xffffff, 1);
                if (i < 2) {
                    s.drawString(
                        `${EQUIPMENT_STAT_NAMES[i + 3]}:@yel@${equipment[i + 3]}`,
                        width / 2 + x + 25,
                        yOffset,
                        0xffffff,
                        1,
                    );
                }
                yOffset += 13;
            }
            yOffset -= 2;
            s.drawLineHoriz(x, yOffset - 7, width, 0);
            let line = yOffset + 8;
            if (hovered === -1) {
                s.drawString("Overall levels", x + 5, line, 0xffff00, 1);
                line += 12;
                let total = 0;
                let totalXp = 0;
                for (let i = 0; i < skillCount; i++) {
                    totalXp += stats?.xp[i] ?? 0;
                    total += stats?.base[i] ?? 0;
                }
                if (flags.expInfo) {
                    s.drawString(`Total xp: ${totalXp}`, 5 + x, line, 0xffffff, 1);
                    line += 12;
                }
                s.drawString(`Skill total: ${total}`, 5 + x, line, 0xffffff, 1);
                line += 12;
                s.drawString(`Combat level: ${model.combatLevel ?? 0}`, 5 + x, line, 0xffffff, 1);
                if (flags.featuresSleep && !flags.fatigue) {
                    s.drawString("Exp gain on", 124 + x, yOffset + 8, 0x00ff00, 1);
                }
            } else {
                s.drawString(`${names.long[hovered]} skill`, 5 + x, line, 0xffff00, 1);
                line += 12;
                const table = experienceTable(flags.levelLimit);
                const xp = stats?.xp[hovered] ?? 0;
                let next = table[0];
                for (let level = 0; level < flags.levelLimit - 1; level++) {
                    if (table[level] <= xp) next = table[level + 1];
                }
                s.drawString(`Total xp: ${xp}`, 5 + x, line, 0xffffff, 1);
                line += 12;
                s.drawString(`Next level at: ${next}`, 5 + x, line, 0xffffff, 1);
                if (flags.expInfo) {
                    line += 12;
                    s.drawString(`Xp to next level: ${next - xp}`, 5 + x, line, 0xffffff, 1);
                }
            }
        } else {
            const entries = ["@whi@Quest-list (green=completed)"];
            for (const q of model.quests ?? []) {
                const colour = q.stage < 0 ? "@gre@" : q.stage > 0 && flags.questStartedIndicator ? "@yel@" : "@red@";
                entries.push(colour + q.name);
            }
            drawScrollingList(
                s,
                {x, y: 24 + y, width: 196, height: 251, font: 1, alternativeColour: true},
                entries,
                this.questList,
                this.pointer,
                a.gui("GUIutil:0"),
                a.gui("GUIutil:1"),
            );
        }
        const rx = mouseX - (s.width - 199);
        const ry = mouseY - 36;
        if (rx >= 0 && ry >= 0 && rx < width && ry < height && ry <= 24 && this.click === 1) {
            if (rx < 98) this.playerInfoSubTab = 0;
            else if (rx > 98) this.playerInfoSubTab = 1;
        }
    }

    /** Whether the inventory holds `count` of rune `id`, or a staff in hand stands in for it (hasRunes, :14407). */
    private hasRunes(model: GuiModel, id: number, count: number): boolean {
        const staves: Record<number, number[]> = {31: [197, 615, 682], 32: [102, 616, 683], 33: [101, 617, 684]};
        staves[34] = [103, 618, 685];
        const held = staves[id] as number[] | undefined;
        if (held?.some((staff) => model.inventory.some((s) => s.id === staff && s.wielded)) === true) return true;
        return inventoryCount(model, id) >= count;
    }

    /** drawUiTabMagic (:8867): the spells and the prayers. */
    private drawMagic(s: Surface, a: StockAssets, model: GuiModel, host: GuiHost): void {
        const x = s.width - 199;
        const y = 36;
        s.drawSprite(a.gui("GUI:4"), x - 49, 3);
        const width = 196;
        const light = rgb(220, 220, 220);
        const dark = rgb(160, 160, 160);
        s.drawBoxAlpha(x, y, width / 2, 24, this.magicOrPrayerList === 0 ? light : dark, 128);
        s.drawBoxAlpha(width / 2 + x, y, width / 2, 24, this.magicOrPrayerList === 0 ? dark : light, 128);
        s.drawBoxAlpha(x, y + 24, width, 90, light, 128);
        s.drawBoxAlpha(x, 114 + y, width, 68, dark, 128);
        s.drawLineHoriz(x, 24 + y, width, 0);
        s.drawLineVert(x + width / 2, y, 0, 24);
        s.drawLineHoriz(x, y + 113, width, 0);
        s.drawStringCentered("Magic", width / 4 + x, 16 + y, 0, 4);
        s.drawStringCentered("Prayers", x + width / 4 + width / 2, 16 + y, 0, 4);
        const box = {x, y: 24 + y, width: 196, height: 90, font: 1, alternativeColour: true};
        const up = a.gui("GUIutil:0");
        const down = a.gui("GUIutil:1");
        const current = model.stats?.current ?? [];
        const base = model.stats?.base ?? [];
        let selected: number;
        if (this.magicOrPrayerList === 0) {
            const spells: SpellDef[] = model.flags.equipmentTab ? a.defs.spellsEquipmentTab : a.defs.spells;
            const entries = spells.map((spell) => {
                let colour = "@yel@";
                for (const [rune, count] of spell.runes) {
                    if (!this.hasRunes(model, rune, count)) {
                        colour = "@whi@";
                        break;
                    }
                }
                if (spell.level > (current[6] ?? 0)) colour = "@bla@";
                return `${colour}Level ${spell.level}: ${spell.name}`;
            });
            selected = drawScrollingList(s, box, entries, this.magicList, this.pointer, up, down);
            if (selected !== -1) {
                const spell = spells[selected];
                s.drawString(`Level ${spell.level}: ${spell.name}`, 2 + x, y + 124, 0xffff00, 1);
                s.drawString(spell.description, 2 + x, 136 + y, 0xffffff, 0);
                spell.runes.forEach(([rune, count], i) => {
                    const art = a.item(rune);
                    if (art !== null) s.drawSprite(art.sprite, 2 + x + i * 44, y + 150);
                    const colour = this.hasRunes(model, rune, count) ? "@gre@" : "@red@";
                    s.drawString(
                        `${colour}${inventoryCount(model, rune)}/${count}`,
                        2 + x + i * 44,
                        y + 150,
                        0xffffff,
                        1,
                    );
                });
            } else {
                s.drawString("Point at a spell for a description", x + 2, y + 124, 0, 1);
            }
        } else {
            const prayers = a.defs.prayers;
            const entries = prayers.map((p, i) => {
                let colour = "@whi@";
                if (p.level > (base[5] ?? 0)) colour = "@bla@";
                if (model.prayersOn[i]) colour = "@gre@";
                return `${colour}Level ${p.level}: ${p.name}`;
            });
            selected = drawScrollingList(s, box, entries, this.magicList, this.pointer, up, down);
            if (selected === -1) {
                s.drawString("Point at a prayer for a description", x + 2, y + 124, 0, 1);
            } else {
                const p = prayers[selected];
                s.drawStringCentered(`Level ${p.level}: ${p.name}`, x + width / 2, y + 130, 0xffff00, 1);
                s.drawStringCentered(p.description, x + width / 2, 145 + y, 0xffffff, 0);
                s.drawStringCentered(`Drain rate: ${p.drain}`, x + width / 2, 160 + y, 0, 1);
            }
        }
        const rx = this.pointer.x - (s.width - 199);
        const ry = this.pointer.y - 36;
        if (rx < 0 || ry < 0 || rx >= 196 || ry >= 182 || this.click !== 1) return;
        if (ry <= 24) {
            if (rx < 98 && this.magicOrPrayerList === 1) {
                this.magicOrPrayerList = 0;
                this.prayerScroll = this.magicList.scroll;
                this.magicList.scroll = this.magicScroll;
            } else if (rx > 98 && this.magicOrPrayerList === 0) {
                this.magicOrPrayerList = 1;
                this.magicScroll = this.magicList.scroll;
                this.magicList.scroll = this.prayerScroll;
            }
        } else if (selected !== -1) {
            if (this.magicOrPrayerList === 0) host.command({kind: "cast_spell", spell: selected});
            else host.command({kind: "prayer", prayer: selected, on: !model.prayersOn[selected]});
        }
    }

    /**
     * createTopMouseMenu (:2509): the line at the top left naming the first entry, the first entry on a left click and
     * the menu on a right click.
     */
    private topMouseMenu(s: Surface, host: GuiHost): void {
        const entries = [...this.entries].sort((p, q) => p.priority - q.priority);
        if (entries.length === 0) return;
        const first = entries.findIndex((e) => e.actor.length > 0);
        let line = first === -1 ? null : `${entries[first].actor}: @whi@${entries[0].label}`;
        if (entries.length === 2 && line !== null) line += "@whi@ / 1 more option";
        if (entries.length > 2 && line !== null) line += `@whi@ / ${entries.length - 1} more options`;
        if (line !== null) s.drawString(line, 6, 14, 0xffff00, 1);
        if (this.click === 1) {
            const command = entries[0].command;
            if (command !== null) host.command(command);
        } else if (this.click === 2) {
            const width = menuWidth(s, entries, this.menuFont);
            const height = (entries.length + 1) * (s.fontHeight(this.menuFont) + 1);
            let x = this.pointer.x - Math.trunc(width / 2);
            let y = this.pointer.y - 7;
            if (x < 0) x = 0;
            if (y < 0) y = 0;
            if (y + height > s.height - 19) y = s.height - 19 - height;
            if (width + x > s.width - 2) x = s.width - 2 - width;
            this.menu = {x, y, entries};
        }
    }

    /** drawMenu (:6364) and Menu.process (orsc/graphics/gui/Menu.java:299), titled "Choose option", font 1. */
    private drawMenu(s: Surface, host: GuiHost): void {
        const menu = this.menu;
        if (menu === null) return;
        const {x: mx, y: my} = this.pointer;
        const width = menuWidth(s, menu.entries, this.menuFont);
        const lineHeight = s.fontHeight(this.menuFont) + 1;
        const height = (menu.entries.length + 1) * lineHeight;
        if (this.click !== 0) {
            const chosen = this.menuLineAt(menu, width, lineHeight);
            const command = chosen >= 0 ? menu.entries[chosen].command : null;
            if (command !== null) host.command(command);
            this.menu = null;
            return;
        }
        if (!(menu.x - 10 <= mx && menu.y - 10 <= my && width + menu.x + 10 >= mx && my <= 10 + menu.y + height)) {
            this.menu = null;
            return;
        }
        s.drawBoxAlpha(menu.x, menu.y, width, height, 0xd0d0d0, 160);
        let lineY = lineHeight + menu.y - 3;
        s.drawString("Choose option", 2 + menu.x, lineY, 0xffff, this.menuFont);
        lineY += lineHeight;
        for (const e of menu.entries) {
            const over = menu.x < mx && my > 3 + lineY - lineHeight && my < 3 + lineY && menu.x + width > mx;
            s.drawString(`${e.label} ${e.actor}`, menu.x + 2, lineY, over ? 0xffff00 : 0xffffff, this.menuFont);
            lineY += lineHeight;
        }
    }

    private menuLineAt(menu: {x: number; y: number; entries: MenuEntry[]}, width: number, lineHeight: number): number {
        const {x: mx, y: my} = this.pointer;
        let lineY = lineHeight + menu.y - 3 + lineHeight;
        for (let i = 0; i < menu.entries.length; i++) {
            if (menu.x < mx && my > 3 + lineY - lineHeight && my < 3 + lineY && menu.x + width > mx) return i;
            lineY += lineHeight;
        }
        return -1;
    }

    /**
     * The bank (com/openrsc/interfaces/misc/BankInterface.java), with the search, the values and the memory of §13.5.
     */
    private drawBank(s: Surface, a: StockAssets, model: GuiModel, host: GuiHost): void {
        const bank = model.bank;
        if (bank === null) return;
        if (model.flags.customBanks) drawCustomBankScreen(s, a, model, bank, this, host);
        else drawBankScreen(s, a, model, bank, this, host);
    }
}

/** The line of an untitled menu under the pointer (Menu.process, orsc/graphics/gui/Menu.java:299), or -1. */
function untitledLineAt(
    menu: {x: number; y: number; width: number; entries: MenuEntry[]},
    p: Pointer,
    lineHeight: number,
): number {
    let lineY = lineHeight + menu.y - 3;
    for (let i = 0; i < menu.entries.length; i++) {
        if (menu.x < p.x && p.y > 3 + lineY - lineHeight && p.y < 3 + lineY && menu.x + menu.width > p.x) return i;
        lineY += lineHeight;
    }
    return -1;
}

/** Menu.calculateMenuWidth (orsc/graphics/gui/Menu.java:151). */
function menuWidth(s: Surface, entries: MenuEntry[], font: number): number {
    let width = 5 + s.stringWidth(font, "Choose option");
    for (const e of entries) width = Math.max(width, 5 + s.stringWidth(font, `${e.label} ${e.actor}`));
    return width;
}

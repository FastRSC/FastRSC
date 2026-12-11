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
import {ChatBox, GAME, INVENTORY, lineMenu} from "./chatBox.ts";
import {combatStyleWidth, CombatStyleMenu, MessageBox, OptionMenu} from "./dialogs.ts";
import type {Frame, GuiEffect, GuiHost} from "./screen.ts";
import {ShopScreen} from "./shop.ts";
import {DuelScreen, exchangeOrigin, TradeScreen} from "./exchange.ts";
import {FriendsTab, OptionsTab} from "./social.ts";
import {optionBytes} from "./customSettings.ts";
import {PartyWindow} from "./partyWindow.ts";
import {PartySetup} from "./partySetup.ts";
import {OPTION, OPTION_DEFAULTS} from "../own/client.ts";
import {
    hasRunes,
    inventoryCount,
    type ClientOptions,
    type Command,
    type GuiModel,
    type InvSlot,
    type MenuEntry,
    type SleepScreen,
} from "./model.ts";
import {drawScrollingList, type ListScroll, type Pointer} from "./panel.ts";
import {addDelayedIgnore, addToList, type PartyPromptCommand, Prompts} from "./prompts.ts";
import {muteRank, ReportAbuse} from "./reportAbuse.ts";
import {SleepScreenUi} from "./sleep.ts";
import {rgb, type Sprite, type Surface} from "./surface.ts";
import {sortMenu} from "../play/worldMenu.ts";
import {drawWildernessLevel, WildWarning, wildernessDepth} from "./wilderness.ts";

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

/** The click cross's four frames, six steps of the client's 20-ms loop each (:12435-12439). */
const CROSS_MS = 480;
/** The most entries a menu keeps (:2519-2522). */
const MENU_MAX = 20;
/** MenuItemAction.CANCEL's priority. */
const CANCEL_PRIORITY = 4000;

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
    /** The click cross (mouseWalkX and Y, mouseClickXStep): where, its colour, and when it started (ms). */
    private cross: {x: number; y: number; yellow: boolean; at: number} | null = null;
    /**
     * The page plays this character: the input boxes, the chat box, the sleep screen and the combat style menu are
     * drawn, and the option menu and the message box close as their click is sent, as the client closes them.
     */
    playing = false;
    /** The on-screen keyboard is up (touch): the Android client's boxes move up out of its way. */
    keyboardShown = false;
    /** The frame's time, ms, for the chat box's lines and labels. */
    now = 0;
    /** The sleeping word's image, decoded by the page. */
    sleepSprite: Sprite | null = null;
    random: () => number = Math.random;
    readonly prompts = new Prompts();
    readonly chat = new ChatBox();
    readonly report = new ReportAbuse();
    readonly sleep = new SleepScreenUi();
    readonly wildWarning = new WildWarning();
    readonly partyWindow = new PartyWindow();
    readonly partySetup = new PartySetup();
    /** C_SIDE_MENU_OVERLAY: as packet 240 last set it, F2 and `::overlay` toggling it (ORSCApplet.java:796). */
    overlay = false;
    /** lastMouseButtonDown: the button last pressed (PC_Client orsc/ORSCApplet.java:604). */
    private lastButton = 0;
    private overlayFrom: ClientOptions | null = null;
    /** The chat list's entry this frame's click fell on, which the line menus read once the tabs are done. */
    private listClicked: {sender: string | null; formerName: string | null} | null = null;
    private readonly combatMenu = new CombatStyleMenu();
    /** The option menu answered and the message box closed, hidden until the server sends another. */
    private answered: GuiModel["menu"] = null;
    private closedBox: GuiModel["box"] = null;

    /** The prompt's last withdrawal, which the custom bank's menu offers (BankUi). */
    get lastXAmount(): number {
        return this.prompts.lastXAmount;
    }

    /** Whether the click cross is still drawn at `now`, so the page draws frames for it. */
    animating(now: number): boolean {
        return (this.cross !== null && now - this.cross.at < CROSS_MS) || this.partyWindow.animating(now);
    }

    /** C_MENU_SIZE as last drawn: packet 240's, else the Android client's own, 3 (osConfig.java:14). */
    private menuSize = OPTION_DEFAULTS[OPTION.fontSize];

    /** The right-click menu's font: on touch the Android client's C_MENU_SIZE, which drawGame takes each frame (:4981-4983). */
    get menuFont(): number {
        return this.touch ? this.menuSize : 1;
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

    /** The open right-click menu's entries, each with the client pixel in the middle of its line. */
    menuLines(s: Surface): {label: string; actor: string; x: number; y: number}[] {
        const menu = this.menu;
        if (menu === null) return [];
        const width = menuWidth(s, menu.entries, this.menuFont);
        const lineHeight = s.fontHeight(this.menuFont) + 1;
        return menu.entries.map((e, i) => ({
            label: e.label,
            actor: e.actor,
            x: menu.x + Math.trunc(width / 2),
            y: menu.y + Math.trunc(((3 + 2 * i) * lineHeight) / 2),
        }));
    }

    /** Whether the pointer at `x`, `y` is on the GUI, which then takes it from the map. */
    wantsPointer(width: number, x: number, y: number, model: GuiModel, height = Infinity): boolean {
        if (this.playing) {
            if (model.sleep !== null || this.prompts.prompt !== null || this.report.state !== 0) return true;
            model = this.visible(model);
            if (this.warning(model)) return true;
            // The option menu takes a click anywhere (:3754-3785), as the chat box's tabs take theirs.
            if (model.menu !== null || this.chat.onTabs({height}, y)) return true;
            if (this.inListCorner(height, x, y)) return true;
            if (model.combat && x > 7 && x < 7 + combatStyleWidth(this.touch) && y > 15 && y < 115) return true;
        }
        if (this.menu !== null || this.screenMenu !== null) return true;
        if (model.box !== null || model.bank !== null || model.shop !== null) return true;
        if (this.partySetup.visible) return true;
        if (model.trade !== null || model.duel !== null) return true;
        // The option menu takes a click anywhere in the client; here only on its lines, so the map stays usable.
        const lines = this.optionLines;
        if (model.menu !== null && lines !== null && x < lines.width && y < lines.height) return true;
        if (this.showUiTab !== 0) return true;
        if (this.touch && keyboardButtonAt(width, x, y)) return true;
        if (model.party && height !== Infinity && this.partyWindow.onHeader(width, height, x, y)) return true;
        return x >= width - 200 && x < width - 3 && y >= 3 && y < 35;
    }

    /** Whether a menu or a panel is open, which Escape closes. */
    anythingOpen(): boolean {
        return this.menu !== null || this.screenMenu !== null || this.showUiTab !== 0;
    }

    /** A key pressed, which an open screen takes (the option menu's numbers): whether it took it. */
    key(key: string, s: Surface, a: StockAssets, model: GuiModel, host: GuiHost): boolean {
        if (this.playing) {
            model = this.visible(model);
            host = this.hostFor(s, a, model, host);
        }
        if (model.menu === null || model.box !== null || model.bank !== null || model.shop !== null) return false;
        const f: Frame = {s, a, model, host, pointer: this.pointer, click: 0, menu: () => undefined};
        return this.optionMenu.key(key, f);
    }

    /**
     * A key while the page plays (handleKeyPress, :12557-12650): the sleep screen's word, else an input box's, else the
     * option menu's numbers, else the chat line's. Whether one took it.
     */
    typePlaying(key: string, s: Surface, a: StockAssets, model: GuiModel, host: GuiHost): boolean {
        if (model.sleep !== null) return this.sleep.key(key, (word) => host.command({kind: "sleep_word", word}));
        if (this.report.key(key)) return true;
        const own = this.hostFor(s, a, this.visible(model), host);
        if (this.prompts.key(key, model, (c) => own.command(c))) return true;
        if (this.partySetup.key(key)) return true;
        if (this.key(key, s, a, model, host)) return true;
        const typing = key.length === 1 || key === "Backspace" || key === "Enter";
        if (!typing && key !== "PageUp" && key !== "PageDown") return false;
        const overlay = () => {
            this.overlay = !this.overlay;
        };
        this.chat.key(key, model.flags, {command: (c) => host.command(c), openUrl: (u) => host.openUrl?.(u), overlay});
        return true;
    }

    /**
     * A key on the page (ORSCApplet.keyPressed, :786-836, and handleKeyPress, :12557-12650): while the page plays
     * every typed key is the client's, so `B` and `/` type into the chat line as any letter does; watching, they are the
     * map's (the bank as last banked, the custom bank's search). Whether the GUI took it.
     */
    pageKey(key: string, s: Surface, a: StockAssets, model: GuiModel, host: GuiHost, bankMemory: () => void): boolean {
        const bank = model.bank;
        if (bank !== null && this.bankSearchFocused) {
            if (key === "Escape" || key === "Enter") this.bankSearchFocused = false;
            else if (key === "Backspace") this.bankSearch = this.bankSearch.slice(0, -1);
            else if (key.length === 1 && this.bankSearch.length < 30) this.bankSearch += key;
            else return false;
            return true;
        }
        if (this.playing && this.typePlaying(key, s, a, model, host)) return true;
        if (this.key(key, s, a, model, host)) return true;
        if (key === "Escape" && this.anythingOpen()) {
            this.closeAll();
            return true;
        }
        if (key === "Escape" && bank?.memory === true) {
            bankMemory();
            return true;
        }
        if (this.playing) return false;
        if (key === "/" && bank !== null) {
            this.bankSearchFocused = true;
            return true;
        }
        if ((key === "b" || key === "B") && (bank === null || bank.memory)) {
            bankMemory();
            return true;
        }
        return false;
    }

    closeAll(): void {
        this.closeMenu();
        this.showUiTab = 0;
    }

    /** topMouseMenuVisible put down: the right-click menu closed, the panel under it left open. */
    closeMenu(): void {
        this.menu = null;
        this.screenMenu = null;
    }

    /** What a command did to the GUI as the client handles it: a tab opened or closed, the click cross at the pointer. */
    effect(e: GuiEffect): void {
        if (e.tab !== undefined) this.showUiTab = e.tab;
        if (e.cross)
            this.cross = {x: this.pointer.x, y: this.pointer.y, yellow: e.cross === "yellow", at: performance.now()};
    }

    /** The model with the option menu and the message box this GUI closed hidden. */
    private visible(model: GuiModel): GuiModel {
        if (model.menu !== this.answered) this.answered = null;
        if (model.box !== this.closedBox) this.closedBox = null;
        const menu = this.answered !== null ? null : model.menu;
        const box = this.closedBox !== null ? null : model.box;
        return menu === model.menu && box === model.box ? model : {...model, menu, box};
    }

    /**
     * The host while the page plays: an amount of X, the friend and ignore lines and a friend's line open their boxes
     * in place of sending, as "Report abuse" opens the report form; a name for the friend or ignore list is checked as
     * addFriend and addIgnore check it; an answer or a box's close hides what sent it; an item's examine shows its
     * description (:13224-13234) and a drop says so (:13419-13461).
     */
    private hostFor(s: Surface, a: StockAssets, model: GuiModel, host: GuiHost): GuiHost {
        const say = (text: string, type: number) => this.chat.local(text, type, this.now, model.options);
        return {
            num: (n) => host.num(n),
            chatTab: (tab) => host.chatTab?.(tab),
            openUrl: (url) => host.openUrl?.(url),
            world: (add, touch) => host.world?.(add, touch),
            command: (c) => {
                if (this.prompts.open(c, {s})) return;
                if (c.kind === "report") {
                    this.report.open(c.name);
                    return;
                }
                if (c.kind === "friend_add_name" || c.kind === "ignore_add_name") {
                    const out = addToList(c.kind === "friend_add_name" ? "friend" : "ignore", c.name, model);
                    if (typeof out === "string") say(out, GAME);
                    else if (out !== null) host.command(out);
                    return;
                }
                if (c.kind === "ignore_delayed") {
                    const out = addDelayedIgnore(c.name, model);
                    if (typeof out === "string") say(out, GAME);
                    else if (out !== null) host.command(out);
                    return;
                }
                if (c.kind === "answer") this.answered = model.menu;
                if (c.kind === "box_close") this.closedBox = model.box;
                if (c.kind === "inv_examine") say(a.description(c.id, c.noted, model.flags.certAsNotes), GAME);
                host.command(c);
                const dropped = droppedName(c, model);
                if (dropped !== null) say(`Dropping ${dropped}`, INVENTORY);
            },
        };
    }

    /** The wilderness warning is up, in drawUi's place for the screens and the tabs (:7524, :7587-7589). */
    private warning(model: GuiModel): boolean {
        return this.playing && model.box === null && this.wildWarning.state === 1;
    }

    /** One frame: the GUI drawn into `s` from `model`, the pointer's moves and this frame's click handled. */
    draw(s: Surface, a: StockAssets, model: GuiModel, host: GuiHost): void {
        if (this.click !== 0) this.lastButton = this.click;
        this.menuSize = optionBytes(model)[OPTION.fontSize];
        s.clear();
        s.resetBounds();
        const cross = this.cross;
        if (cross !== null) {
            const step = Math.trunc((performance.now() - cross.at) / (CROSS_MS / 4));
            if (step < 4) s.drawSprite(a.gui(`GUI:${(cross.yellow ? 11 : 15) + step}`), cross.x - 8, cross.y - 8);
            else this.cross = null;
        }
        const depth = model.at === null ? null : wildernessDepth(model.at.x, model.at.z);
        if (this.playing) {
            model = this.visible(model);
            host = this.hostFor(s, a, model, host);
            this.chat.note(model.messages, this.now, model.options);
            if (model.options !== this.overlayFrom) {
                this.overlayFrom = model.options;
                this.overlay = model.options?.sideMenu ?? false;
            }
            this.listClicked = null;
            if (model.sleep !== null) {
                this.drawSleeping(s, a, model, model.sleep, host);
                return;
            }
            this.sleep.reset();
            if (depth !== null) {
                drawWildernessLevel(s, a, depth);
                this.wildWarning.note(depth);
            }
            // The tabs' row takes a left click (:12197-12231), the Report Abuse tab opening the form (:12224-12229).
            if (this.click === 1 && this.chat.onTabs(s, this.pointer.y)) {
                const tab = this.chat.click(s, this.pointer.x, this.pointer.y, model.flags);
                if (tab === "report") this.report.open("");
                else if (tab !== null) host.chatTab?.(tab);
                this.click = 0;
            }
            this.drawOverlay(s, model);
            this.chat.drawLines(s, this.now, this.touch && this.keyboardShown);
            // The open list takes the click before its corner swallows it (:12233-12248).
            const listed = this.chat.drawList(s, this.pointer, this.click, a.gui("GUIutil:0"), a.gui("GUIutil:1"));
            if (listed !== null && (this.click === 2 || (this.oneButton(model) && this.click === 1))) {
                this.listClicked = listed;
            }
            if (this.inListCorner(s.height, this.pointer.x, this.pointer.y)) this.click = 0;
            this.chat.drawTabs(s, a, model.flags, this.now);
        } else if (depth !== null) {
            drawWildernessLevel(s, a, depth);
        }
        // The party's setup takes the mouse as its panel's handleMouse does (:12241-12242); then mainComponent takes its
        // click and the button held (:12344-12349), but for the bank's.
        this.partySetup.note(model);
        this.partySetup.handleMouse(this.pointer.x, this.pointer.y, this.pointer.down, this.click);
        const openSetup = () => {
            this.partySetup.open(model);
            this.showUiTab = 0;
        };
        if (
            this.partyWindow.input(s.width, s.height, model, this.pointer, this.click, openSetup) &&
            model.bank === null
        ) {
            this.click = 0;
            this.pointer.down = 0;
        }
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
        // drawUi (:7504): mainComponent first (:7510), the party window in it; then the message box, else the first screen
        // open, the party's setup after the bank (:7535-7536), else the tabs with the option menu over them; the amount
        // prompt over the screen, which takes no click while it is open (:3085, :3844, :4152) but for the party's setup,
        // which takes its own first; a social box in place of the tabs (:7571-7576).
        this.partyWindow.draw(s, a, model, this.pointer, this.now);
        const warning = this.warning(model);
        const party = !warning && model.box === null && model.bank === null && this.partySetup.visible;
        const screen = !warning && (model.box !== null || model.bank !== null || (!party && model.shop !== null));
        const exchange = !warning && !screen && !party && (model.trade !== null || model.duel !== null);
        if (!exchange) this.screenMenu = null;
        const prompt = this.playing ? this.prompts.prompt : null;
        let held = this.click;
        if (party) {
            this.menu = null;
            if (this.showUiTab === 0 && (this.pointer.wheel ?? 0) !== 0) {
                this.partySetup.wheel(this.pointer.wheel ?? 0);
                this.pointer.wheel = 0;
            }
            f.click = held;
            const ui = {
                promptOpen: prompt?.kind === "amount",
                prompt: (lines: readonly string[], command: PartyPromptCommand, focused: boolean) =>
                    this.prompts.ask(lines, command, focused, {s}),
                closeTab: () => {
                    this.showUiTab = 0;
                },
                touch: this.touch,
            };
            this.partySetup.draw(f, ui, model);
            held = f.click;
            this.click = held;
        }
        if (prompt?.kind === "amount") this.click = 0;
        f.click = this.click;
        if (warning) {
            this.wildWarning.draw(s, this.pointer.x, this.pointer.y, held);
            this.click = 0;
        } else if (exchange) {
            this.menu = null;
            this.showUiTab = 0;
            this.drawExchange(f);
        } else if (screen) {
            this.menu = null;
            this.showUiTab = 0;
            if (model.box !== null) this.messageBox.draw(f);
            else if (model.bank !== null) this.drawBank(s, a, model, host);
            else this.shop.draw(f);
        }
        if (prompt?.kind === "amount") {
            f.click = warning ? 0 : held;
            this.prompts.drawAmount(f);
            this.click = f.click;
        }
        if (warning) {
            // drawUi's var2 stays false: no option menu, combat style menu, tabs or right-click menu (:7593-7712).
        } else if (party) {
            // drawUi's var2 stays false: no option menu, combat style menu, tabs or right-click menu (:7593-7712).
        } else if (this.playing && !exchange && !screen && this.report.state !== 0) {
            this.menu = null;
            this.showUiTab = 0;
            const rank = muteRank(model.group);
            this.report.serverName = model.flags.serverName;
            const {x, y} = this.pointer;
            this.click = this.report.draw(s, x, y, this.click, rank, (c) => host.command(c));
        } else if (prompt !== null && prompt.kind !== "amount") {
            this.menu = null;
            this.showUiTab = 0;
            f.click = this.click;
            this.prompts.drawSocial(f, this.touch && this.keyboardShown);
        } else if (!exchange && !screen) {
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
            if (this.playing && model.combat) {
                f.click = this.click;
                this.combatMenu.draw(f, this.touch);
                this.click = f.click;
            }
            this.handleTabHover(s.width, model.flags.equipmentTab);
            const mustDrawMenu = this.menu === null;
            if (mustDrawMenu) this.entries = [];
            // drawUiTab0 (:7662-7664) with neither menu open.
            if (this.playing && this.showUiTab === 0 && mustDrawMenu && model.menu === null) this.lineMenus(s, model);
            // The world's entries with no panel open (:7661-7663).
            if (this.showUiTab === 0 && mustDrawMenu && model.menu === null) {
                host.world?.((l, actor, p, c) => this.add(l, actor, p, c), this.touch);
            }
            f.click = this.click;
            if (this.showUiTab === INVENTORY_TAB) {
                if (model.flags.equipmentTab) {
                    this.equipment.android = this.touch;
                    this.equipment.draw(f);
                } else this.drawInventory(s, a, model, mustDrawMenu);
            }
            if (this.showUiTab === MINIMAP_TAB) this.minimap.draw(f, mustDrawMenu);
            this.click = f.click;
            if (this.showUiTab === STATS_TAB) this.drawStats(s, a, model);
            if (this.showUiTab === MAGIC_TAB) this.drawMagic(s, a, model, host);
            f.click = this.click;
            if (this.showUiTab === FRIENDS_TAB) this.friends.draw(f, mustDrawMenu);
            if (this.showUiTab === OPTIONS_TAB) {
                this.options.draw(f, mustDrawMenu, {
                    overlay: this.overlay,
                    setOverlay: (on) => {
                        this.overlay = on;
                    },
                    lastButton: this.lastButton,
                    report: () => this.report.open(""),
                    android: this.touch,
                    closeTab: () => {
                        this.showUiTab = 0;
                    },
                });
            }
            this.click = f.click;
            // No hover line or menu while the option menu is open (:7698).
            if (model.menu === null) {
                if (this.menu === null) this.topMouseMenu(s, host, model);
                else this.drawMenu(s, host);
            }
        }
        this.click = 0;
    }

    /** The sleep screen (:5000-5044) in place of the GUI, the chat box's tabs over it. */
    private drawSleeping(s: Surface, a: StockAssets, model: GuiModel, sleep: SleepScreen, host: GuiHost): void {
        this.menu = null;
        this.screenMenu = null;
        this.showUiTab = 0;
        this.prompts.prompt = null;
        const f: Frame = {s, a, model, host, pointer: this.pointer, click: this.click, menu: () => undefined};
        this.sleep.draw(f, sleep, this.sleepSprite, this.touch, this.random);
        this.chat.drawTabs(s, a, model.flags, this.now);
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
        if (index !== -1) inventoryMenu(model, index, (l, actor, p, c) => this.add(l, actor, p, c), this.touch);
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
        return hasRunes(model, id, count);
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

    /** The options' "Mouse buttons - One" (optionMouseButtonOne). */
    private oneButton(model: GuiModel): boolean {
        return model.settings?.mouse === 1;
    }

    /**
     * Whether `x`, `y` is in the corner an open chat list's scrollbar is in, whose clicks the box keeps from the game
     * (:12245-12248).
     */
    private inListCorner(height: number, x: number, y: number): boolean {
        return this.chat.tab !== "all" && x >= 494 && y >= height - 12 - 66;
    }

    /**
     * drawUiTab0's chat lines (:7719-7768): the open list's entry this frame's right click fell on (a left click with
     * one mouse button), or on the All tab the line under such a click, gives its menu (drawMenuMessage).
     */
    private lineMenus(s: Surface, model: GuiModel): void {
        const clicked = this.click === 2 || (this.oneButton(model) && this.click === 1);
        let line = this.listClicked;
        if (line === null && clicked) line = this.chat.allLineAt(s, this.pointer.x, this.pointer.y, this.now);
        if (line === null) return;
        const entries = lineMenu(line.formerName, line.sender, model);
        if (entries !== null) this.entries.push(...entries);
    }

    /**
     * Whether a right click at `x`, `y` (a left one with one mouse button) falls on a chat line whose menu the GUI
     * opens, which then takes it from the map.
     */
    takesLineClick(s: Surface, x: number, y: number, model: GuiModel): boolean {
        if (!this.playing || this.showUiTab !== 0 || this.menu !== null || model.menu !== null) return false;
        if (model.sleep !== null || this.report.state !== 0 || this.prompts.prompt !== null) return false;
        if (model.box !== null || model.bank !== null || model.shop !== null) return false;
        if (model.trade !== null || model.duel !== null) return false;
        const line = this.chat.listLineAt(s, x, y) ?? this.chat.allLineAt(s, x, y, this.now);
        return line !== null && lineMenu(line.formerName, line.sender, model) !== null;
    }

    /**
     * Whether the mouse wheel at `y` scrolls the chat box's open list (ORSCApplet.mouseWheelMoved, PC_Client
     * orsc/ORSCApplet.java:739-770): within the foot's 75 px, the list more than 4 long, and no tab, bank or screen to
     * take it.
     */
    wheelsChat(s: Surface, y: number, model: GuiModel): boolean {
        if (!this.playing || this.showUiTab !== 0 || model.bank !== null || this.partySetup.visible) return false;
        return this.chat.scrollable() && s.height - y <= 75;
    }

    /** The side menu overlay (:5528-5560), where the realm has it and C_SIDE_MENU_OVERLAY is on. */
    private drawOverlay(s: Surface, model: GuiModel): void {
        if (!model.flags.sideMenuToggle || !this.overlay) return;
        let y = 130;
        const group = model.group;
        // ORSCharacter.isDev (:72-74): a tester, a developer, an admin or the owner.
        if ((group === 9 || group === 5 || group === 1 || group === 0) && model.at !== null) {
            s.drawString(`Tile: @gre@(@whi@${model.at.x}@gre@,@whi@${model.at.z}@gre@)`, 7, y, 0xffffff, 1);
            y += 14;
        }
        const stat = (i: number) => `${model.stats?.current[i] ?? 0}@gre@/@whi@${model.stats?.base[i] ?? 0}`;
        s.drawString(`Hits: ${stat(3)}`, 7, y, 0xffffff, 1);
        y += 14;
        s.drawString(`Prayer: ${stat(5)}`, 7, y, 0xffffff, 1);
        y += 14;
        const kills = model.kills;
        if (model.options?.totalKills === true) {
            s.drawString(`Kills: ${kills?.total ?? 0}@whi@`, 7, y, 0xffffff, 1);
            y += 14;
        }
        if (model.options?.recentKills === true) {
            const last = kills === null || kills.lastNpc === -1 ? "None" : String(kills.recent);
            s.drawString(`Last NPC Kills: ${last}@whi@`, 7, y, 0xffffff, 1);
            y += 14;
        }
        if (model.flags.fatigue) {
            y += 14;
            s.drawString(`Fatigue: ${model.fatigue ?? 0}%`, 7, y, 0xffffff, 1);
        }
    }

    /**
     * createTopMouseMenu (:2509-2640): the line at the top left naming the first entry; the first entry on a left click
     * (with one mouse button, only where it is the only one), the menu on a right click (with one button, a left).
     */
    private topMouseMenu(s: Surface, host: GuiHost, model: GuiModel): void {
        const targeting = model.targeting != null;
        if (targeting) this.add("Cancel", "", CANCEL_PRIORITY, {kind: "cancel_target"});
        // At most 20 entries (:2519-2522).
        const entries = sortMenu(this.entries).slice(0, MENU_MAX);
        if (entries.length === 0) return;
        const first = entries.findIndex((e) => e.actor.length > 0);
        let line: string | null = null;
        if (targeting && entries.length === 1) line = "Choose a target";
        else if (targeting) line = `@whi@${entries[0].label} ${entries[0].actor}`;
        else if (first !== -1) line = `${entries[first].actor}: @whi@${entries[0].label}`;
        if (entries.length === 2 && line !== null) line += "@whi@ / 1 more option";
        if (entries.length > 2 && line !== null) line += `@whi@ / ${entries.length - 1} more options`;
        if (line !== null) s.drawString(line, 6, 14, 0xffff00, 1);
        // One mouse button: a left click chooses only a lone entry, else opens the menu (:2617-2630).
        const oneButton = this.oneButton(model);
        const choose = this.click === 1 && (!oneButton || entries.length === 1);
        const open = (!oneButton && this.click === 2) || (oneButton && this.click === 1 && !choose);
        if (choose) {
            const command = entries[0].command;
            // The Android client's Cancel takes no tap (:13684-13687).
            if (command !== null && !(this.touch && command.kind === "cancel_target")) host.command(command);
        } else if (open) {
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
            if (command !== null && !(this.touch && command.kind === "cancel_target")) host.command(command);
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

/**
 * The item a drop names in the client's "Dropping" line: Drop's, Drop All's only where it drops one (getInventoryCount
 * of the id, noted alike, :13428-13441), the equipment tab's; null for any other command.
 */
function droppedName(c: Command, model: GuiModel): string | null {
    if (c.kind === "equipment_drop") {
        const worn = model.equipment.get(c.slot);
        return worn === undefined ? null : (model.item(worn.id)?.name ?? null);
    }
    if (c.kind !== "inv_drop" && c.kind !== "inv_drop_all") return null;
    const slot = model.inventory[c.slot] as InvSlot | undefined;
    if (slot === undefined) return null;
    if (c.kind === "inv_drop_all") {
        const stacks = model.item(slot.id)?.stackable === true;
        let count = 0;
        for (const i of model.inventory) {
            if (i.id === slot.id && i.noted === slot.noted) count += stacks || i.noted ? i.amount : 1;
        }
        if (count !== 1) return null;
    }
    return model.item(slot.id)?.name ?? null;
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

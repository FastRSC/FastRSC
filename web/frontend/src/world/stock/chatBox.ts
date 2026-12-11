// The chat box while the page plays (Client_Base orsc/mudclient.java at 273e630b6): its input line
// (createMessageTabPanel :2371-2380, Panel.renderTextEntry), the tabs under it (drawChatMessageTabs :2893-2958, their
// clicks :12197-12231), the line's Enter (:12250-12301), Page Up and Down (:12415-12433), the lines the client shows
// (showMessage :16100-16205): the All tab's latest (:5707-5721) and the Chat, Quest, Private and Clan tabs' lists
// (Panel.renderScrollingList2, orsc/graphics/gui/Panel.java:1066-1150), and the menu a line opens (drawUiTab0
// :7719-7768, drawMenuMessage :6393-6448). Line numbers are mudclient.java's unless a comment names another file.
import {nameKey} from "../own/client.ts";
import type {StockAssets} from "./assets.ts";
import type {ChatMessage, ClientFlags, ClientOptions, Command, Friend, Ignore, MenuEntry} from "./model.ts";
import {type Pointer, scrollbar} from "./panel.ts";
import {CHAT_MAX, typed} from "./prompts.ts";
import {rgb, type Sprite, type Surface} from "./surface.ts";
import {inWilderness} from "./wilderness.ts";

export type ChatTab = "all" | "chat" | "quest" | "private" | "clan";
type ListTab = Exclude<ChatTab, "all">;

/** A client frame, ms: its update loop runs 50 times a second. */
const FRAME_MS = 20;
/** messageHistoryTimeout (:16168): how long a line stays on the All tab. */
const LINE_FRAMES = 300;
/** messageTabActivity's (:16127-16143): how long a tab's label flashes. */
const ACTIVITY_FRAMES = 200;
/** messagesArray (:619): the All tab's lines. */
const LINES = 5;
/** MessageHistory's arrays (:16158-16166). */
const HISTORY = 100;
/** Each list's size (addScrollingList2's maxSize, :2373-2378). */
const LIST_MAX = 20;
/** MiscFunctions.textListEntryHeightMod while the lists draw (:5738-5740). */
const LIST_LINE_MOD = 2;

/** MessageType's colours by id (orsc/enumerations/MessageType.java). */
const TYPE_COLOURS = ["@whi@", "@cya@", "@cya@", "@whi@", "@yel@", "@cya@", "@whi@", "@whi@", "@yel@", "@yel@"];
export const GAME = 0;
export const PRIVATE_RECEIVE = 1;
export const PRIVATE_SEND = 2;
export const QUEST = 3;
export const CHAT = 4;
export const FRIEND_STATUS = 5;
export const TRADE = 6;
export const INVENTORY = 7;
export const GLOBAL_CHAT = 8;
export const CLAN_CHAT = 9;

/** StringUtil.formatMessage (orsc/util/StringUtil.java:117-155). */
export function formatMessage(msg: string, sender: string | null, type: number, colour: string): string {
    if ((sender === null || sender.length === 0) && type !== TRADE) return colour + msg;
    const from = sender ?? "null";
    switch (type) {
        case GAME:
        case QUEST:
        case CHAT:
        case INVENTORY:
            return `${colour}${from}: ${colour}${msg}`;
        case PRIVATE_RECEIVE:
            return from.toLowerCase().includes("global$")
                ? `${colour}${from.substring(7)}${colour} tells [everyone]: ${msg}`
                : `${colour}${from}${colour} tells you: ${msg}`;
        case PRIVATE_SEND:
            return from.toLowerCase() === "global$"
                ? `${colour}You tell [everyone]${colour}: ${msg}`
                : `${colour}You tell ${from}${colour}: ${msg}`;
        case TRADE:
            return `${colour}${from}${colour} wishes to trade with you.`;
        case FRIEND_STATUS:
        case GLOBAL_CHAT:
        case CLAN_CHAT:
            return colour + msg;
        default:
            return colour;
    }
}

/** A message's colour: the one it names, else its type's (:16117). */
function colourOf(m: ChatMessage): string {
    const type = m.type ?? GAME;
    return m.colour ?? (type < TYPE_COLOURS.length ? TYPE_COLOURS[type] : "@whi@");
}

/** A message's line as the client draws it (:5710-5713, :16170): its colour, then formatMessage's. */
export function messageLine(m: ChatMessage): string {
    const colour = colourOf(m);
    return colour + formatMessage(m.text, m.sender, m.type ?? GAME, colour);
}

/** Java's String.split(" "): trailing empty strings dropped. */
function splitJava(s: string): string[] {
    const parts = s.split(" ");
    while (parts.length > 1 && parts[parts.length - 1] === "") parts.pop();
    return parts;
}

/** What the box does with the page: commands sent, a page opened (`::wiki`), the side menu overlay toggled. */
export interface ChatHost {
    command(c: Command): void;
    openUrl?(url: string): void;
    overlay?(): void;
}

/** A line of the All tab's history: the message, when it landed (ms). */
interface Landed {
    message: ChatMessage;
    at: number;
}

/** A list's entry (Panel.addToList, Panel.java:358-385): its line, crown, and the names its menu reads. */
interface ListEntry {
    line: string;
    crown: number;
    sender: string | null;
    formerName: string | null;
}

/** A list (addScrollingList2): its entries, oldest first, and its scroll as the panel keeps it, unclamped until drawn. */
class ChatList {
    entries: ListEntry[] = [];
    scroll = 0;
    dragging = false;

    /** addToList: the oldest dropped past the list's size; scrolled to the end when it was at the end. */
    add(e: ListEntry): void {
        const atEnd = this.scroll === this.entries.length - 4;
        this.entries.push(e);
        if (this.entries.length > LIST_MAX) this.entries.shift();
        if (atEnd) this.scroll = 999999;
    }
}

/** What the box needs of the client to fill a line's menu (drawMenuMessage). */
export interface MenuOf {
    self: string | null;
    friends: readonly Friend[];
    ignores: readonly Ignore[];
    /** The character's tile, z with its floor's rows; null where unknown. */
    at: {x: number; z: number} | null;
}

/**
 * drawMenuMessage (:6393-6448): a line's menu of the player it names, none in the wilderness, for a name the client
 * holds no key of, or for the character itself: Message for a friend online, Add friend and Add ignore for a name on
 * neither list, then Report abuse.
 */
export function lineMenu(formerName: string | null, sender: string | null, c: MenuOf): MenuEntry[] | null {
    if (c.at !== null && inWilderness(c.at.x, c.at.z)) return null;
    const key = nameKey(formerName);
    if (key === null || formerName === null) return null;
    if (key === nameKey(c.self)) return null;
    const actor = `@whi@${sender ?? "null"}`;
    const out: MenuEntry[] = [];
    // Each under its MenuItemAction's priority (orsc/enumerations/MenuItemAction.java:4-15), which Menu.sort orders by.
    const entry = (label: string, priority: number, command: Command): void => {
        out.push({label, actor, priority, command});
    };
    const friend = c.friends.find((f) => nameKey(f.name) === key);
    if (friend !== undefined) {
        if (friend.online) entry("Message", 2830, {kind: "message", name: formerName});
    } else if (!c.ignores.some((i) => nameKey(i.name) === key)) {
        entry("Add friend", 2831, {kind: "friend_add_name", name: formerName});
        entry("Add ignore", 2832, {kind: "ignore_add_name", name: formerName});
    }
    entry("Report abuse", 2833, {kind: "report", name: formerName});
    return out;
}

/** The types whose All tab lines open a menu (:7748-7753). */
const MENU_TYPES = new Set([CHAT, PRIVATE_RECEIVE, FRIEND_STATUS, TRADE, GLOBAL_CHAT, CLAN_CHAT]);

/** The chat box's state between frames. */
export class ChatBox {
    tab: ChatTab = "all";
    /** The input line's text (the panel's text entry, at most 80). */
    text = "";
    /** The lines sent, for Page Up and Down (`messages`, `currentChat`). */
    private readonly sent: string[] = [];
    private current = 0;
    /** MessageHistory: newest first. */
    private history: Landed[] = [];
    private readonly lists: Record<ListTab, ChatList> = {
        chat: new ChatList(),
        quest: new ChatList(),
        private: new ChatList(),
        clan: new ChatList(),
    };
    /** The messages already taken; those the box found already held are kept, but never shown on the All tab. */
    private readonly taken = new WeakSet<ChatMessage>();
    private seen = false;
    /** When each tab's label started flashing, ms. */
    private readonly activity = new Map<ChatTab, number>();

    /** The client's lines: each new one shown (showMessage), those held before the box's first look as long gone. */
    note(messages: readonly ChatMessage[], now: number, options: ClientOptions | null): void {
        for (const m of messages) {
            if (this.taken.has(m)) continue;
            this.taken.add(m);
            this.show(m, this.seen ? now : -Infinity, options);
        }
        this.seen = true;
    }

    /** A line the client makes itself (its own showMessage calls: the social lists' refusals, examines, drops). */
    local(text: string, type: number, now: number, options: ClientOptions | null): void {
        this.show({type, text, sender: null, colour: null, crown: 0, formerName: null}, now, options);
    }

    /**
     * showMessage (:16100-16205): another tab's label flashes for the line's type (C_MESSAGE_TAB_SWITCH sends a game
     * line, and a private one for any tab but Private, back to All); the line goes into the history and its tab's list.
     */
    private show(m: ChatMessage, at: number, options: ClientOptions | null): void {
        const type = m.type ?? GAME;
        if (at !== -Infinity && this.tab !== "all") {
            const flash = (tab: ChatTab): void => {
                if (this.tab !== tab) this.activity.set(tab, at);
            };
            if (type === FRIEND_STATUS || type === PRIVATE_RECEIVE || type === PRIVATE_SEND || type === GLOBAL_CHAT) {
                flash("private");
            }
            if (type === CHAT) flash("chat");
            if (type === QUEST) flash("quest");
            if (type === CLAN_CHAT) flash("clan");
            if (type === GAME || type === INVENTORY) this.activity.set("all", at);
            if (options?.messageTabSwitch === true) {
                if (type === GAME) this.tab = "all";
                const personal = type === FRIEND_STATUS || type === PRIVATE_RECEIVE || type === PRIVATE_SEND;
                if (personal && this.tab !== "private" && this.tab !== "all") this.tab = "all";
            }
        }
        this.history.unshift({message: m, at});
        if (this.history.length > HISTORY) this.history.pop();
        const line = messageLine(m);
        const entry = (crown: number): ListEntry => ({line, crown, sender: m.sender, formerName: m.formerName});
        if (type === CHAT) this.lists.chat.add(entry(m.crown));
        if (type === QUEST) this.lists.quest.add({line, crown: 0, sender: null, formerName: null});
        if (type === GLOBAL_CHAT) this.lists.private.add(entry(m.crown));
        if (type === CLAN_CHAT) this.lists.clan.add(entry(m.crown));
        if (type === PRIVATE_RECEIVE || type === PRIVATE_SEND) {
            this.lists.private.add(entry(type === PRIVATE_RECEIVE ? m.crown : 0));
        }
    }

    /** Whether a line or a label still changes as time passes, so the box is drawn again next frame. */
    animating(now: number): boolean {
        for (const at of this.activity.values()) if (now - at < ACTIVITY_FRAMES * FRAME_MS) return true;
        if (this.tab !== "all") return false;
        return this.history.slice(0, LINES).some((h) => now - h.at < LINE_FRAMES * FRAME_MS);
    }

    /** The All tab's lines still up: the latest five, each for 6 s, by their place from the foot. */
    private allLines(now: number): {h: Landed; i: number}[] {
        const out: {h: Landed; i: number}[] = [];
        this.history.slice(0, LINES).forEach((h, i) => {
            if (now - h.at < LINE_FRAMES * FRAME_MS) out.push({h, i});
        });
        return out;
    }

    /**
     * The All tab's lines and the input line (:5699-5721), under the rest, each with its crown: the newest lowest; on the
     * Android client with its keyboard shown, both higher up.
     */
    drawLines(s: Surface, now: number, keyboardShown: boolean): void {
        const gameHeight = s.height - 12;
        if (this.tab === "all") {
            const bottom = keyboardShown ? Math.trunc(gameHeight / 2.5 + 8) : gameHeight;
            for (const {h, i} of this.allLines(now)) {
                s.drawColoredString(7, bottom - i * 12 - 18, messageLine(h.message), 1, 0xffff00, h.message.crown);
            }
        }
        const entryY = keyboardShown ? 140 : gameHeight - 10;
        s.drawColoredString(7, entryY + Math.trunc(s.fontHeight(1) / 3), this.text + "*", 1, 0xffffff);
    }

    /** The open tab's list's box (repositionAuthenticUI, :11635-11639). */
    private listBox(s: Surface): {x: number; y: number; width: number; height: number} {
        return {x: 5, y: s.height - 12 - 65, width: s.width - 10, height: 56};
    }

    /** Whether the open tab's list has more than its box holds, the client's hasScroll (:16281-16295). */
    scrollable(): boolean {
        return this.tab !== "all" && this.lists[this.tab].entries.length > 4;
    }

    /**
     * The open tab's list (Panel.renderScrollingList2, Panel.java:1066-1150, lines 2 px closer as the box draws them):
     * its scrollbar, held arrows and drag, then its entries from the scroll down with their crowns. A click on an entry's
     * text answers the entry and the button.
     */
    drawList(s: Surface, pointer: Pointer, click: number, up: Sprite, down: Sprite): ListEntry | null {
        if (this.tab === "all") return null;
        const list = this.lists[this.tab];
        const {x, y, width, height} = this.listBox(s);
        const font = 1;
        const lineHeight = s.fontHeight(font);
        const count = list.entries.length;
        const fits = Math.trunc(height / lineHeight);
        list.scroll = Math.max(0, Math.min(list.scroll, count - fits));
        if (count > fits) scrollbar(s, {x, y, width, height}, count, fits, list, pointer, up, down);
        const clicked = click !== 0 ? this.listLineAt(s, pointer.x, pointer.y) : null;
        this.eachShown(s, (e, lineY) => {
            s.drawColoredString(2 + x, lineY, e.line, font, 0xffffff, e.crown);
            return false;
        });
        return clicked;
    }

    /** The open list's entries from its scroll down, each with its baseline, as far as its box shows them; true stops. */
    private eachShown(s: Surface, each: (e: ListEntry, lineY: number) => boolean): void {
        if (this.tab === "all") return;
        const list = this.lists[this.tab];
        const box = this.listBox(s);
        const lineHeight = s.fontHeight(1);
        const fits = Math.trunc(box.height / lineHeight);
        const scroll = Math.max(0, Math.min(list.scroll, list.entries.length - fits));
        let lineY = box.y + Math.trunc((lineHeight * 5) / 6) + Math.trunc((box.height - lineHeight * fits) / 2);
        for (let i = scroll; i < list.entries.length; i++) {
            if (each(list.entries[i], lineY)) return;
            lineY += lineHeight - LIST_LINE_MOD;
            if (lineY >= box.y + box.height) return;
        }
    }

    /** The entry of the open tab's list whose text is under `x`, `y`; null for none or the All tab. */
    listLineAt(s: Surface, x: number, y: number): ListEntry | null {
        const lineHeight = s.fontHeight(1);
        const left = this.listBox(s).x + 2;
        let found: ListEntry | null = null;
        this.eachShown(s, (e, lineY) => {
            const across = left <= x && s.stringWidth(1, e.line) + left >= x;
            const on = across && lineY >= y - 2 && y - 2 > lineY - lineHeight;
            if (on) found = e;
            return on;
        });
        return found;
    }

    /**
     * The All tab's line a click at `x`, `y` falls on, of the types whose lines open a menu (:7746-7768): its names; null
     * for none.
     */
    allLineAt(s: Surface, x: number, y: number, now: number): Pick<ListEntry, "sender" | "formerName"> | null {
        if (this.tab !== "all") return null;
        const gameHeight = s.height - 12;
        for (const {h, i} of this.allLines(now)) {
            const m = h.message;
            const type = m.type ?? GAME;
            if (!MENU_TYPES.has(type)) continue;
            const width = s.stringWidth(1, formatMessage(m.text, m.sender, type, colourOf(m)));
            const on = x > 7 && x < width + 7 && y > gameHeight - i * 12 - 30 && gameHeight - i * 12 - 18 > y;
            if (on) return {sender: m.sender, formerName: m.formerName};
        }
        return null;
    }

    /**
     * The mouse wheel over the box (ORSCApplet.mouseWheelMoved, PC_Client orsc/ORSCApplet.java:739-770, and runScroll
     * :18628-18683): `lines` doubled past one, the open list scrolled within its end (Panel.scrollMethodList,
     * Panel.java:1320-1335).
     */
    wheel(s: Surface, lines: number): void {
        if (!this.scrollable() || this.tab === "all") return;
        const list = this.lists[this.tab];
        const by = lines > 1 || lines < -1 ? lines * 2 : lines;
        const limit = list.entries.length - Math.trunc(this.listBox(s).height / s.fontHeight(1));
        const diff = Math.abs(limit - list.scroll);
        if (list.scroll > limit) return;
        if (by > 0) list.scroll += diff < by ? diff : by;
        else if (by < 0 && list.scroll > 0) list.scroll += list.scroll < -by ? -list.scroll : by;
    }

    /** drawChatMessageTabs (:2893-2958): the blue bar, the tabs' sprite and their labels, at the screen's foot. */
    drawTabs(s: Surface, a: StockAssets, flags: ClientFlags, now: number): void {
        const gameHeight = s.height - 12;
        const half = Math.trunc(s.width / 2);
        s.drawSpriteScaled(a.gui("GUI:19"), 0, gameHeight, s.width, 10);
        // The clan's tabs are "chat tabs" (GUI:27), the others "chat tabs clan" (GUI:20), as the client names them.
        s.drawSprite(a.gui(flags.clans ? "GUI:27" : "GUI:20"), half - 256, gameHeight - 4);
        const label = (tab: ChatTab, text: string, x: number): void => {
            let colour = this.tab === tab ? rgb(255, 200, 50) : rgb(255, 255, 255);
            const since = this.activity.get(tab);
            const left = since === undefined ? 0 : ACTIVITY_FRAMES - Math.trunc((now - since) / FRAME_MS);
            if (left > 0 && left % 30 > 15) colour = rgb(255, 50, 50);
            s.drawStringCentered(text, x, gameHeight + 6, colour, 0);
        };
        label("all", "All messages", half - 200);
        label("chat", "Chat history", half - 100);
        label("quest", "Quest history", half);
        label("private", "Private history", half + 100);
        if (flags.clans) label("clan", "Clan history", half + 200);
        else s.drawStringCentered("Report Abuse", half + 200, gameHeight + 6, 0xffffff, 0);
    }

    /**
     * A left click on the tabs' row (:12197-12231), which takes it: the tab under it, its list scrolled to its end; or,
     * where the realm has no clans, "Report Abuse", which opens the report form. Null for none.
     */
    click(s: Surface, x: number, y: number, flags: ClientFlags): ChatTab | "report" | null {
        const gameHeight = s.height - 12;
        if (y <= gameHeight - 4) return null;
        const left = Math.trunc(s.width / 2) - 256;
        let tab: ChatTab | null = null;
        if (x > 15 + left && x < 96 + left) tab = "all";
        if (x > 110 + left && x < 194 + left) tab = "chat";
        if (x > 215 + left && x < 295 + left) tab = "quest";
        if (x > 315 + left && x < 395 + left) tab = "private";
        if (x > 417 + left && x < 497 + left) {
            if (!flags.clans) return "report";
            tab = "clan";
        }
        if (tab === null) return null;
        this.tab = tab;
        if (tab !== "all") this.lists[tab].scroll = 999999;
        return tab;
    }

    /** Whether `y` is on the tabs' row, whose clicks are the box's. */
    onTabs(s: {height: number}, y: number): boolean {
        return y > s.height - 12 - 4;
    }

    /** A key into the line: Page Up and Down recall the lines sent; Enter sends; the rest type. */
    key(key: string, flags: ClientFlags, host: ChatHost): void {
        if (key === "PageUp" || key === "PageDown") {
            const next = this.current + (key === "PageDown" ? 1 : -1);
            if (next >= this.sent.length) this.current = this.sent.length - 1;
            else if (next < 0) this.current = 0;
            else {
                this.current = next;
                this.text = this.sent[next];
            }
        } else if (key === "Enter") {
            this.enter(flags, host);
        } else {
            this.text = typed(this.text, key, CHAT_MAX);
        }
    }

    /**
     * Enter with a line typed (:12250-12301): a line starting `::` is the command packet's, the chat kind carrying it,
     * but `::wiki` with words opens the wiki's search and `::overlay` toggles the side menu overlay where the realm has
     * it, which send nothing; a plain line is chat. Each line sent is kept for Page Up, unless it repeats the last.
     */
    private enter(flags: ClientFlags, host: ChatHost): void {
        const line = this.text;
        if (line.length === 0) return;
        this.text = "";
        if (line.startsWith("::")) {
            if (line.toLowerCase() === "::overlay" && flags.sideMenuToggle) {
                host.overlay?.();
                return;
            }
            if (line.startsWith("::wiki")) {
                const args = splitJava(line);
                if (args.length > 1) {
                    host.openUrl?.("https://classic.runescape.wiki/w/Special:Search?search=" + args.slice(1).join("+"));
                }
                return;
            }
        }
        host.command({kind: "chat", text: line});
        const last = this.sent[this.sent.length - 1] as string | undefined;
        if (last?.toLowerCase() !== line.toLowerCase()) this.sent.push(line);
        this.current = this.sent.length;
    }
}

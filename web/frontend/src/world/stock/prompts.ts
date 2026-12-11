// The client's input boxes while the page plays (docs/2026-11-24-world-map.md §7.8): the amount prompt (showItemModX
// :16027-16051, drawInputX :5784-6238) and the social pop-ups (drawPopupSocial :7090-7213), typed into as PC_Client's
// keyPressed types (orsc/ORSCApplet.java:786-836). Line numbers are Client_Base orsc/mudclient.java's at 273e630b6 unless
// a comment names another file.
import {nameKey} from "../own/client.ts";
import {AMOUNT_X, inventoryCount, type Command, type GuiModel} from "./model.ts";
import type {Frame} from "./screen.ts";

/**
 * addFriend (:1157-1210) and addIgnore (:1236-1290): the name's packet, or the line the client shows in its place; null
 * for a name with no key, which does nothing. An entry matches by its name or by the name it had before.
 */
export function addToList(
    list: "friend" | "ignore",
    name: string,
    model: Pick<GuiModel, "friends" | "ignores" | "self">,
): Command | string | null {
    if (list === "friend" && model.friends.length >= 200) return "Friend list is full";
    if (list === "ignore" && model.ignores.length >= 100) return "Ignore list full";
    const key = nameKey(name);
    if (key === null) return null;
    const has = (names: readonly {name: string; formerName?: string}[]) =>
        names.some((n) => nameKey(n.name) === key || (n.formerName !== undefined && nameKey(n.formerName) === key));
    if (list === "friend") {
        if (has(model.friends)) return `${name} is already on your friend list.`;
        if (has(model.ignores)) return `Please remove ${name} from your ignore list first.`;
        if (key === nameKey(model.self)) return "You can't add yourself to your own friend list.";
        return {kind: "friend_add_name", name};
    }
    if (has(model.ignores)) return `${name} is already on your ignore list`;
    if (has(model.friends)) return `Please remove ${name} from your friends list first`;
    if (key === nameKey(model.self)) return "You can't add yourself to your ignore list";
    return {kind: "ignore_add_name", name};
}

/**
 * addDelayedIgnore (:1293-1333): the delayed ignore's packet, or the line the client shows in its place; null for a name
 * with no key. Unlike addIgnore it does not ask whether the name is already ignored.
 */
export function addDelayedIgnore(
    name: string,
    model: Pick<GuiModel, "friends" | "ignores" | "self">,
): Command | string | null {
    if (model.ignores.length >= 100) return "Ignore list full";
    const key = nameKey(name);
    if (key === null) return null;
    if (
        model.friends.some(
            (n) => nameKey(n.name) === key || (n.formerName !== undefined && nameKey(n.formerName) === key),
        )
    ) {
        return `Please remove ${name} from your friends list first`;
    }
    if (key === nameKey(model.self)) return "You can't add yourself to your ignore list";
    return {kind: "ignore_delayed", name};
}

/** Fonts.inputFilterChars (orsc/graphics/two/Fonts.java:13): the characters a key types. */
export const INPUT_CHARS =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!\"£$%^&*()-_=+[{]};:'@#~,<.>/?\\| ";

/** inputTextCurrent's limit (ORSCApplet.java:821): the amount's, a name's, the sleep word's. */
export const INPUT_MAX = 20;
/** chatMessageInput's (ORSCApplet.java:824) and the chat line's (createMessageTabPanel, :2375). */
export const CHAT_MAX = 80;

/** A key typed into `text`: a character of the client's filter while under `max`; Backspace takes one off. */
export function typed(text: string, key: string, max: number): string {
    if (key === "Backspace") return text.slice(0, -1);
    if (key.length === 1 && INPUT_CHARS.includes(key) && text.length < max) return text + key;
    return text;
}

/** A command with an amount, which the prompt asks where it is AMOUNT_X. */
export type AmountCommand = Extract<Command, {amount: number}>;

/** InputXPrompt (orsc/graphics/gui/InputXPrompt.java) by the command its OK sends. */
const AMOUNT_LINES: Partial<Record<AmountCommand["kind"], readonly string[]>> = {
    bank_withdraw: ["Please enter the number of items to withdraw", "and press enter"],
    bank_deposit: ["Please enter the number of items to deposit", "and press enter"],
    shop_buy: ["Type the number of items to buy and press enter"],
    shop_sell: ["Type the number of items to sell and press enter"],
    trade_offer: ["Enter number of items to offer and press enter"],
    trade_remove: ["Enter number of items to remove and press enter"],
    duel_offer: ["Enter number of items to stake and press enter"],
    duel_offer_equipment: ["Enter number of items to stake and press enter"],
    duel_remove: ["Enter number of items to remove and press enter"],
    inv_drop_x: ["Enter number of items to drop and press enter"],
};

/**
 * The amount typed as the client reads it (:5851-5863): trimmed, its last 10 digits, `max` where it is not below it;
 * null where it reads no number (Long.parseLong's NumberFormatException, which sends nothing).
 */
export function amountOf(text: string, max: number): number | null {
    let str = text.trim();
    if (str.length > 10) str = str.substring(str.length - 10);
    if (!/^[0-9]+$/.test(str)) return null;
    const n = Number(str);
    return n < max ? n : max;
}

/** Integer.MAX_VALUE; a shop's amounts stop at Short.MAX_VALUE − Short.MIN_VALUE (:5926, :5951). */
const INT_MAX = 2147483647;
const SHORT_RANGE = 65535;

/**
 * The command the prompt's amount sends: the shop's capped at a short's range; the bank's at what the bank or the
 * inventory holds (CustomBankInterface.sendWithdraw :1205-1211, sendDeposit :1160-1168, BankInterface :540-584).
 */
export function withAmount(c: AmountCommand, text: string, model: GuiModel): AmountCommand | null {
    const shop = c.kind === "shop_buy" || c.kind === "shop_sell";
    const n = amountOf(text, shop ? SHORT_RANGE : INT_MAX);
    if (n === null) return null;
    if (c.kind === "bank_withdraw") {
        const held = model.bank?.items.find((i) => i.id === c.id)?.amount ?? 0;
        return {...c, amount: Math.min(n, held)};
    }
    if (c.kind === "bank_deposit") return {...c, amount: Math.min(n, inventoryCount(model, c.id))};
    return {...c, amount: n};
}

/** Skip the tutorial or Exit the black hole, which the amount prompt asks to confirm. */
export type LeaveCommand = Extract<Command, {kind: "skip_tutorial" | "exit_black_hole"}>;

/**
 * The party's prompts (INVITE_PARTY_PLAYER, KICK_PARTY_PLAYER, PARTY_DELEGATE_LEADERSHIP): the name typed invited, or
 * the member named kicked or given the lead once OK confirms it.
 */
export type PartyPromptCommand = Extract<Command, {kind: "party_invite_name" | "party_kick" | "party_rank"}>;

/** InputXPrompt.promptSkipTutorial and promptExitBlackHole (InputXPrompt.java:10-13). */
const LEAVE_LINES: Record<LeaveCommand["kind"], readonly string[]> = {
    skip_tutorial: ["Are you sure you wish to skip the tutorial", "and teleport to Lumbridge?"],
    exit_black_hole: ["Are you sure you wish to exit the black hole", "and return to the Dwarven Mines?"],
};

/**
 * The prompts: drawInputX's (the amount prompt, which also confirms leaving the tutorial or the black hole) with
 * whether it keeps only digits (InputXAction.requiresNumeric) and draws the text typed (inputX_Focused); the social
 * boxes.
 */
export type Prompt =
    | {
          kind: "amount";
          lines: readonly string[];
          width: number;
          height: number;
          command: AmountCommand | LeaveCommand | PartyPromptCommand;
          numeric: boolean;
          focused: boolean;
      }
    | {kind: "friend" | "ignore"}
    | {kind: "message"; to: string};

/** showItemModX's box (:16030-16040): as wide as the widest line and 10, at least 400. */
function inputXBox(
    lines: readonly string[],
    f: Pick<Frame, "s">,
): {lines: readonly string[]; width: number; height: number} {
    const {s} = f;
    const width = Math.max(400, ...lines.map((l) => s.stringWidth(1, l) + 10));
    const height = 15 + (s.fontHeight(1) + 2) * (1 + lines.length) + s.fontHeight(4);
    return {lines, width, height};
}

/** The prompts' state, as mudclient keeps it between frames. */
export class Prompts {
    prompt: Prompt | null = null;
    /** inputTextCurrent: the amount's or a name's text. */
    input = "";
    /** chatMessageInput: the private message's. */
    message = "";
    /** The bank's last amount withdrawn by the prompt (:5893), which the custom bank's menu offers again. */
    lastXAmount = 0;

    /**
     * What a command does while the page plays: an amount of AMOUNT_X opens the amount prompt (showItemModX,
     * :16027-16044, its width the widest line's and 10, at least 400), "Click here to add a friend" and its ignore twin
     * the name box (:8791-8810), a friend's line the message box (:8775-8781), Skip the tutorial and Exit the black hole
     * the amount prompt unfocused, the black hole's taking digits alone (:10617, :10627; InputXAction.java:40-49).
     * Whether it opened one, the command then not sent.
     */
    open(c: Command, f: Pick<Frame, "s">): boolean {
        if ("amount" in c && c.amount === AMOUNT_X) {
            const lines = AMOUNT_LINES[c.kind];
            if (lines === undefined) return false;
            this.prompt = {kind: "amount", ...inputXBox(lines, f), command: c, numeric: true, focused: true};
            this.input = "";
            return true;
        }
        if ((c.kind === "skip_tutorial" || c.kind === "exit_black_hole") && !c.confirmed) {
            const numeric = c.kind === "exit_black_hole";
            this.prompt = {kind: "amount", ...inputXBox(LEAVE_LINES[c.kind], f), command: c, numeric, focused: false};
            this.input = "";
            return true;
        }
        if (c.kind === "friend_add" || c.kind === "ignore_add") {
            this.prompt = {kind: c.kind === "friend_add" ? "friend" : "ignore"};
            this.input = "";
            return true;
        }
        if (c.kind === "message") {
            this.prompt = {kind: "message", to: c.name};
            this.message = "";
            return true;
        }
        return false;
    }

    /** showItemModX (:16027-16044, :16053-16055) for the party's prompts: `focused` draws the text typed. */
    ask(lines: readonly string[], command: PartyPromptCommand, focused: boolean, f: Pick<Frame, "s">): void {
        this.prompt = {kind: "amount", ...inputXBox(lines, f), command, numeric: false, focused};
        this.input = "";
    }

    /**
     * A key while a prompt is open, which it always takes. Enter commits: a name or a message once typed (:7150, :7171);
     * an amount once typed, the bank's at once (handleKeyPress :12644-12646), whose empty text then closes it unsent.
     * Escape closes it, as Escape closes the map's screens.
     */
    key(key: string, model: GuiModel, send: (c: Command) => void): boolean {
        const p = this.prompt;
        if (p === null) return false;
        if (key === "Escape") {
            this.prompt = null;
            return true;
        }
        if (p.kind === "message") {
            if (key !== "Enter") {
                this.message = typed(this.message, key, CHAT_MAX);
            } else if (this.message.length > 0) {
                send({kind: "private_message", name: p.to, text: this.message});
                this.message = "";
                this.prompt = null;
            }
            return true;
        }
        if (key !== "Enter") {
            this.input = typed(this.input, key, INPUT_MAX);
            // requiresNumeric: each frame keeps only the digits (:5787-5797).
            if (p.kind === "amount" && p.numeric) this.input = this.input.replace(/[^0-9]/g, "");
            return true;
        }
        if (p.kind === "amount") {
            const bank = p.command.kind === "bank_withdraw" || p.command.kind === "bank_deposit";
            if (bank || this.input.length > 0) this.commit(p.command, model, send);
            return true;
        }
        // Only once the client holds its own name's key; never the character's own name (:7149-7157, :7190-7198).
        const self = nameKey(model.self);
        if (this.input.length > 0 && self !== null) {
            const name = this.input.trim();
            this.input = "";
            this.prompt = null;
            if (name.length > 0 && nameKey(name) !== self) {
                send({kind: p.kind === "friend" ? "friend_add_name" : "ignore_add_name", name});
            }
        }
        return true;
    }

    private commit(
        c: AmountCommand | LeaveCommand | PartyPromptCommand,
        model: GuiModel,
        send: (c: Command) => void,
    ): void {
        const text = this.input;
        this.input = "";
        this.prompt = null;
        if (c.kind === "skip_tutorial" || c.kind === "exit_black_hole") {
            send({...c, confirmed: true});
            return;
        }
        // The text trimmed, the invite's name (:5851, :6213-6218); the kick and the lead name the member chosen.
        if (c.kind === "party_invite_name") {
            send({...c, name: text.trim()});
            return;
        }
        if (c.kind === "party_kick" || c.kind === "party_rank") {
            send(c);
            return;
        }
        const out = withAmount(c, text, model);
        if (out === null) return;
        if (out.kind === "bank_withdraw") this.lastXAmount = amountOf(text, INT_MAX) ?? 0;
        send(out);
    }

    /**
     * drawInputX (:5784-5849), over whatever is open: its lines, the text typed, OK and Cancel, each taking a click of
     * either button; a left click outside the box closes it. A click elsewhere in the box is left for what is drawn after.
     */
    drawAmount(f: Frame): void {
        const p = this.prompt;
        if (p?.kind !== "amount") return;
        const {s, pointer} = f;
        const xr = Math.trunc((s.width - p.width) / 2);
        const yr = Math.trunc((s.height - p.height) / 2);
        s.drawBox(xr, yr, p.width, p.height, 0);
        s.drawBoxBorder(xr, p.width, yr, p.height, 0xffffff);
        const base = s.fontHeight(1);
        const inputHeight = s.fontHeight(4);
        const lineHeight = base + 2;
        p.lines.forEach((line, i) => s.drawStringCentered(line, 200 + xr, lineHeight * i + 5 + yr + base, 0xffff00, 1));
        const textY = yr + 5 + lineHeight * p.lines.length + 3 + inputHeight;
        if (p.focused) s.drawStringCentered(this.input + "*", 200 + xr, textY, 0xffffff, 4);
        const okY = base + 8 + yr + inputHeight + 2 + p.lines.length * lineHeight;
        const {x: mx, y: my} = pointer;
        const onOk = mx > xr + 174 && mx < xr + 192 && okY - base < my && my < okY;
        s.drawString("OK", 200 + xr - 26, okY, onOk ? 0xffff00 : 0xffffff, 1);
        if (onOk && f.click !== 0) {
            f.click = 0;
            this.commit(p.command, f.model, (c) => f.host.command(c));
            return;
        }
        const onCancel = mx > xr + 208 && mx < xr + 248 && my > okY - base && my < okY;
        s.drawString("Cancel", 200 + xr + 8, okY, onCancel ? 0xffff00 : 0xffffff, 1);
        if (onCancel && f.click !== 0) {
            f.click = 0;
            this.prompt = null;
            return;
        }
        if (f.click === 1 && (mx < xr || p.width + xr < mx || my < yr || my > p.height + yr)) {
            this.prompt = null;
            f.click = 0;
        }
    }

    /**
     * drawPopupSocial (:7090-7213): the name or message box, 70 high, centred (on the Android client 70 px higher while
     * its keyboard shows). Any click closes it, as the client's bounds test holds for every pointer (:7099-7127).
     */
    drawSocial(f: Frame, keyboardShown: boolean): void {
        const p = this.prompt;
        if (p === null || p.kind === "amount") return;
        const {s, pointer} = f;
        if (f.click !== 0) {
            f.click = 0;
            this.prompt = null;
            return;
        }
        let y = Math.trunc((s.height - 70) / 2) - (keyboardShown ? 70 : 0);
        const centre = Math.trunc((s.width - 256) / 2) + 128;
        const width = p.kind === "message" ? 500 : 300;
        s.drawBox(Math.trunc((s.width - width) / 2), y, width, 70, 0);
        s.drawBoxBorder(Math.trunc((s.width - width) / 2), width, y, 70, 0xffffff);
        y += 20;
        const title =
            p.kind === "message"
                ? `Enter message to send to ${p.to}`
                : `Enter name to add to ${p.kind === "friend" ? "friends" : "ignore"} list`;
        s.drawStringCentered(title, centre, y, 0xffffff, 4);
        y += 20;
        s.drawStringCentered((p.kind === "message" ? this.message : this.input) + "*", centre, y, 0xffffff, 4);
        const left = Math.trunc((s.width - 256) / 2);
        const onCancel = pointer.x > left + 107 && pointer.x < left + 147 && pointer.y > y + 10 && pointer.y < y + 28;
        s.drawStringCentered("Cancel", centre, y + 23, onCancel ? 0xffff00 : 0xffffff, 1);
    }
}

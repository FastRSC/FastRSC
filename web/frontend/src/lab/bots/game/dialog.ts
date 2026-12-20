// A lab bot's conversation as the walker reads it (view.rs, stepView.ts `dialog`), kept as headless-bot-java's client
// keeps it (rsc-map-renderer game-client MutableDialog.java, PacketDispatcher.java): moved by a menu or a message box
// opening and by an NPC's line to the bot, ended by a "busy" reply to its talk, and its menu cancelled by the bot's
// own sends but an answer and the like (Opcode.MENU_SAFE).

import type {Command} from "../../../world/stock/model.ts";

/** The 640 ms ticks of a plugin's longest pause after a line (Dialog.LONGEST_LINE_DELAY). */
const LONGEST_LINE_DELAY = 4;
/** Ticks for a packet the bot sends to reach the server and the plugin to see it (Dialog.ANSWER_TICKS). */
const ANSWER_TICKS = 3;
/** Ticks after a talk within which a "busy" reply is its answer (PacketDispatcher.BUSY_ATTRIBUTION_WINDOW_TICKS). */
const BUSY_WINDOW = 30;
const BUSY_REPLY = "is busy at the moment";

/** The sends that leave an open menu open (Opcode.MENU_SAFE). */
const MENU_SAFE: ReadonlySet<Command["kind"]> = new Set([
    "answer",
    "chat",
    "message",
    "combat_style",
    "setting",
    "option",
    "privacy",
]);

export class Conversation {
    /** Ticks a conversation may go quiet and still be running (Dialog.inDialogGap). */
    readonly gap: number;
    /** The open menu's ordinal in its conversation; -1 before the first. */
    private ordinal = -1;
    /** The NPC whose menu is open, by server index; -1 for none. */
    menuNpc = -1;
    /** Whether the bot's own send cancelled the open menu, which the server then takes as gone. */
    cancelled = false;
    /** The tick of the conversation's last move. */
    at = -Infinity;
    /** The NPC last talking to the bot, by server index, and when; -1 for none. */
    talking = -1;
    private talkingAt = -Infinity;
    private talkTo = -1;
    private talkAt = -Infinity;

    constructor(tickMs: number) {
        this.gap = Math.ceil((640 / tickMs) * LONGEST_LINE_DELAY) + ANSWER_TICKS;
    }

    get menuOrdinal(): number {
        return Math.max(0, this.ordinal);
    }

    inDialog(tick: number): boolean {
        return tick - this.at <= this.gap;
    }

    menuOpened(tick: number): void {
        this.at = tick;
        this.cancelled = false;
        this.ordinal++;
        this.menuNpc = tick - this.talkingAt <= this.gap ? this.talking : -1;
        if (this.menuNpc < 0) this.talking = -1;
    }

    menuClosed(): void {
        this.menuNpc = -1;
    }

    boxOpened(tick: number): void {
        this.at = tick;
    }

    /** NPC `index` said a line to the bot. */
    npcSaid(index: number, tick: number): void {
        this.at = tick;
        this.talking = index;
        this.talkingAt = tick;
    }

    /** One of the server's own lines: a "busy" reply to the bot's talk ends the conversation. */
    serverSaid(text: string, tick: number): void {
        if (text.includes(BUSY_REPLY) && this.talkTo >= 0 && tick - this.talkAt <= BUSY_WINDOW) this.at = -Infinity;
    }

    /** The bot sent `c`. */
    sent(c: Command, tick: number): void {
        if (!MENU_SAFE.has(c.kind)) {
            this.ordinal = -1;
            this.menuNpc = -1;
            this.cancelled = true;
        }
        if (c.kind === "npc_talk") {
            this.talkTo = c.index;
            this.talkAt = tick;
        }
    }
}

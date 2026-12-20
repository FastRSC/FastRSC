// A lab bot's game client: a real session on the world, logged in with the custom client's login, its stream read as
// the site's client reads a character's own (world/own), its region and collision kept as the stock client keeps them
// (play/clientWorld.ts), and its commands sent as the stock client's packets (play/encode.ts).
import type {ViewTables} from "./viewTables.ts";
import {stripRscMarkup} from "../../../../../../rsc-map-renderer/viewer/src/rscMarkup.ts";
import {itemLookup, type Message} from "../../../world/own/client.ts";
import {decodeCustom} from "../../../world/own/custom.ts";
import {OwnView, VIEW_CUSTOM} from "../../../world/own/view.ts";
import {ClientWorld} from "../../../world/play/clientWorld.ts";
import type {Collision} from "../../../world/play/collision.ts";
import {ClientSide, encodeCommand} from "../../../world/play/encode.ts";
import {Conversation} from "./dialog.ts";
import {shopPrice} from "../../../world/stock/shop.ts";
import {emptyModel, type ClientFlags, type Command, type GuiModel, type ItemInfo} from "../../../world/stock/model.ts";
import {item as itemData} from "../gamedata/index.ts";
import {ITEM_ROWS} from "../gamedata/defs.ts";
import type {Realm} from "../lang/api.ts";
import type {ServerTraits} from "./module.ts";
import type {Held} from "./protocol.ts";

/** The custom client's version, a world's `client_version` of 10009 (custom family, plain login). */
export const CLIENT_VERSION = 10009;

/**
 * The custom client's view layout (the server's `Codecs.streamLayout(CUSTOM)`): its framing and view, the opcodes of
 * player and NPC coordinates and updates, scenery, boundaries, ground items, the locations cleared, none of the authentic
 * clients' three, the teleport bubble; the bits of its own x, an NPC's index and id; chat as lines.
 */
const LAYOUT = {
    framing: 0,
    view: VIEW_CUSTOM,
    opcodes: [191, 79, 234, 104, 48, 91, 99, 211, 255, 255, 255, 36],
    ownXBits: 11,
    npcIndexBits: 12,
    npcIdBits: 10,
    playerChat: 0,
    npcChat: 0,
};

/** The client-state packets the custom client reads (the server's `ViewSeed.STATE`), each under its own opcode. */
const STATE_OPS = [
    4, 5, 6, 15, 20, 30, 33, 42, 51, 53, 71, 83, 84, 87, 89, 90, 92, 97, 101, 109, 111, 114, 115, 116, 117, 120, 123,
    128, 129, 131, 137, 147, 149, 150, 153, 156, 159, 162, 172, 176, 183, 194, 203, 206, 210, 222, 225, 237, 240, 244,
    245, 249, 252, 253, 254, 255,
];

/** The area packet (PacketHandler.java:1971-1979), whose first short is the character's server index. */
const AREA = 25;

/** A login answer's code that the world took the login (LoginResponse's success bit). */
const LOGIN_OK = 0x40;

/** The item definitions the client's packets are read by, from the realm's game data; made once a realm. */
const ITEMS = new Map<Realm, ReturnType<typeof itemLookup>>();
const itemsOf = (realm: Realm) => {
    let items = ITEMS.get(realm);
    if (items === undefined) {
        const ids = ITEM_ROWS.map((_, id) => itemData(id, realm));
        items = itemLookup(
            Object.fromEntries(ids.map((d) => [String(d.id), {stackable: d.stackable, wearable: d.wearable}])),
        );
        ITEMS.set(realm, items);
    }
    return items;
};

const itemInfoOf =
    (realm: Realm) =>
    (id: number): ItemInfo | null => {
        if (id < 0 || id >= ITEM_ROWS.length) return null;
        const d = itemData(id, realm);
        return {
            name: d.name,
            stackable: d.stackable,
            command: d.commands[0] ?? null,
            wearable: d.wearable,
            wield: d.wearable,
            basePrice: d.value,
        };
    };

/** The custom client's login packet in its plain mode, framed (the server's `BotTransport.loginFrame`). */
export function loginFrame(username: string, password: string, limits: Uint8Array): Uint8Array {
    const text = (s: string) => Array.from(s, (c) => c.charCodeAt(0) & 0xff);
    const v = CLIENT_VERSION;
    const payload = [
        0,
        (v >>> 24) & 0xff,
        (v >>> 16) & 0xff,
        (v >>> 8) & 0xff,
        v & 0xff,
        ...text(username),
        10,
        ...text(password),
        10,
        // The uid.
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        ...limits,
    ];
    const length = 1 + payload.length;
    return Uint8Array.from([length >> 8, length & 0xff, 0, ...payload]);
}

/** A line the client was shown, as it shows it (its colour codes drawn, not written), and the tick it came at. */
export interface Heard {
    tick: number;
    text: string;
    /** The player who said it: in chat nearby, privately, or on global chat; null for the server's own line. */
    from: string | null;
}

/**
 * Global chat, which the server may send a listener as a line without a sender: "Global$" after a colour code, a staff
 * member's rank in brackets, then the player in brackets (World.java:1142-1177).
 */
const GLOBAL = /^Global\$(?:\[(?:Admin|Mod|Event|Pmod)\])?\[([^\]]*)\]: /;

/** The most texts asked for whose last line is kept (`LastHeard`): past it all are looked for afresh. */
const HEARD_WITH = 256;

/**
 * The latest line with a text, of a list that keeps the latest lines heard: asked again for a text, it looks only
 * through the lines added since, and answers as a look through the whole list would.
 */
export class LastHeard {
    /** The lines ever added to the list. */
    private total = 0;
    /** By a text asked for: the last line with it, by its number among all added, as of `total` added. */
    private readonly with = new Map<string, {total: number; line: number; tick: number}>();

    /** `n` lines were added to the list's end; its oldest may be gone. */
    added(n: number): void {
        this.total += n;
    }

    /** The tick of the latest of `heard` with `want`, in lower case, in its text, any case; NaN for none. */
    at(heard: readonly {text: string; tick: number}[], want: string): number {
        let e = this.with.get(want);
        const kept = heard.length;
        if (e === undefined) {
            if (this.with.size >= HEARD_WITH) this.with.clear();
            e = {total: this.total - kept, line: -1, tick: NaN};
            this.with.set(want, e);
        }
        const fresh = Math.min(kept, this.total - e.total);
        for (let i = kept - 1; i >= kept - fresh; i--) {
            if (heard[i].text.toLowerCase().includes(want)) {
                e.line = this.total - kept + i;
                e.tick = heard[i].tick;
                break;
            }
        }
        e.total = this.total;
        return e.line >= this.total - kept ? e.tick : NaN;
    }
}

/** A line as heard: who said it, and its text without the codes the client draws as colours. */
export function heardOf(m: Message, tick: number): Heard {
    const text = stripRscMarkup(m.text);
    if (m.sender) return {tick, text, from: m.sender};
    const global = GLOBAL.exec(text);
    return global ? {tick, text: text.slice(global[0].length), from: global[1]} : {tick, text, from: null};
}

/** The session of one character: what its client holds, and what it sends. */
export class LabClient {
    readonly name: string;
    readonly conn: number;
    /** The realm of the world it is logged in to, whose game data it reads by. */
    readonly realm: Realm;
    readonly flags: ClientFlags;
    readonly traits: ServerTraits;
    private readonly collision: Collision;
    /** The login's answer; null until it comes. */
    code: number | null = null;
    view: OwnView | null = null;
    world: ClientWorld | null = null;
    private readonly side = new ClientSide();
    /** The client's ticks since its login. */
    tick = 0;
    /** Counts what the world wrote to it, a tick's or between ticks: its view changes only as this does. */
    received = 0;
    /** The tables of what its world's bots see, shared by them (viewTables.ts); its own alone where null. */
    tables: ViewTables | null = null;
    /**
     * The server's lines shown, the latest 200, oldest first; every line this tick, players' too, with those written
     * between ticks since; and the lines of the last read alone.
     */
    readonly heard: Heard[] = [];
    private readonly heardWith = new LastHeard();
    heardNow: Heard[] = [];
    heardLast: Heard[] = [];
    private lastShown: Message | null = null;
    /** Each NPC's shop as last seen open, by the NPC's id: an item's buy price at the shop's usual stock, by id. */
    readonly shopsSeen = new Map<number, Map<number, number>>();
    /** The NPC last talked to, whose shop an opening shop is. */
    talkedTo: number | null = null;
    private shopWasOpen = false;
    /** The bank as last seen open; null when it never was. */
    bankSeen: Map<number, number> | null = null;
    /** The conversation as the walker reads it. */
    readonly conversation: Conversation;
    /** The menu and message box last noted, and this tick's NPC lines noted so far. */
    private menuSeen: readonly string[] | null = null;
    private boxSeen: unknown = null;
    private linesNoted = 0;
    /** The tick of the last line shown, a player's or the server's. */
    lastHeardAt = -1;

    constructor(
        name: string,
        conn: number,
        realm: Realm,
        flags: ClientFlags,
        traits: ServerTraits,
        collision: Collision,
    ) {
        this.name = name;
        this.conn = conn;
        this.realm = realm;
        this.flags = flags;
        this.traits = traits;
        this.collision = collision;
        this.conversation = new Conversation(traits.tickMs);
    }

    get loggedIn(): boolean {
        return this.code !== null && (this.code & LOGIN_OK) !== 0 && this.world?.closed !== true;
    }

    /** What the world wrote to the client this tick, then the client's frames until the next. */
    receive(bytes: Uint8Array, frames: number): void {
        this.heardLast = [];
        let b = bytes;
        if (this.code === null) {
            if (b.length === 0) return;
            this.code = b[0];
            b = b.subarray(1);
            if ((this.code & LOGIN_OK) === 0) return;
            const v = new OwnView(CLIENT_VERSION, 0, 2, this.flags.bankNotes, LAYOUT, {
                index: -1,
                x: 0,
                y: 0,
                sprite: 0,
            });
            for (const op of STATE_OPS) v.stateOps.set(op, op);
            v.setItems(itemsOf(this.realm));
            // No screens of the stock client's own: none holds the world back from a bot (ClientWorld.screens).
            const w = new ClientWorld(this.collision, this.flags.movePerFrame, false);
            w.follow(v);
            // The character's own index comes in the area packet, which the view leaves to the client's world.
            const world = v.onPacket;
            v.onPacket = (opcode, payload) => {
                if (opcode === AREA && payload.length >= 2) v.self.index = (payload[0] << 8) | payload[1];
                world?.(opcode, payload);
            };
            this.view = v;
            this.world = w;
        }
        const v = this.view;
        if (v === null) return;
        v.apply(b, decodeCustom);
        this.tick++;
        this.received++;
        for (let i = 0; i < frames; i++) this.world?.update();
        this.heardNow = [];
        this.linesNoted = 0;
        this.noteMessages(v);
        this.noteWindows(v);
        this.noteConversation(v);
    }

    /**
     * What the world wrote to the client between its ticks (LabWorld.show), taken up at once as part of the last tick:
     * no tick counted, its packets all read by the client's world, no mob moved, its lines added to this tick's.
     */
    receiveBetweenTicks(bytes: Uint8Array): void {
        this.heardLast = [];
        if (bytes.length === 0) return;
        const v = this.view;
        if (v === null) throw new Error(`${this.name}: bytes between ticks before its login's answer`);
        v.applyBetweenTicks(bytes, decodeCustom);
        this.received++;
        this.world?.readQueued();
        this.noteMessages(v);
        this.noteWindows(v);
        this.noteConversation(v);
    }

    /** The tick of the latest of `heard` with `want`, in lower case, in its text, any case; NaN for none. */
    heardAt(want: string): number {
        return this.heardWith.at(this.heard, want);
    }

    private noteMessages(v: OwnView): void {
        const all = v.client.messages;
        const from = this.lastShown === null ? 0 : all.lastIndexOf(this.lastShown) + 1;
        this.heardLast = all.slice(from).map((m) => heardOf(m, this.tick));
        this.heardNow.push(...this.heardLast);
        const before = this.heard.length;
        this.heard.push(...this.heardLast.filter((h) => h.from === null));
        this.heardWith.added(this.heard.length - before);
        if (this.heardLast.length > 0) this.lastHeardAt = this.tick;
        for (const h of this.heardLast) if (h.from === null) this.conversation.serverSaid(h.text, this.tick);
        if (this.heard.length > 200) this.heard.splice(0, this.heard.length - 200);
        this.lastShown = all.at(-1) ?? null;
    }

    /** A menu or message box opened or a menu closed, and the NPCs' lines to the bot, this read. */
    private noteConversation(v: OwnView): void {
        const c = v.client;
        // An NPC's line before its menu, as the server sends them, names the menu's NPC.
        for (const l of v.lines.slice(this.linesNoted)) {
            if (l.npc && l.to === v.self.index) this.conversation.npcSaid(l.index, this.tick);
        }
        this.linesNoted = v.lines.length;
        if (c.menu !== this.menuSeen) {
            if (c.menu) this.conversation.menuOpened(this.tick);
            else this.conversation.menuClosed();
            this.menuSeen = c.menu;
        }
        if (c.box !== this.boxSeen) {
            if (c.box) this.conversation.boxOpened(this.tick);
            this.boxSeen = c.box;
        }
    }

    private noteWindows(v: OwnView): void {
        const c = v.client;
        if (c.bank.open) this.bankSeen = new Map(c.bank.items.map((i) => [i.id, i.amount]));
        if (c.shop.open && !this.shopWasOpen && this.talkedTo !== null) {
            const prices = new Map<number, number>();
            for (const i of c.shop.items) {
                const base = itemInfoOf(this.realm)(i.id)?.basePrice ?? 0;
                prices.set(i.id, shopPrice(base, i.base, c.shop.buyModifier, true, 1, i.base, c.shop.sensitivity ?? 1));
            }
            this.shopsSeen.set(this.talkedTo, prices);
        }
        this.shopWasOpen = c.shop.open;
    }

    /** What it holds, as the lab shows it. */
    held(): Held {
        const c = this.view?.client;
        return {
            inventory: (c?.inventory ?? []).map((i) => ({id: i.id, amount: i.amount, wielded: i.wielded})),
            equipment: this.flags.equipmentTab
                ? [...(c?.equipment ?? new Map<number, {id: number; amount: number}>())]
                      .sort(([p], [q]) => p - q)
                      .map(([slot, i]) => ({slot, id: i.id, amount: i.amount}))
                : null,
        };
    }

    /**
     * The GUI's model of what the client holds, as far as a command is encoded against it (the stock GUI's
     * `modelFromClient`, stock/guiModel.ts): the inventory, equipment, bank, shop and menu.
     */
    model(): GuiModel | null {
        const v = this.view;
        if (v === null) return null;
        const c = v.client;
        const shop = c.shop;
        return {
            ...emptyModel(itemInfoOf(this.realm), this.flags),
            inventory: c.inventory.map((i) => ({id: i.id, amount: i.amount, noted: i.noted, wielded: i.wielded})),
            equipment: c.equipment,
            bank: c.bank.open ? {items: c.bank.items, memory: false} : null,
            shop: shop.open
                ? {
                      general: shop.general,
                      sellModifier: shop.sellModifier,
                      buyModifier: shop.buyModifier,
                      sensitivity: shop.sensitivity,
                      items: shop.items,
                  }
                : null,
            menu: c.menu,
        };
    }

    /** `c`'s packets, or null where the client sends nothing for it. */
    encode(c: Command): Uint8Array | null {
        const m = this.model();
        if (m === null) return null;
        return encodeCommand(c, {model: m, side: this.side});
    }

    /** `c` sent, as the conversation reads it. */
    sent(c: Command): void {
        this.conversation.sent(c, this.tick);
    }
}

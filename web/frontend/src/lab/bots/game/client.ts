// A lab bot's game client: a real session on the world, logged in with the custom client's login, its stream read as
// the site's client reads a character's own (world/own), its region and collision kept as the stock client keeps them
// (play/clientWorld.ts), and its commands sent as the stock client's packets (play/encode.ts).
import {itemLookup, type Message} from "../../../world/own/client.ts";
import {decodeCustom} from "../../../world/own/custom.ts";
import {OwnView, VIEW_CUSTOM} from "../../../world/own/view.ts";
import {ClientWorld} from "../../../world/play/clientWorld.ts";
import type {Collision} from "../../../world/play/collision.ts";
import {ClientSide, encodeCommand} from "../../../world/play/encode.ts";
import {shopPrice} from "../../../world/stock/shop.ts";
import {emptyModel, type ClientFlags, type Command, type GuiModel, type ItemInfo} from "../../../world/stock/model.ts";
import {item as itemData} from "../gamedata/index.ts";
import {ITEM_ROWS} from "../gamedata/defs.ts";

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

/** The item definitions the client's packets are read by, from the game's data. */
const ITEMS = itemLookup(Object.fromEntries(ITEM_ROWS.map((r, id) => [String(id), {stackable: r[2], wearable: r[4]}])));

const itemInfo = (id: number): ItemInfo | null => {
    if (id < 0 || id >= ITEM_ROWS.length) return null;
    const d = itemData(id);
    return {
        name: d.name,
        stackable: d.stackable,
        command: d.command || null,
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

/** A message the client was shown, and the tick of its client it came at. */
export interface Heard {
    tick: number;
    text: string;
}

/** The session of one character: what its client holds, and what it sends. */
export class LabClient {
    readonly name: string;
    readonly conn: number;
    readonly flags: ClientFlags;
    private readonly collision: Collision;
    /** The login's answer; null until it comes. */
    code: number | null = null;
    view: OwnView | null = null;
    world: ClientWorld | null = null;
    private readonly side = new ClientSide();
    /** The client's ticks since its login. */
    tick = 0;
    /** The server messages shown, oldest first, and those this tick. */
    readonly heard: Heard[] = [];
    heardNow: Heard[] = [];
    private lastShown: Message | null = null;
    /** Each NPC's shop as last seen open, by the NPC's id: an item's buy price at the shop's usual stock, by id. */
    readonly shopsSeen = new Map<number, Map<number, number>>();
    /** The NPC last talked to, whose shop an opening shop is. */
    talkedTo: number | null = null;
    private shopWasOpen = false;
    /** The bank as last seen open; null when it never was. */
    bankSeen: Map<number, number> | null = null;

    constructor(name: string, conn: number, flags: ClientFlags, collision: Collision) {
        this.name = name;
        this.conn = conn;
        this.flags = flags;
        this.collision = collision;
    }

    get loggedIn(): boolean {
        return this.code !== null && (this.code & LOGIN_OK) !== 0 && this.world?.closed !== true;
    }

    /** What the world wrote to the client this tick, then the client's frames until the next. */
    receive(bytes: Uint8Array, frames: number): void {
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
            v.setItems(ITEMS);
            const w = new ClientWorld(this.collision, this.flags.movePerFrame);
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
        for (let i = 0; i < frames; i++) this.world?.update();
        this.noteMessages(v);
        this.noteWindows(v);
    }

    private noteMessages(v: OwnView): void {
        const all = v.client.messages;
        const from = this.lastShown === null ? 0 : all.lastIndexOf(this.lastShown) + 1;
        this.heardNow = all.slice(from).map((m) => ({tick: this.tick, text: m.text}));
        this.heard.push(...this.heardNow);
        if (this.heard.length > 200) this.heard.splice(0, this.heard.length - 200);
        this.lastShown = all.at(-1) ?? null;
    }

    private noteWindows(v: OwnView): void {
        const c = v.client;
        if (c.bank.open) this.bankSeen = new Map(c.bank.items.map((i) => [i.id, i.amount]));
        if (c.shop.open && !this.shopWasOpen && this.talkedTo !== null) {
            const prices = new Map<number, number>();
            for (const i of c.shop.items) {
                const base = itemInfo(i.id)?.basePrice ?? 0;
                prices.set(i.id, shopPrice(base, i.base, c.shop.buyModifier, true, 1, i.base, c.shop.sensitivity ?? 1));
            }
            this.shopsSeen.set(this.talkedTo, prices);
        }
        this.shopWasOpen = c.shop.open;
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
            ...emptyModel(itemInfo, this.flags),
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
}

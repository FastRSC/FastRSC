/**
 * What a character's game client holds for its panels and screens (docs/2026-12-09-map-client.md §13.7): the inventory,
 * equipment and stats, quests, prayers, fatigue, settings, friends and ignores, the bank and its presets, shop, trade,
 * duel, option menu, boxes, server messages, the sleep screen, deaths and logout. The seed's packets fill it and each
 * tick's keep it, read by the payload layout of the character's family; each packet is named by the custom client's
 * opcode, which the seed maps the family's to. Read against the server's generators
 * (`server/src/main/java/fastrsc/server/protocol/*` `/Generator.java`): an amount is on the wire only for an item that
 * stacks or is noted, so the inventory's readers take the realm's item definitions. A field the family is never sent
 * stays null.
 */

import {Bits, type Bytes} from "./bytes.ts";

/** An item's definition as far as its packets read by it. */
export interface ItemDef {
    stackable: boolean;
    wearable: boolean;
}

/** The realm's item definitions by id; undefined for an id it has none for. */
export type ItemLookup = (id: number) => ItemDef | undefined;

/** A lookup of the definitions `/api/items/defs-full` serves, by id. */
export function itemLookup(
    defs: Readonly<Partial<Record<string, {stackable?: boolean; wearable?: boolean}>>>,
): ItemLookup {
    return (id) => {
        const d = defs[String(id)];
        return d ? {stackable: d.stackable === true, wearable: d.wearable === true} : undefined;
    };
}

export interface HeldItem {
    id: number;
    /** 1 for an item that neither stacks nor is noted, whose amount is not sent. */
    amount: number;
    wielded: boolean;
    noted: boolean;
}

export interface Offered {
    id: number;
    amount: number;
    noted: boolean;
}

export interface Quest {
    id: number;
    /** The custom client's stage, -1 done; null where only completion is sent. */
    stage: number | null;
    name: string | null;
    complete: boolean;
}

export interface Friend {
    name: string;
    online: boolean;
    /** The custom client's world name, an authentic client's world byte, 69's status; null for none. */
    world: string | number | null;
}

export interface Message {
    /** The custom and 235 clients' message type; null where the text alone is sent. */
    type: number | null;
    text: string;
    sender: string | null;
}

/** A trade or a duel window: the offer stage, or the confirm screen. */
export interface Exchange {
    stage: "offer" | "confirm";
    /** The other player's server index. */
    with: number;
    /** The other player's name, which only the confirm screen is sent. */
    withName: string | null;
    theirs: Offered[];
    /** Null where the family is not sent its own offer: an authentic trade's and every duel's at the offer stage. */
    mine: Offered[] | null;
    /** A duel's rules: no retreat, no magic, no prayer, no weapons. */
    rules: boolean[] | null;
    accepted: boolean;
    otherAccepted: boolean;
}

/**
 * A custom bank preset as the client holds it from packet 150 (PacketHandler.java:2896-2950): by inventory slot and by
 * the client's equipment slot, null where it is empty.
 */
export interface Preset {
    inventory: (Offered | null)[];
    equipment: ({id: number; amount: number} | null)[];
}

export interface ClientState {
    inventory: HeldItem[];
    /** The custom client's equipment tab, by slot. */
    equipment: Map<number, {id: number; amount: number}>;
    /** Armour, aim, power, magic, prayer. */
    equipmentStats: number[] | null;
    stats: {current: number[]; base: number[]; xp: number[] | null} | null;
    questPoints: number | null;
    quests: Quest[] | null;
    prayers: boolean[] | null;
    /** In 750ths. */
    fatigue: number | null;
    combatStyle: number | null;
    settings: {camera: number; mouse: number; sound: number | null} | null;
    privacy: {chat: number; private: number; trade: number; duel: number | null; hidden: number | null} | null;
    friends: Friend[];
    ignores: string[];
    bank: {open: boolean; max: number | null; items: {id: number; amount: number}[]};
    /**
     * The custom bank's presets, by number; null until the first is sent, which only the custom client is, at login. A
     * save changes the client's own copy and sends nothing back, so it shows here only from the next seed.
     */
    presets: Preset[] | null;
    shop: {
        open: boolean;
        general: boolean;
        sellModifier: number;
        buyModifier: number;
        sensitivity: number | null;
        items: {id: number; amount: number; base: number}[];
    };
    trade: Exchange | null;
    duel: Exchange | null;
    menu: string[] | null;
    box: {text: string; big: boolean} | null;
    /** The last {@link MESSAGES} server messages, oldest first. */
    messages: Message[];
    sleep: {open: boolean; fatigue: number | null; wrongWord: boolean};
    deaths: number;
    loggedOut: boolean;
    cantLogout: number;
}

export const MESSAGES = 100;

export function emptyClient(): ClientState {
    return {
        inventory: [],
        equipment: new Map(),
        equipmentStats: null,
        stats: null,
        questPoints: null,
        quests: null,
        prayers: null,
        fatigue: null,
        combatStyle: null,
        settings: null,
        privacy: null,
        friends: [],
        ignores: [],
        bank: {open: false, max: null, items: []},
        presets: null,
        shop: {open: false, general: false, sellModifier: 0, buyModifier: 0, sensitivity: null, items: []},
        trade: null,
        duel: null,
        menu: null,
        box: null,
        messages: [],
        sleep: {open: false, fatigue: null, wrongWord: false},
        deaths: 0,
        loggedOut: false,
        cantLogout: 0,
    };
}

/** The families' ordinals (the server's `ClientProfile.Family`) that pick a payload layout. */
const CUSTOM = 0;
const R38 = 1;
const R69 = 2;
const R115 = 3;
const R235 = 12;

/** The payload layouts: the custom client's, 235's, 115 to 203's, 69's and 38's. */
type Group = "custom" | "235" | "authentic" | "69" | "38";

/** Whether a friend's world is the 38 and 69 clients' status, 2 this world and 1 another, not a world byte. */
export function friendWorldIsStatus(family: number): boolean {
    return family === R38 || family === R69;
}

function groupOf(family: number): Group {
    if (family === CUSTOM) return "custom";
    if (family === R235) return "235";
    if (family === R69) return "69";
    if (family === R38) return "38";
    return "authentic";
}

/** What a packet is read by: the family, whether the custom client's offers carry a noted byte, the items. */
export interface Reading {
    family: number;
    notes: boolean;
    items: ItemLookup;
}

/** `writeUnsignedByteInt`: a byte below 128, else an int with its top bit set. */
export function readUbi(r: Bytes): number {
    return r.peek() < 128 ? r.u8() : r.i32() & 0x7fffffff;
}

/** `writeUnsignedShortInt`: a short up to 32767, else an int with its top bit set. */
export function readUsi(r: Bytes): number {
    return r.peek() < 128 ? r.u16() : r.i32() & 0x7fffffff;
}

/** `DataConversions.hashToUsername`: a base-37 name hash as the name it stands for. */
export function hashToUsername(hash: bigint): string {
    if (hash < 0n || hash >= 1n << 63n) return "invalid_name";
    let s = "";
    let l = hash;
    while (l !== 0n) {
        const i = Number(l % 37n);
        l /= 37n;
        if (i === 0) s = " " + s;
        else if (i < 27) s = String.fromCharCode(l % 37n === 0n ? i + 64 : i + 96) + s;
        else s = String.fromCharCode(i + 21) + s;
    }
    return s;
}

const UTF8 = new TextDecoder();

function rest(r: Bytes): string {
    return UTF8.decode(r.take(r.left()));
}

function def(items: ItemLookup, id: number): ItemDef {
    const d = items(id);
    if (!d) throw new Error(`no definition of item ${id}`);
    return d;
}

/** Reads one packet of the client state, `op` the custom client's opcode; false for one it does not read. */
export function applyClient(c: ClientState, at: Reading, op: number, r: Bytes): boolean {
    const g = groupOf(at.family);
    const r115 = at.family === R115;
    const items = at.items;
    const amount = (): number =>
        g === "custom" ? r.i32() : g === "235" ? readUsi(r) : g === "38" || g === "69" ? r.u16() : readUbi(r);
    const text = (): string => (g === "custom" ? r.line() : g === "235" ? r.zeroQuoted() : rest(r));
    const name = (): string => (g === "custom" ? r.line() : g === "235" ? r.zeroQuoted() : hashToUsername(r.u64()));
    const offer = (): Offered[] => {
        const out: Offered[] = [];
        for (let n = r.u8(); n > 0; n--) {
            const id = r.u16();
            const noted = g === "custom" && at.notes ? r.u8() !== 0 : false;
            out.push({id, amount: g === "38" || g === "69" ? r.u16() : r.i32(), noted});
        }
        return out;
    };
    /** An inventory item's id with its worn flag in bit 15, then its amount where it is sent. */
    const held = (noted: boolean): HeldItem => {
        const v = r.u16();
        const id = v & 0x7fff;
        const custom = g === "custom";
        const isNoted = custom ? r.u8() !== 0 : noted;
        const sent = def(items, id).stackable || isNoted;
        return {id, amount: sent ? amount() : 1, wielded: v >= 0x8000, noted: isNoted};
    };
    const exchange = (index: number): Exchange => ({
        stage: "offer",
        with: index,
        withName: null,
        theirs: [],
        mine: g === "custom" ? [] : null,
        rules: null,
        accepted: false,
        otherAccepted: false,
    });
    switch (op) {
        case 53:
            c.inventory = inventory(r, g, items, held);
            return true;
        case 90: {
            const slot = r.u8();
            // An unworn iron mace (id 0) goes as a slot's id and amount of 0 and an int 0: the client reads the id alone.
            const item = held(false);
            if (slot >= c.inventory.length) c.inventory.push(item);
            else c.inventory[slot] = item;
            return true;
        }
        case 123:
            c.inventory.splice(r.u8(), 1);
            return true;
        case 254:
            c.equipment.clear();
            for (let n = r.u8(); n > 0; n--) {
                const slot = r.u8();
                const id = r.u16();
                c.equipment.set(slot, {id, amount: def(items, id).stackable ? r.i32() : 1});
            }
            return true;
        case 255: {
            const slot = r.u8();
            const id = r.u16();
            if (id === 0xffff) c.equipment.delete(slot);
            else c.equipment.set(slot, {id, amount: def(items, id).stackable ? r.i32() : 1});
            return true;
        }
        case 153: {
            const bytes = [r.u8(), r.u8(), r.u8(), r.u8(), r.u8()];
            c.equipmentStats = g === "custom" ? [r.i32(), r.i32(), r.i32(), r.i32(), r.i32()] : bytes;
            return true;
        }
        case 156:
            stats(c, r, g, r115);
            return true;
        case 159: {
            const skill = r.u8();
            const current = r.u8();
            const base = r.u8();
            const xp = r.i32() >>> 0;
            if (c.stats) {
                c.stats.current[skill] = current;
                c.stats.base[skill] = base;
                if (c.stats.xp) c.stats.xp[skill] = xp;
            }
            return true;
        }
        case 33: {
            const skill = r.u8();
            const xp = r.i32() >>> 0;
            if (c.stats?.xp) c.stats.xp[skill] = xp;
            return true;
        }
        case 5:
            quests(c, r, g);
            return true;
        case 206:
            c.prayers = Array.from(r.take(r.left()), (b) => b !== 0);
            return true;
        case 114:
            if (g === "custom") r.skip(2);
            c.fatigue = r.u16();
            return true;
        case 244:
            if (g === "custom") r.skip(2);
            c.sleep.fatigue = r.u16();
            return true;
        case 129:
            c.combatStyle = r.u8();
            return true;
        case 240:
            if (g === "38" || g === "69") {
                r.u8();
                const camera = r.u8();
                r.u8();
                c.settings = {camera, mouse: r.u8(), sound: null};
            } else {
                c.settings = {camera: r.u8(), mouse: r.u8(), sound: r115 ? null : r.u8()};
            }
            return true;
        case 51:
            if (g === "38" || g === "69") {
                const hidden = r.u8();
                c.privacy = {chat: r.u8(), private: r.u8(), trade: r.u8(), duel: null, hidden};
            } else {
                c.privacy = {chat: r.u8(), private: r.u8(), trade: r.u8(), duel: r.u8(), hidden: null};
            }
            return true;
        case 149:
            friend(c, friendUpdate(r, g, name));
            return true;
        case 71: {
            const list: Friend[] = [];
            for (let n = r.u8(); n > 0; n--) {
                const friendName = hashToUsername(r.u64());
                const world = r.u8();
                list.push({name: friendName, online: world !== 0, world: world === 0 ? null : world});
            }
            c.friends = list;
            return true;
        }
        case 109: {
            const names: string[] = [];
            for (let n = r.u8(); n > 0; n--) {
                if (g === "custom" || g === "235") {
                    names.push(name());
                    name();
                    name();
                    name();
                } else {
                    names.push(hashToUsername(r.u64()));
                }
            }
            c.ignores = names;
            return true;
        }
        case 131:
            message(c, r, g, text);
            return true;
        case 222:
        case 89:
            c.box = {text: text(), big: op === 222};
            return true;
        case 245: {
            const options: string[] = [];
            for (let n = r.u8(); n > 0; n--) {
                options.push(g === "custom" || g === "235" ? text() : UTF8.decode(r.counted()));
            }
            c.menu = options;
            return true;
        }
        case 252:
            c.menu = null;
            return true;
        case 42: {
            const count = g === "custom" ? r.u16() : r.u8();
            const max = g === "custom" ? r.u16() : r115 ? null : r.u8();
            const list: {id: number; amount: number}[] = [];
            for (let n = count; n > 0; n--) list.push({id: r.u16(), amount: amount()});
            c.bank = {open: true, max, items: list};
            return true;
        }
        case 249: {
            // An amount of 0 takes the slot out, the rest moving up; a slot past the end is added.
            const slot = r.u8();
            const id = r.u16();
            const n = amount();
            const list = c.bank.items;
            if (n === 0) {
                if (slot < list.length) list.splice(slot, 1);
            } else if (slot >= list.length) {
                list.push({id, amount: n});
            } else {
                list[slot] = {id, amount: n};
            }
            return true;
        }
        case 203:
            c.bank.open = false;
            return true;
        case 150:
            preset(c, r, items);
            return true;
        case 101: {
            const count = r.u8();
            const general = r.u8() !== 0;
            const sellModifier = r.u8();
            const buyModifier = r.u8();
            const whole = g === "custom" || g === "235";
            const sensitivity = whole ? r.u8() : null;
            const list: {id: number; amount: number; base: number}[] = [];
            for (let n = count; n > 0; n--) {
                const id = r.u16();
                const stock = r.u16();
                list.push({id, amount: stock, base: whole ? r.u16() : stock + r.s8()});
            }
            c.shop = {open: true, general, sellModifier, buyModifier, sensitivity, items: list};
            return true;
        }
        case 137:
            c.shop.open = false;
            return true;
        case 92:
            c.trade = exchange(r.u16());
            return true;
        case 97:
            if (c.trade) {
                c.trade.theirs = offer();
                if (g === "custom") c.trade.mine = offer();
                c.trade.accepted = false;
                c.trade.otherAccepted = false;
            }
            return true;
        case 15:
            if (c.trade) c.trade.accepted = r.u8() !== 0;
            return true;
        case 162:
            if (c.trade) c.trade.otherAccepted = r.u8() !== 0;
            return true;
        case 20:
            if (c.trade) confirm(c.trade, name(), offer(), offer());
            return true;
        case 128:
            c.trade = null;
            return true;
        case 176:
            c.duel = exchange(r.u16());
            c.duel.mine = null;
            c.duel.rules = [false, false, false, false];
            return true;
        case 6:
            if (c.duel) {
                c.duel.theirs = offer();
                c.duel.accepted = false;
                c.duel.otherAccepted = false;
            }
            return true;
        case 30:
            if (c.duel) {
                c.duel.rules = [r.u8() !== 0, r.u8() !== 0, r.u8() !== 0, r.u8() !== 0];
                c.duel.accepted = false;
                c.duel.otherAccepted = false;
            }
            return true;
        case 210:
            if (c.duel) c.duel.accepted = r.u8() !== 0;
            return true;
        case 253:
            if (c.duel) c.duel.otherAccepted = r.u8() !== 0;
            return true;
        case 172:
            if (c.duel) {
                confirm(c.duel, name(), offer(), offer());
                c.duel.rules = [r.u8() !== 0, r.u8() !== 0, r.u8() !== 0, r.u8() !== 0];
            }
            return true;
        case 225:
            c.duel = null;
            return true;
        case 117:
            if (!c.sleep.open) c.sleep.fatigue = c.fatigue;
            c.sleep.open = true;
            c.sleep.wrongWord = false;
            return true;
        case 194:
            c.sleep.wrongWord = true;
            return true;
        case 84:
            c.sleep = {open: false, fatigue: null, wrongWord: false};
            return true;
        case 83:
            c.deaths++;
            return true;
        case 4:
            c.loggedOut = true;
            return true;
        case 183:
            c.cantLogout++;
            return true;
        default:
            return false;
    }
}

/** The client's inventory slots and its eleven equipment slots, which the server's fourteen fold into. */
const PRESET_INVENTORY = 30;
const PRESET_EQUIPMENT = 11;

/**
 * Packet 150, the custom client's alone (the custom Generator's BankPreset): the preset's number, then each of the
 * server's thirty inventory slots and fourteen equipment slots as a byte of 255 where it is empty, else the id, the
 * inventory's noted byte, and the amount for an item that stacks or (in the inventory) is noted. The client folds the
 * server's equipment slots 5 to 7 onto 0 to 2 and those past 7 down three, a later slot over an earlier
 * (PacketHandler.java:2922-2943).
 */
function preset(c: ClientState, r: Bytes, items: ItemLookup): void {
    const slot = r.u16();
    const inventory: (Offered | null)[] = Array.from({length: PRESET_INVENTORY}, () => null);
    for (let i = 0; i < PRESET_INVENTORY; i++) {
        if (r.peek() === 0xff) {
            r.skip(1);
            continue;
        }
        const id = r.u16();
        const noted = r.u8() === 1;
        inventory[i] = {id, amount: def(items, id).stackable || noted ? r.i32() : 1, noted};
    }
    const equipment: ({id: number; amount: number} | null)[] = Array.from({length: PRESET_EQUIPMENT}, () => null);
    for (let i = 0; i < PRESET_EQUIPMENT + 3; i++) {
        if (r.peek() === 0xff) {
            r.skip(1);
            continue;
        }
        const id = r.u16();
        const amount = def(items, id).stackable ? r.i32() : 1;
        equipment[i >= 5 && i <= 7 ? i - 5 : i > 7 ? i - 3 : i] = {id, amount};
    }
    c.presets ??= [];
    while (c.presets.length <= slot) c.presets.push({inventory: [], equipment: []});
    c.presets[slot] = {inventory, equipment};
}

function inventory(r: Bytes, g: Group, items: ItemLookup, held: (noted: boolean) => HeldItem): HeldItem[] {
    const out: HeldItem[] = [];
    if (g === "69") {
        // Bits: a 10-bit id, the worn bit for an item that is worn, 16 bits of amount for one that stacks; no count, the
        // last byte padded.
        const bits = new Bits(r);
        while (bits.left() >= 10) {
            const id = bits.read(10);
            const d = def(items, id);
            const wielded = d.wearable ? bits.read(1) !== 0 : false;
            out.push({id, amount: d.stackable ? bits.read(16) : 1, wielded, noted: false});
        }
        r.skip(r.left());
        return out;
    }
    if (g === "38") {
        // No count: each item's id with the worn bit, then a short amount, 0 for one that is not sent.
        while (r.left() >= 4) {
            const v = r.u16();
            const id = v & 0x7fff;
            const n = r.u16();
            out.push({id, amount: def(items, id).stackable ? n : 1, wielded: v >= 0x8000, noted: false});
        }
        return out;
    }
    for (let n = r.u8(); n > 0; n--) {
        if (g === "custom") {
            const id = r.u16();
            const wielded = r.u8() !== 0;
            const noted = r.u8() !== 0;
            const sent = def(items, id).stackable || noted;
            out.push({id, amount: sent ? r.i32() : 1, wielded, noted});
        } else {
            out.push(held(false));
        }
    }
    return out;
}

/**
 * 38's nineteen skills in its order: attack, defense, strength, hits, ranged, thieving, influence, the good and the
 * evil prayer, the good and the evil magic, cooking, tailoring, woodcutting, firemaking, crafting, smithing, mining,
 * herblaw.
 */
const SKILLS_38 = 19;

function stats(c: ClientState, r: Bytes, g: Group, r115: boolean): void {
    const n = g === "custom" ? (r.left() - 1) / 6 : g === "38" ? SKILLS_38 : g === "69" || r115 ? 16 : 18;
    const current: number[] = [];
    const base: number[] = [];
    for (let i = 0; i < n; i++) current.push(r.u8());
    for (let i = 0; i < n; i++) base.push(r.u8());
    let xp: number[] | null = null;
    if (g !== "38" && g !== "69") {
        xp = [];
        for (let i = 0; i < n; i++) xp.push(r.i32() >>> 0);
    }
    c.stats = {current, base, xp};
    if (g !== "38") c.questPoints = r.u8();
}

function quests(c: ClientState, r: Bytes, g: Group): void {
    if (g !== "custom") {
        c.quests = Array.from(r.take(50), (b, id) => ({id, stage: null, name: null, complete: b !== 0}));
        return;
    }
    if (r.u8() === 0) {
        const list: Quest[] = [];
        for (let n = r.u8(); n > 0; n--) {
            const id = r.i32();
            const stage = r.i32();
            list.push({id, stage, name: r.line(), complete: stage < 0});
        }
        c.quests = list;
        return;
    }
    const id = r.i32();
    const stage = r.i32();
    const q = c.quests?.find((x) => x.id === id);
    if (q) {
        q.stage = stage;
        q.complete = stage < 0;
    }
}

function friendUpdate(r: Bytes, g: Group, name: () => string): Friend {
    if (g === "custom" || g === "235") {
        const friendName = name();
        name();
        const status = r.u8();
        const world = r.left() > 0 ? name() : null;
        return {name: friendName, online: (status & 6) !== 0, world};
    }
    const friendName = hashToUsername(r.u64());
    const world = r.u8();
    return {name: friendName, online: world !== 0, world: world === 0 ? null : world};
}

/** A friend's update: the friend of that name changed, or added. */
function friend(c: ClientState, f: Friend): void {
    const key = f.name.toLowerCase();
    const i = c.friends.findIndex((x) => x.name.toLowerCase() === key);
    if (i >= 0) c.friends[i] = f;
    else c.friends.push(f);
}

function message(c: ClientState, r: Bytes, g: Group, text: () => string): void {
    let m: Message;
    if (g === "custom" || g === "235") {
        if (g === "custom") r.i32();
        const type = r.u8();
        const info = r.u8();
        const body = text();
        const sender = (info & 1) !== 0 ? text() : null;
        if (sender !== null) text();
        m = {type, text: body, sender};
    } else {
        const body = text();
        // 69's and 38's logout is this line (the server's rev69 Generator).
        if ((g === "38" || g === "69") && body === "@sys@k") {
            c.loggedOut = true;
            return;
        }
        m = {type: null, text: body, sender: null};
    }
    c.messages.push(m);
    if (c.messages.length > MESSAGES) c.messages.splice(0, c.messages.length - MESSAGES);
}

/** The confirm screen: the other's name and both offers, and neither side's accept of it yet. */
function confirm(e: Exchange, withName: string, theirs: Offered[], mine: Offered[]): void {
    e.stage = "confirm";
    e.withName = withName;
    e.theirs = theirs;
    e.mine = mine;
    e.accepted = false;
    e.otherAccepted = false;
}

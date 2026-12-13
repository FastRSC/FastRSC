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
import {decipher, decodeWords, decompress} from "./chat.ts";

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
    /** The custom and 235 clients' name it had before its last rename (friendListOld), "" for none. */
    formerName?: string;
}

/** An ignored name and, from the custom and 235 clients, the name it had before (ignoreListArg1), "" for none. */
export interface Ignore {
    name: string;
    formerName?: string;
}

export interface Message {
    /** The custom and 235 clients' message type; null where the text alone is sent. */
    type: number | null;
    text: string;
    sender: string | null;
    /** The custom client's colour for it, where the server names one (PacketHandler.java:788-790). */
    colour: string | null;
}

/**
 * A line the client shows (its showMessage, mudclient.java:16100-16205), from a packet: a server message, a private
 * message, a friend's login or logout, a player's chat, the character's own quest line, an NPC's line to it.
 */
export interface Shown {
    /** MessageType's id; null where the family sends the text alone. */
    type: number | null;
    text: string;
    sender: string | null;
    colour: string | null;
    /** The crown the line carries; 0 for none. */
    crown: number;
    /** The name the client keeps with the line for its menu: a player's, a server message's clan. */
    formerName: string | null;
    /** A player's line: what the client puts before the name (PacketHandler.java:2648-2662, :2671). */
    player?: {group: number | null; clanTag: string | null; muted: boolean; tutorial: boolean};
    /** An NPC's line to the character: the NPC's id, whose name the client puts first (PacketHandler.java:1898-1901). */
    npc?: number;
}

/** MessageType ids (orsc/enumerations/MessageType.java). */
export const GAME = 0;
export const PRIVATE_RECEIVE = 1;
export const PRIVATE_SEND = 2;
export const QUEST = 3;
export const CHAT = 4;
export const FRIEND_STATUS = 5;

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
    /**
     * `natureRuneProtection`: the custom client's C_WANT_NATURE_RUNE_PROTECTION, the last of its options (byte index 46,
     * PacketHandler.java:2157); null where the client has none.
     */
    settings: {camera: number; mouse: number; sound: number | null; natureRuneProtection: boolean | null} | null;
    privacy: {chat: number; private: number; trade: number; duel: number | null; hidden: number | null} | null;
    friends: Friend[];
    ignores: Ignore[];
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
    /** The last {@link MESSAGES} lines the client's packets show, oldest first, each a new object. */
    shown: Shown[];
    /** The character as its own look names it: its name, group and clan tag; null until the look is sent. */
    self: {name: string; group: number | null; clanTag: string | null} | null;
    /** The custom client's options of packet 240; null until sent. */
    options: CustomOptions | null;
    /** Packet 147's kill counts: all NPCs killed, the last one's id (-1 for none), its kills. */
    kills: {total: number; lastNpc: number; recent: number} | null;
    /** Packets 111 and 115: whether on Tutorial Island with its skip offered, and in the black hole. */
    tutorial: boolean;
    blackHole: boolean;
    /** Packet 116: whether in a party (Party.putParty, PacketHandler.java:711-742). */
    party: boolean;
    /**
     * Packet 116's members as the client's Party arrays hold them: a party sent writes its first `partyCount`, and the
     * rest, and all of them once it is left, stay as they were.
     */
    partyMembers: PartyMember[];
    /** SocialLists.partyListCount. */
    partyCount: number;
    /** Party.isPartyLeader: set by the party sent, cleared once it is left (Party.update, Party.java:141-145). */
    partyLeader: boolean;
    /** Packet 116's settings (3): who may kick, who may invite, who may join by search; and the two allowed flags. */
    partySettings: number[];
    partyAllowed: boolean[];
    /** The last invitation (2), and how many have come, each opening the invitation box. */
    partyInvitation: {by: string; party: string; count: number} | null;
    /** The parties the search found (4), as the client's PartyInterface.readPartys holds them. */
    partiesFound: PartyFound[];
    sleep: {open: boolean; fatigue: number | null; wrongWord: boolean};
    /** The word's image packet 117 carried (an image file); null for none, as the seed's sleep screen has none. */
    sleepImage: Uint8Array | null;
    /**
     * The custom client's fatigue in percent (114's first short), and its sleep screen's (244's; PacketHandler.java:423-431).
     */
    fatiguePercent: number | null;
    sleepPercent: number | null;
    deaths: number;
    loggedOut: boolean;
    cantLogout: number;
}

export const MESSAGES = 100;

/**
 * The equipment tab's slot of a server's wield position, as the client keeps it (PacketHandler.java:1678-1685,
 * 1716-1723): the two-piece helmet, body and legs positions share the first three slots, and those past them sit three
 * nearer.
 */
export function tabSlot(position: number): number {
    if (position >= 5 && position <= 7) return position - 5;
    return position > 7 ? position - 3 : position;
}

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
        shown: [],
        self: null,
        options: null,
        kills: null,
        tutorial: false,
        blackHole: false,
        party: false,
        partyMembers: [],
        partyCount: 0,
        partyLeader: false,
        partySettings: [0, 0, 0],
        partyAllowed: [false, false],
        partyInvitation: null,
        partiesFound: [],
        sleep: {open: false, fatigue: null, wrongWord: false},
        sleepImage: null,
        fatiguePercent: null,
        sleepPercent: null,
        deaths: 0,
        loggedOut: false,
        cantLogout: 0,
    };
}

/**
 * The custom client's options after the sound in its game settings, by position (updateOptionsMenuSettings,
 * PacketHandler.java:2124-2157): from `volumeFunction` on, each is the byte index packet 111 sets it by less 13. The
 * Android client's (osConfig) run from `volumeFunction` to `lastZoom`, with `androidInventory` and `statusBar`.
 */
export const OPTION = {
    combatStyle: 0,
    /** settingsBlockGlobal: 1 none hidden, 2 all, 3 PK, 4 general. */
    blockGlobal: 1,
    /** clanInviteBlockSetting, which the panel shows as Receive when set. */
    clanInvite: 2,
    /** C_VOLUME_FUNCTION: 0 rotate, 1 zoom, 2 volume. */
    volumeFunction: 3,
    /** C_SWIPE_TO_ROTATE_MODE, C_SWIPE_TO_SCROLL_MODE and C_SWIPE_TO_ZOOM_MODE: 0 unset, 1 normal, 2 inverted. */
    swipeRotate: 4,
    swipeScroll: 5,
    /** C_LONG_PRESS_TIMER: the long press, in 50 ms. */
    longPress: 6,
    /** C_MENU_SIZE: the right-click menu's font. */
    fontSize: 7,
    holdAndChoose: 8,
    swipeZoom: 9,
    lastZoom: 10,
    batchProgressBar: 11,
    experienceDrops: 12,
    hideRoofs: 13,
    hideFog: 14,
    /** C_SHOW_GROUND_ITEMS: 0 all, 1 none, 2 only bones, 3 no bones, 4 no ashes. */
    groundItems: 15,
    messageTabSwitch: 16,
    sideMenu: 17,
    killFeed: 18,
    /** C_FIGHT_MENU: 0 never, 1 in combat, 2 always. */
    fightMenu: 19,
    /** C_EXPERIENCE_COUNTER: 0 never, 1 recent, 2 always. */
    experienceCounter: 20,
    inventoryCount: 21,
    nameClanTag: 22,
    partyInvite: 23,
    androidInventory: 24,
    totalKills: 25,
    customUi: 26,
    hideLoginBox: 27,
    blockGlobalFriend: 28,
    hideUndergroundFlicker: 29,
    /** C_STATUS_BAR: 0 icons and text, 1 icons, 2 text, 3 none. */
    statusBar: 30,
    recentKills: 31,
    groundItemNames: 32,
    natureRuneProtection: 33,
} as const;

/** How many options packet 240 carries after the sound. */
const CUSTOM_OPTIONS = 34;

/**
 * The client's own values before packet 240 sets them (orsc/Config.java:38-62, mudclient.java:423, :586, :721;
 * osConfig.java:11-20, the PC and Android clients' alike): hold and choose on, the swipes normal, a long press of 5, the
 * menu's font 3, the last zoom 75, the fight menu and the experience counter 1, nature rune protection on, the rest 0.
 */
export const OPTION_DEFAULTS: readonly number[] = (() => {
    const b = new Array<number>(CUSTOM_OPTIONS).fill(0);
    const on = [OPTION.holdAndChoose, OPTION.swipeRotate, OPTION.swipeScroll, OPTION.swipeZoom, OPTION.fightMenu];
    for (const i of [...on, OPTION.experienceCounter, OPTION.natureRuneProtection]) b[i] = 1;
    b[OPTION.longPress] = 5;
    b[OPTION.fontSize] = 3;
    b[OPTION.lastZoom] = 75;
    return b;
})();

/** The custom client's options: the bytes as packet 240 sent them, and those the chat box, overlay and camera read. */
export interface CustomOptions {
    /** By {@link OPTION} position. */
    bytes: number[];
    hideRoofs: boolean;
    hideFog: boolean;
    messageTabSwitch: boolean;
    sideMenu: boolean;
    totalKills: boolean;
    recentKills: boolean;
}

export function customOptions(bytes: number[]): CustomOptions {
    const on = (i: number) => bytes[i] === 1;
    return {
        bytes,
        hideRoofs: on(OPTION.hideRoofs),
        hideFog: on(OPTION.hideFog),
        messageTabSwitch: on(OPTION.messageTabSwitch),
        sideMenu: on(OPTION.sideMenu),
        totalKills: on(OPTION.totalKills),
        recentKills: on(OPTION.recentKills),
    };
}

/**
 * Packet 111 the options panel sends for one past the three game settings, applied to the client's own copy as the
 * client sets it before sending (handleGeneralSettingsClicks, mudclient.java:10167-10486; handleSocialSettingsClicks,
 * :10539-10566; handleAndroidSettingsClicks, :10644-10733): the server stores those and sends nothing back (GameSettingHandler.java:22-99). Index 11 sends the clan
 * setting inverted, and 36 the client's own party setting, which C_PARTY_INV flips beside.
 */
export function applyOption(c: ClientState, index: number, value: number): void {
    const bytes = [...(c.options?.bytes ?? OPTION_DEFAULTS)];
    if (index === 9) bytes[OPTION.blockGlobal] = value;
    else if (index === 11) bytes[OPTION.clanInvite] = value === 1 ? 0 : 1;
    else if (index === 36) bytes[OPTION.partyInvite] = bytes[OPTION.partyInvite] === 1 ? 0 : 1;
    else if (index >= 16 && index - 13 < CUSTOM_OPTIONS) bytes[index - 13] = value;
    else return;
    // In place: the GUI's model holds the same object.
    if (c.options === null) c.options = customOptions(bytes);
    else Object.assign(c.options, customOptions(bytes));
    if (c.settings !== null && c.settings.natureRuneProtection !== null) {
        c.settings.natureRuneProtection = bytes[OPTION.natureRuneProtection] === 1;
    }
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

/** One of a party's members as updateParty reads it (PacketHandler.java:718-731), its bytes signed as getByte's. */
export interface PartyMember {
    name: string;
    /** partyRank: 1 for the leader. */
    rank: number;
    online: number;
    curHp: number;
    maxHp: number;
    level: number;
    skull: number;
    /** pMemD: damaged, which the window shows for 500 frames after (PartyGUI.java:55-57). */
    damaged: number;
    /** partyMembersTotal: the party's size, which the player menu reads of the first member (mudclient.java:1458). */
    total: number;
    inCombat: number;
    shareLoot: number;
    shareExp: number;
    /** expShared, a signed long in decimal. */
    expShared: string;
}

/** A party the search found (PacketHandler.java:753-763): its id, size, search setting, points and rank. */
export interface PartyFound {
    id: number;
    members: number;
    canJoin: number;
    points: number;
    rank: number;
}

/**
 * updateParty (PacketHandler.java:711-765): the party sent (0) puts the client in one with its members and leaving it
 * (1) takes it out; an invitation (2), the settings (3) and the parties found (4) are kept for the party's screens.
 */
function party(c: ClientState, r: Bytes): void {
    const action = r.u8();
    if (action === 0) {
        r.line();
        c.partyLeader = r.s8() === 1;
        c.partyCount = r.s8();
        const members = c.partyMembers.slice();
        for (let i = 0; i < c.partyCount; i++) {
            const name = r.line();
            const [rank, online, curHp, maxHp, level, skull, damaged] = [
                r.s8(),
                r.s8(),
                r.s8(),
                r.s8(),
                r.s8(),
                r.s8(),
                r.s8(),
            ];
            const shareLoot = r.s8();
            const total = r.s8();
            const inCombat = r.s8();
            const shareExp = r.s8();
            const expShared = BigInt.asIntN(64, r.u64()).toString();
            members[i] = {
                name,
                rank,
                online,
                curHp,
                maxHp,
                level,
                skull,
                damaged,
                total,
                inCombat,
                shareLoot,
                shareExp,
                expShared,
            };
        }
        c.partyMembers = members;
        c.party = true;
    } else if (action === 1) {
        c.party = false;
        c.partyLeader = false;
    } else if (action === 2) {
        const by = r.line();
        const named = r.line();
        c.partyInvitation = {by, party: named, count: (c.partyInvitation?.count ?? 0) + 1};
    } else if (action === 3) {
        c.partySettings = [r.s8(), r.s8(), r.s8()];
        c.partyAllowed = [r.s8() === 1, r.s8() === 1];
    } else if (action === 4) {
        const found: PartyFound[] = [];
        for (let n = r.u16(); n > 0; n--) {
            found.push({id: r.u16(), members: r.s8(), canJoin: r.s8(), points: r.i32(), rank: r.u16()});
        }
        c.partiesFound = found;
    }
    r.skip(r.left());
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
                const slot = tabSlot(r.u8());
                const id = r.u16();
                c.equipment.set(slot, {id, amount: def(items, id).stackable ? r.i32() : 1});
            }
            return true;
        case 255: {
            const slot = tabSlot(r.u8());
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
            if (g === "custom") c.fatiguePercent = r.u16();
            c.fatigue = r.u16();
            return true;
        case 244:
            if (g === "custom") c.sleepPercent = r.u16();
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
                c.settings = {camera, mouse: r.u8(), sound: null, natureRuneProtection: null};
            } else {
                const camera = r.u8();
                const mouse = r.u8();
                const sound = r115 ? null : r.u8();
                // updateOptionsMenuSettings (PacketHandler.java:2120-2158): the custom client's options follow the
                // sound's, 34 bytes, in order, the protection last.
                const o = g === "custom" ? Array.from(r.take(CUSTOM_OPTIONS)) : null;
                const natureRuneProtection = o === null ? null : o[OPTION.natureRuneProtection] === 1;
                c.settings = {camera, mouse, sound, natureRuneProtection};
                if (o !== null) c.options = customOptions(o);
            }
            return true;
        case 147:
            c.kills = {total: r.i32(), lastNpc: r.i32(), recent: r.i32()};
            return true;
        case 111:
            c.tutorial = r.u8() !== 0;
            return true;
        case 115:
            c.blackHole = r.u8() !== 0;
            return true;
        case 116:
            party(c, r);
            return true;
        case 120:
            privateMessage(c, r, at.family, g, name);
            return true;
        case 87: {
            // sendPrivateMessage (PacketHandler.java:927-931): the client's own line, shown as sent.
            const to = name();
            pushShown(c, {type: PRIVATE_SEND, text: decipher(r), sender: to, colour: null, crown: 0, formerName: to});
            return true;
        }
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
            // updateIgnoreList (PacketHandler.java:901-910): the shown name, the listed one, the former shown name and
            // the former listed one, which the server writes as two pairs of the same name.
            const names: Ignore[] = [];
            for (let n = r.u8(); n > 0; n--) {
                if (g === "custom" || g === "235") {
                    name();
                    const listed = name();
                    const formerName = name();
                    name();
                    names.push({name: listed, formerName});
                } else {
                    names.push({name: hashToUsername(r.u64())});
                }
            }
            c.ignores = names;
            return true;
        }
        case 237:
            if (g !== "custom" && g !== "235") return false;
            ignore(c, r, name);
            return true;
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
            if (!c.sleep.open) {
                c.sleep.fatigue = c.fatigue;
                c.sleepPercent = c.fatiguePercent;
            }
            c.sleep.open = true;
            c.sleep.wrongWord = false;
            c.sleepImage = r.left() > 0 ? r.take(r.left()).slice() : null;
            return true;
        case 194:
            c.sleep.wrongWord = true;
            return true;
        case 84:
            c.sleep = {open: false, fatigue: null, wrongWord: false};
            c.sleepImage = null;
            c.sleepPercent = null;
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

/** A friend's update, with the name it had where the update is a rename (the custom and 235 clients' status bit 1). */
interface FriendUpdate {
    friend: Friend;
    renamedFrom: string | null;
}

function friendUpdate(r: Bytes, g: Group, name: () => string): FriendUpdate {
    if (g === "custom" || g === "235") {
        const friendName = name();
        const formerName = name();
        const status = r.u8();
        const world = r.left() > 0 ? name() : null;
        return {
            friend: {name: friendName, online: (status & 6) !== 0, world, formerName},
            renamedFrom: (status & 1) !== 0 ? formerName : null,
        };
    }
    const friendName = hashToUsername(r.u64());
    const world = r.u8();
    return {friend: {name: friendName, online: world !== 0, world: world === 0 ? null : world}, renamedFrom: null};
}

/**
 * A friend's update: the friend of that name (or, renamed, of its former name) changed, or added. A friend held with
 * no world that comes with one has logged in, one with a world that comes without has logged out
 * (sendConnectionMessage, PacketHandler.java:796-857).
 */
function friend(c: ClientState, u: FriendUpdate): void {
    const f = u.friend;
    const key = (u.renamedFrom ?? f.name).toLowerCase();
    const i = c.friends.findIndex((x) => x.name.toLowerCase() === key);
    if (i < 0) {
        if (u.renamedFrom === null) c.friends.push(f);
        return;
    }
    const was = c.friends[i];
    const status = (text: string): void =>
        pushShown(c, {type: FRIEND_STATUS, text, sender: null, colour: null, crown: 0, formerName: null});
    if (was.world === null && f.world !== null) status(`${f.name} has logged in`);
    if (was.world !== null && f.world === null) status(`${f.name} has logged out`);
    c.friends[i] = f;
}

/**
 * ignoreListNameChangeFailure (PacketHandler.java:859-899): a rename finds the name it had and takes the new one; an
 * add of a name held does nothing; else the name is added.
 */
function ignore(c: ClientState, r: Bytes, name: () => string): void {
    const shown = name();
    let replace = name();
    if (replace.length === 0) replace = shown;
    const formerName = name();
    let find = name();
    if (find.length === 0) find = shown;
    const renamed = r.u8() === 1;
    for (const i of c.ignores) {
        if (renamed) {
            if (i.name === find) {
                i.name = replace;
                i.formerName = formerName;
                return;
            }
        } else if (i.name === replace) {
            return;
        }
    }
    if (!renamed) c.ignores.push({name: replace, formerName});
}

function message(c: ClientState, r: Bytes, g: Group, text: () => string): void {
    let m: Message;
    let crown = 0;
    let clan: string | null = null;
    if (g === "custom" || g === "235") {
        if (g === "custom") crown = r.i32();
        const type = r.u8();
        const info = r.u8();
        const body = text();
        const sender = (info & 1) !== 0 ? text() : null;
        if (sender !== null) clan = text();
        const colour = g === "custom" && (info & 2) !== 0 ? text() : null;
        m = {type, text: body, sender, colour};
    } else {
        const body = text();
        // 69's and 38's logout is this line (the server's rev69 Generator).
        if ((g === "38" || g === "69") && body === "@sys@k") {
            c.loggedOut = true;
            return;
        }
        m = {type: null, text: body, sender: null, colour: null};
    }
    shown(c, m, crown, clan);
}

/** A line the client shows itself (showMessage): an examine, a refusal, "Dropping …". */
export function showMessage(c: ClientState, text: string, type: number): void {
    shown(c, {type, text, sender: null, colour: null}, 0, null);
}

function shown(c: ClientState, m: Message, crown: number, clan: string | null): void {
    c.messages.push(m);
    if (c.messages.length > MESSAGES) c.messages.splice(0, c.messages.length - MESSAGES);
    // showMessage with the clan as the former name (PacketHandler.java:774-793).
    pushShown(c, {...m, crown, formerName: clan});
}

/** The characters displayNameToKey keeps besides letters and digits (StringUtil.java:9-15), folded as its toLowerCase. */
const KEY_FOLD: Record<string, string> = {" ": "_", " ": "_", _: "_", "-": "_", "[": "[", "]": "]", "#": "#"};
for (const [from, to] of [
    ["àáâäãÀÁÂÄÃ", "a"],
    ["èéêëÈÉÊË", "e"],
    ["íîïÍÎÏ", "i"],
    ["òóôöõÒÓÔÖÕ", "o"],
    ["ùúûüÙÚÛÜ", "u"],
    ["çÇ", "c"],
    ["ÿŸ", "y"],
    ["ñÑ", "n"],
    ["ß", "b"],
]) {
    for (const ch of from) KEY_FOLD[ch] = to;
}
const SPACING = new Set([" ", " ", "_", "-"]);

/**
 * StringUtil.displayNameToKey (StringUtil.java:165-208): the name trimmed of spacing, 1 to 12 long, its letters and
 * digits lower-cased and the rest folded or dropped; null for none. "global$" stays itself.
 */
export function nameKey(name: string | null): string | null {
    if (name === null) return null;
    if (name.toLowerCase() === "global$") return "global$";
    let left = 0;
    let right = name.length;
    while (right > left && SPACING.has(name[left])) left++;
    while (right > left && SPACING.has(name[right - 1])) right--;
    const n = right - left;
    if (n < 1 || n > 12) return null;
    let key = "";
    for (let i = left; i < right; i++) {
        const ch = name[i];
        if (/[0-9A-Za-z]/.test(ch)) key += ch.toLowerCase();
        else if (ch in KEY_FOLD) key += KEY_FOLD[ch];
    }
    return key.length === 0 ? null : key;
}

/**
 * A line the client shows, the oldest past {@link MESSAGES} gone; a player's chat from a name on the ignore list is not
 * shown (PacketHandler.java:2633-2645).
 */
export function pushShown(c: ClientState, s: Shown): void {
    if (s.type === CHAT && s.player !== undefined) {
        const key = nameKey(s.formerName);
        if (key !== null && c.ignores.some((i) => nameKey(i.name) === key)) return;
    }
    c.shown.push(s);
    if (c.shown.length > MESSAGES) c.shown.splice(0, c.shown.length - MESSAGES);
}

/** The families' ordinals of the 203 generator's (the server's Codecs.generator). */
const R196 = 6;

/**
 * A private message received (receivePrivateMessage, PacketHandler.java:919-925), as each family's generator writes it
 * (the server's `Generator`s' PrivateMessage): the custom client's names, crown and enciphered line; 235's names, crown
 * byte, message id and enciphered line; 115 to 203's name hash, 196 to 203's count, and the line in the family's chat
 * coding; 69's and 38's name hash and plain text.
 */
function privateMessage(c: ClientState, r: Bytes, family: number, g: Group, name: () => string): void {
    let sender: string;
    let formerName: string | null;
    let crown = 0;
    let text: string;
    if (g === "custom" || g === "235") {
        sender = name();
        formerName = name();
        crown = g === "custom" ? r.i32() : r.u8();
        if (g === "235") r.skip(8);
        text = decipher(r);
    } else {
        sender = hashToUsername(r.u64());
        formerName = sender;
        if (g === "69" || g === "38") {
            text = rest(r);
        } else {
            if (family >= R196) r.i32();
            const body = r.take(r.left());
            text = family === R115 ? decodeWords(body).trimEnd() : decompress(body).trimEnd();
        }
    }
    pushShown(c, {type: PRIVATE_RECEIVE, text, sender, colour: null, crown, formerName});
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

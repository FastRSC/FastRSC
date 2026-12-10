// What the stock GUI draws (docs/2026-12-09-map-client.md §13.7), and what a click on it would send (§13.6).

/** An item as the realm defines it (/api/items/defs-full). */
export interface ItemInfo {
    name: string;
    stackable: boolean;
    command: string | null;
    wearable: boolean;
    /** Wielded rather than worn: the client's "Wield" for it. */
    wield: boolean;
    basePrice: number;
}

export interface InvSlot {
    id: number;
    amount: number;
    noted: boolean;
    wielded: boolean;
}

/** The realm's flags the stock GUI reads, as the custom client is sent them; the authentic client's otherwise. */
export interface ClientFlags {
    equipmentTab: boolean;
    certAsNotes: boolean;
    expInfo: boolean;
    fatigue: boolean;
    runecraft: boolean;
    harvesting: boolean;
    levelLimit: number;
    questStartedIndicator: boolean;
    featuresSleep: boolean;
    dropX: boolean;
    bankNotes: boolean;
    /** The custom bank (CustomBankInterface) in place of the stock one. */
    customBanks: boolean;
    membersWorld: boolean;
    /** The client's Custom_Landscape.orsc in place of Authentic_Landscape.orsc: the minimap's terrain. */
    customLandscape: boolean;
}

/** The authentic client's: Client_Base's defaults (orsc/Config.java) on a members' world. */
export const AUTHENTIC_FLAGS: ClientFlags = {
    equipmentTab: false,
    certAsNotes: false,
    expInfo: false,
    fatigue: true,
    runecraft: false,
    harvesting: false,
    levelLimit: 99,
    questStartedIndicator: false,
    featuresSleep: true,
    dropX: false,
    bankNotes: false,
    customBanks: false,
    membersWorld: true,
    customLandscape: false,
};

export interface Stats {
    current: number[];
    base: number[];
    xp: number[];
}

export interface Quest {
    name: string;
    /** Below 0 done, above 0 started. */
    stage: number;
}

export interface BankItem {
    id: number;
    amount: number;
}

export interface Bank {
    items: BankItem[];
    /** What the character last banked, the bank closed (§13.5): read-only, without the quantity rows. */
    memory: boolean;
}

/**
 * A custom bank preset as the client holds it (CustomBankInterface.Preset, :1463-1476, from packet 150,
 * PacketHandler.java:2895-2950): by inventory slot and by equipment slot, null where it is empty.
 */
export interface BankPreset {
    inventory: (Offer | null)[];
    equipment: ({id: number; amount: number} | null)[];
}

export interface Friend {
    name: string;
    online: boolean;
    /** The world it is on: the custom client's world name, an authentic client's world number; null for none. */
    world: string | number | null;
}

/** An item offered in a trade or a duel. */
export interface Offer {
    id: number;
    amount: number;
    noted: boolean;
}

/** A trade or duel window, as the client holds it (own/client.ts's Exchange). */
export interface Exchange {
    stage: "offer" | "confirm";
    /** The other player's name; null where the family sends it only on the confirm screen and it is not yet known. */
    withName: string | null;
    theirs: Offer[];
    /** Null where the family is not sent its own offer back. */
    mine: Offer[] | null;
    /** A duel's rules: no retreat, no magic, no prayer, no weapons. */
    rules: boolean[] | null;
    accepted: boolean;
    otherAccepted: boolean;
}

export interface Shop {
    general: boolean;
    sellModifier: number;
    buyModifier: number;
    sensitivity: number | null;
    items: {id: number; amount: number; base: number}[];
}

/** Where the minimap is drawn round, and what its dots are: tiles, absolute. */
export interface MinimapView {
    self: {x: number; z: number};
    /** The camera's turn, in the client's 0 to 255 (`cameraRotation`); north up at 128. */
    rotation: number;
    npcs: {x: number; z: number}[];
    players: {x: number; z: number; friend: boolean}[];
    items: {x: number; z: number}[];
    /** The scenery the client holds (gameObjectInstanceX and Z), drawn cyan. */
    objects?: {x: number; z: number}[];
}

/**
 * The minimap's terrain: the sprite the client draws for the region it loads with its base at `baseX`, `baseZ` (tiles,
 * absolute) on `plane`, 285 × 285 (World.java:891); null until it is loaded, and for a region its landscape has none of.
 */
export type MinimapTerrain = (plane: number, baseX: number, baseZ: number) => Int32Array | null;

/** What the character's client holds, as far as the stock GUI draws it. */
export interface GuiModel {
    flags: ClientFlags;
    item(id: number): ItemInfo | null;
    inventory: InvSlot[];
    /** The equipment tab's slots (the custom client's), by slot. */
    equipment: Map<number, {id: number; amount: number}>;
    stats: Stats | null;
    questPoints: number | null;
    /** Fatigue in percent. */
    fatigue: number | null;
    combatLevel: number | null;
    /** Armour, WeaponAim, WeaponPower, Magic, Prayer. */
    equipmentStats: number[] | null;
    quests: Quest[] | null;
    prayersOn: boolean[];
    friends: Friend[];
    ignores: string[];
    /** Camera auto or manual, one or two mouse buttons, sound on or off; null for not sent. */
    settings: {camera: number; mouse: number; sound: number | null} | null;
    /** Block chat, private, trade, duel: 1 blocked. */
    privacy: {chat: number; private: number; trade: number; duel: number | null} | null;
    bank: Bank | null;
    /**
     * The custom bank's presets, by number; null for none held, which the editor draws empty as the client does before
     * packet 150 (initPresets, CustomBankInterface.java:1254-1258).
     */
    bankPresets: BankPreset[] | null;
    shop: Shop | null;
    trade: Exchange | null;
    duel: Exchange | null;
    /** The option menu's answers, while it is open. */
    menu: string[] | null;
    /** The server's message box, while it is open. */
    box: {text: string; big: boolean} | null;
    minimap: MinimapView | null;
    terrain: MinimapTerrain | null;
}

/** A model with nothing held, nothing sent and nothing open. */
export function emptyModel(item: (id: number) => ItemInfo | null, flags: ClientFlags = AUTHENTIC_FLAGS): GuiModel {
    return {
        flags,
        item,
        inventory: [],
        equipment: new Map(),
        stats: null,
        questPoints: null,
        fatigue: null,
        combatLevel: null,
        equipmentStats: null,
        quests: null,
        prayersOn: [],
        friends: [],
        ignores: [],
        settings: null,
        privacy: null,
        bank: null,
        bankPresets: null,
        shop: null,
        trade: null,
        duel: null,
        menu: null,
        box: null,
        minimap: null,
        terrain: null,
    };
}

/** getInventoryCount (Client_Base orsc/mudclient.java:11673): a stack's amount, or one for each unstacked item. */
export function inventoryCount(model: GuiModel, id: number): number {
    let count = 0;
    for (const slot of model.inventory) {
        if (slot.id !== id) continue;
        count += model.item(id)?.stackable === true || slot.noted ? slot.amount : 1;
    }
    return count;
}

/**
 * The amount of an "X" entry or button, the client's -2 (orsc/mudclient.java:4236): the amount prompt's, asked when
 * control exists.
 */
export const AMOUNT_X = -2;

/** A command the GUI's element would send, one kind for each of the client's menu actions (MenuItemAction). */
export type Command =
    | {kind: "inv_unequip"; slot: number}
    | {kind: "inv_equip"; slot: number}
    | {kind: "inv_command"; slot: number; command: number}
    | {kind: "inv_command_all"; slot: number}
    | {kind: "inv_use"; slot: number}
    | {kind: "inv_drop"; slot: number}
    | {kind: "inv_drop_x"; slot: number}
    | {kind: "inv_drop_all"; slot: number}
    | {kind: "inv_examine"; id: number; noted: boolean}
    | {kind: "cast_spell"; spell: number}
    | {kind: "prayer"; prayer: number; on: boolean}
    /** `noted`: the custom bank's withdraw-as-note byte (CustomBankInterface.java:1211-1212), false elsewhere. */
    | {kind: "bank_withdraw"; id: number; amount: number; noted: boolean}
    /**
     * `uncert`: the custom bank's Uncert+Deposit of a certificate (CustomBankInterface.java:1039-1056), false elsewhere;
     * the client first sets the server's cert mode to it (packet 199, :1128) where it differs from the last it sent
     * (:1113-1118).
     */
    | {kind: "bank_deposit"; id: number; amount: number; uncert: boolean}
    /** Packet 24 or 26 (CustomBankInterface.java:1186-1201). */
    | {kind: "bank_deposit_all"; from: "inventory" | "equipment"}
    /** Packet 172 with the bank list's index (CustomBankInterface.java:420-422). */
    | {kind: "bank_wield"; index: number}
    /** ITEM_REMOVE_TO_BANK with the equipment slot (CustomBankInterface.java:596-598). */
    | {kind: "bank_unequip"; slot: number}
    /** Packet 28 (CustomBankInterface.java:1307-1313). */
    | {kind: "bank_preset_load"; preset: number}
    /**
     * Packet 27 (saveSetup, CustomBankInterface.java:1285-1305), from the preset editor's lower part (:1341-1345); the
     * client also copies its inventory and equipment into its own copy of the preset (:1301).
     */
    | {kind: "bank_preset_save"; preset: number}
    /**
     * Packet 199 with 2 (swap) or 3 (insert), the dragged bank index, the index it was dropped on (sendItemSwap,
     * CustomBankInterface.java:1144-1155).
     */
    | {kind: "bank_rearrange"; from: number; to: number; insert: boolean}
    /**
     * Packet 199 with 4 (swap) or 5 (insert), from and to inventory slots (sendInventoryOrganize,
     * CustomBankInterface.java:1135-1142).
     */
    | {kind: "bank_inventory_rearrange"; from: number; to: number; insert: boolean}
    | {kind: "bank_close"}
    | {kind: "shop_buy"; id: number; amount: number}
    | {kind: "shop_sell"; id: number; amount: number}
    | {kind: "shop_close"}
    | {kind: "trade_offer"; slot: number; amount: number}
    | {kind: "trade_remove"; index: number; amount: number}
    | {kind: "trade_accept"}
    | {kind: "trade_confirm"}
    | {kind: "trade_decline"}
    | {kind: "duel_offer"; slot: number; amount: number}
    /**
     * A stake from the worn items, by index in slot order (getEquipmentItems, orsc/mudclient.java:18339), in the custom
     * client's equipment mode (duelStakeItem, :11405-11411).
     */
    | {kind: "duel_offer_equipment"; index: number; amount: number}
    | {kind: "duel_remove"; index: number; amount: number}
    | {kind: "duel_rule"; rule: number; on: boolean}
    | {kind: "duel_accept"}
    | {kind: "duel_confirm"}
    | {kind: "duel_decline"}
    | {kind: "answer"; option: number}
    | {kind: "box_close"}
    | {kind: "friend_add"}
    | {kind: "friend_remove"; name: string}
    | {kind: "message"; name: string}
    | {kind: "ignore_add"}
    | {kind: "ignore_remove"; name: string}
    /** The value packet 111 carries: 1 camera auto, one mouse button, sound effects off. */
    | {kind: "setting"; setting: "camera" | "mouse" | "sound"; value: number}
    /** The value packet 64 carries: 0 on, 1 friends only, 2 off. */
    | {kind: "privacy"; setting: "chat" | "private" | "trade" | "duel"; value: number}
    | {kind: "logout"}
    | {kind: "equipment_remove"; slot: number}
    /** ITEM_COMMAND_EQUIPTAB (orsc/mudclient.java:13390-13399): the worn item's command `command`. */
    | {kind: "equipment_command"; slot: number; command: number}
    /** ITEM_USE_EQUIPTAB (orsc/mudclient.java:13406-13410). */
    | {kind: "equipment_use"; slot: number}
    /** ITEM_DROP_EQUIPTAB (orsc/mudclient.java:13445-13461): the worn stack, whole. */
    | {kind: "equipment_drop"; slot: number}
    | {kind: "walk_minimap"; x: number; z: number};

/**
 * A menu entry as the client builds one: its label and actor, drawn "label actor", and its priority; `command` null for
 * an entry whose action the client sends nothing for.
 */
export interface MenuEntry {
    label: string;
    actor: string;
    priority: number;
    command: Command | null;
}

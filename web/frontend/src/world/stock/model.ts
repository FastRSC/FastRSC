// What the stock GUI draws (docs/2026-12-09-map-client.md §13.7), and what a click on it would send (§13.6).
import type {CustomOptions, PartyFound, PartyMember} from "../own/client.ts";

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
    /** The flags the client's NPC, scenery and boundary definitions read (entities.json's `flags`). */
    rightClickBank: boolean;
    rightClickTrade: boolean;
    spawnAuctionNpcs: boolean;
    openpkPoints: boolean;
    improvedItemObjectNames: boolean;
    leftclickWebs: boolean;
    batchProgression: boolean;
    /** S_WANT_CLANS: the chat box's fifth tab is "Clan history", else "Report Abuse". */
    clans: boolean;
    /** S_WANT_KEYBOARD_SHORTCUTS: above 0 the option menu's keys answer, above 1 its lines are numbered. */
    keyboardShortcuts: number;
    /** S_SIDE_MENU_TOGGLE: `::overlay` is the client's own, not sent. */
    sideMenuToggle: boolean;
    /**
     * The client's authenticSettings as the realm's config sets it, the Android client's part aside, which touch is
     * (PacketHandler.java:1329-1341): none of its custom options, nature rune protection among them, are offered.
     */
    authenticSettings: boolean;
    /** C_FPS: the client's frames a second, each of which moves the mobs and reads a packet. */
    fps: number;
    /** C_MOVE_PER_FRAME: how far a frame moves a mob. */
    movePerFrame: number;
    /** S_WANT_CUSTOM_RANK_DISPLAY: a staff member's name in chat takes its group's colour (Group.java:35-57). */
    customRankDisplay: boolean;
    /** SERVER_NAME, which the report form names. */
    serverName: string;
    /**
     * The config packet's flags the custom options panel lists its rows by (drawGeneralSettingsOptions,
     * orsc/mudclient.java:9662-10021; drawSocialSettingsOptions, :9494-9659), by their S_ names.
     */
    customUi: boolean;
    experienceDropsToggle: boolean;
    npcKillCounters: boolean;
    showRoofToggle: boolean;
    fogToggle: boolean;
    undergroundFlickerToggle: boolean;
    groundItemToggle: boolean;
    groundItemNames: boolean;
    autoMessageSwitchToggle: boolean;
    killFeed: boolean;
    combatStyleToggle: boolean;
    fightmodeSelectorToggle: boolean;
    experienceCounterToggle: boolean;
    inventoryCountToggle: boolean;
    hideLoginBox: boolean;
    floatingNametags: boolean;
    natureRuneProtection: boolean;
    globalFriend: boolean;
    globalChat: boolean;
    playerCommands: boolean;
    parties: boolean;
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
    rightClickBank: false,
    rightClickTrade: false,
    spawnAuctionNpcs: false,
    openpkPoints: false,
    improvedItemObjectNames: false,
    leftclickWebs: false,
    batchProgression: false,
    clans: false,
    keyboardShortcuts: 0,
    sideMenuToggle: false,
    authenticSettings: true,
    fps: 50,
    movePerFrame: 4,
    customRankDisplay: false,
    serverName: "Runescape",
    customUi: false,
    experienceDropsToggle: false,
    npcKillCounters: false,
    showRoofToggle: false,
    fogToggle: false,
    undergroundFlickerToggle: false,
    groundItemToggle: false,
    groundItemNames: false,
    autoMessageSwitchToggle: false,
    killFeed: false,
    combatStyleToggle: false,
    fightmodeSelectorToggle: false,
    experienceCounterToggle: false,
    inventoryCountToggle: false,
    hideLoginBox: false,
    floatingNametags: false,
    natureRuneProtection: false,
    globalFriend: false,
    globalChat: false,
    playerCommands: false,
    parties: false,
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
    /** The name it had before its last rename (the custom client's friendListOld), "" or absent for none. */
    formerName?: string;
}

/** An ignored name, and the name it had before its last rename (ignoreListArg1), "" or absent for none. */
export interface Ignore {
    name: string;
    formerName?: string;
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
    /** `friend` online on the friend list, `party` an online member of the party the character is in. */
    players: {x: number; z: number; friend: boolean; party?: boolean}[];
    items: {x: number; z: number}[];
    /** The scenery the client holds (gameObjectInstanceX and Z), drawn cyan. */
    objects?: {x: number; z: number}[];
}

/**
 * The minimap's terrain: the sprite the client draws for the region it loads with its base at `baseX`, `baseZ` (tiles,
 * absolute) on `plane`, 285 × 285 (World.java:891); null until it is loaded, and for a region its landscape has none of.
 */
export type MinimapTerrain = (plane: number, baseX: number, baseZ: number) => Int32Array | null;

/**
 * A line the client shows (showMessage, orsc/mudclient.java:16100-16205): its MessageType (null where only the text is
 * sent), text, sender, the colour it names, its crown (0 for none) and the name the client keeps for its menu
 * (`formerName`: a player's name, a server message's clan).
 */
export interface ChatMessage {
    type: number | null;
    text: string;
    sender: string | null;
    colour: string | null;
    crown: number;
    formerName: string | null;
}

/**
 * The custom client's options of packet 240 (updateOptionsMenuSettings, PacketHandler.java:2120-2155) that the GUI
 * reads: C_HIDE_ROOFS, C_HIDE_FOG, C_MESSAGE_TAB_SWITCH, C_SIDE_MENU_OVERLAY, C_TOTAL_NPC_KC, C_RECENT_NPC_KC. A new object each
 * time the server sends them.
 */
/** The custom client's options; C_HIDE_FOG, the Fog option, on fogs the interlaced client nearer (mudclient.java:5346-5357). */
export type ClientOptions = CustomOptions;

/** The sleep screen, while the client sleeps. */
export interface SleepScreen {
    /** The fatigue it shows, in percent. */
    fatigue: number;
    /** The server said the last word was wrong (packet 194), until the next word. */
    wrong: boolean;
    /** The image of the word, as packet 117 carries it (an image file); null where the client holds none. */
    image: Uint8Array | null;
}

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
    ignores: Ignore[];
    /** Camera auto or manual, one or two mouse buttons, sound on or off; null for not sent. */
    settings: {camera: number; mouse: number; sound: number | null; natureRuneProtection: boolean | null} | null;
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
    /** The lines the client's packets show, oldest first, each a new object as it lands. */
    messages: readonly ChatMessage[];
    /** The character's name, as its own look gives it (the client's localPlayer.accountName); null until sent. */
    self: string | null;
    /** The character's group, as its look gives it; null where unknown. */
    group: number | null;
    /** The character's tile (z with its floor's rows), for the wilderness's test; null where unknown. */
    at: {x: number; z: number} | null;
    /** Null for a family not sent them. */
    options: ClientOptions | null;
    /** Packet 147's: the NPCs killed, the last one's id (-1 for none) and its kills; null until sent. */
    kills: {total: number; lastNpc: number; recent: number} | null;
    /** On Tutorial Island with its skip offered, in the black hole, in a party (packets 111, 115, 116). */
    tutorial: boolean;
    blackHole: boolean;
    party: boolean;
    /** The party's members as the client holds them, the first `partyCount` its own (own/client.ts ClientState). */
    partyMembers: readonly PartyMember[];
    partyCount: number;
    /** The party's leadership, settings, last invitation and the parties found, as own/client.ts ClientState has them. */
    partyLeader: boolean;
    partySettings: readonly number[];
    partyAllowed: readonly boolean[];
    partyInvitation: {by: string; party: string; count: number} | null;
    partiesFound: readonly PartyFound[];
    sleep: SleepScreen | null;
    /** In combat (its sprite a combat one): the combat style menu shows (C_FIGHT_MENU 1, the client's default). */
    combat: boolean;
    combatStyle: number | null;
    minimap: MinimapView | null;
    terrain: MinimapTerrain | null;
    /** What the client's next click uses or casts on, while the page plays the character. */
    targeting?: Targeting | null;
}

/**
 * An item chosen to use (selectedItemInventoryIndex, `m_ig` its name: an inventory slot, or 30 plus an equipment slot on
 * a world with the equipment tab, orsc/mudclient.java:13400-13410) or a spell to cast (selectedSpell, with its type as
 * SpellDef.getSpellType gives it), whose targets the menus offer.
 */
export type Targeting =
    | {kind: "item"; index: number; id: number; name: string}
    | {kind: "spell"; spell: number; name: string; type: number};

/** S_PLAYER_INVENTORY_SLOTS: an item index past it is a worn one's (orsc/mudclient.java:13193). */
export const INVENTORY_SLOTS = 30;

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
        messages: [],
        self: null,
        group: null,
        at: null,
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
        sleep: null,
        combat: false,
        combatStyle: null,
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

/** Each elemental staff's rune: the staffs that stand for it (hasRunes, orsc/mudclient.java:14407-14427). */
const STAFFS: Partial<Record<number, readonly number[]>> = {
    31: [197, 615, 682],
    32: [102, 616, 683],
    33: [101, 617, 684],
    34: [103, 618, 685],
};

/** hasRunes (orsc/mudclient.java:14407-14427): a staff of the element worn, or enough of the rune. */
export function hasRunes(model: GuiModel, rune: number, count: number): boolean {
    const staffs = STAFFS[rune];
    if (staffs?.some((id) => isWorn(model, id)) === true) return true;
    return inventoryCount(model, rune) >= count;
}

/** isEquipped (orsc/mudclient.java:14429-14441): in the equipment tab where the realm has it, else wielded. */
function isWorn(model: GuiModel, id: number): boolean {
    if (model.flags.equipmentTab) return [...model.equipment.values()].some((e) => e.id === id);
    return model.inventory.some((s) => s.id === id && s.wielded);
}

/**
 * The amount of an "X" entry or button, the client's -2 (orsc/mudclient.java:4236): while the page plays, the amount
 * prompt asks it and the command goes with the amount typed (prompts.ts).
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
    /** ITEM_DROP_X (orsc/mudclient.java:13424-13428, :6174-6191): the amount the prompt took, AMOUNT_X before it. */
    | {kind: "inv_drop_x"; slot: number; amount: number}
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
    /** Packet 111 for an option past the three game settings: its byte index and the value the client sends. */
    | {kind: "option"; index: number; value: number}
    /** The value packet 64 carries: 0 on, 1 friends only, 2 off. */
    | {kind: "privacy"; setting: "chat" | "private" | "trade" | "duel"; value: number}
    | {kind: "logout"}
    /**
     * The options panel's Skip the tutorial and Exit the black hole: asked first in the amount prompt
     * (InputXPrompt.java:10-13), then, confirmed, packet 84 or 86 (orsc/mudclient.java:5994-5999).
     */
    | {kind: "skip_tutorial"; confirmed: boolean}
    | {kind: "exit_black_hole"; confirmed: boolean}
    | {kind: "equipment_remove"; slot: number}
    /** ITEM_COMMAND_EQUIPTAB (orsc/mudclient.java:13390-13399): the worn item's command `command`. */
    | {kind: "equipment_command"; slot: number; command: number}
    /** ITEM_USE_EQUIPTAB (orsc/mudclient.java:13406-13410). */
    | {kind: "equipment_use"; slot: number}
    /** ITEM_DROP_EQUIPTAB (orsc/mudclient.java:13445-13461): the worn stack, whole. */
    | {kind: "equipment_drop"; slot: number}
    | {kind: "walk_minimap"; x: number; z: number}
    // The world's commands while the page controls the character (docs/2026-11-24-world-map.md §7.8). Tiles absolute,
    // z with its floor's 944 rows; an index is the character's client's (its own view's), a slot an inventory slot.
    /**
     * WALK_TO_POINT (187), or WALK_TO_ENTITY (16) with `entity`: the path's first tile, then each later turn's offset from
     * it, as the client's walkToActionSource writes them.
     */
    | {kind: "walk"; entity: boolean; x: number; z: number; steps: readonly {dx: number; dz: number}[]}
    /**
     * A lab bot's WALK_TO_POINT (187), its waypoints as the bot gives them: the first tile, then each later one's offset
     * from it, every one sent, where the client's own walk sends 25 turns at most.
     */
    | {kind: "walk_waypoints"; x: number; z: number; steps: readonly {dx: number; dz: number}[]}
    | {kind: "npc_talk" | "npc_command1" | "npc_command2" | "npc_attack"; index: number}
    | {kind: "player_attack" | "player_follow" | "player_trade" | "player_duel"; index: number}
    /** A player invited to the party the character is in (the menu's Invite to party). */
    | {kind: "player_party_invite"; index: number}
    /**
     * The party's setup (PartyInterface.java:823-884, mudclient.java:6213-6231): a party made, an invitation accepted
     * or declined, a member kicked or ranked (1 passing the lead), a setting changed, the parties searched, a player
     * invited by name.
     */
    | {kind: "party_create"; name: string; tag: string}
    | {kind: "party_accept" | "party_decline" | "party_search"}
    | {kind: "party_kick"; name: string}
    | {kind: "party_rank"; name: string; rank: number}
    | {kind: "party_setting"; setting: number; state: number}
    | {kind: "party_invite_name"; name: string}
    /** A name ignored for two and a half minutes (addDelayedIgnore, mudclient.java:1293-1333). */
    | {kind: "ignore_delayed"; name: string}
    | {kind: "ground_take"; x: number; z: number; id: number}
    | {kind: "object_command1" | "object_command2"; x: number; z: number}
    | {kind: "boundary_command1" | "boundary_command2"; x: number; z: number; dir: number}
    /**
     * An inventory item used on something: `slot` the item's; on a tab world -1 with `id` a worn item's onto a boundary
     * (orsc/mudclient.java:13254-13258). The client refuses a worn item onto an NPC, a player, an item or a ground item
     * ("Please unequip your item"), and onto scenery sends its index past the inventory's (:13297-13305).
     */
    | {kind: "use_on_npc" | "use_on_player"; slot: number; index: number}
    | {kind: "use_on_item"; slot: number; target: number}
    | {kind: "use_on_ground"; slot: number; x: number; z: number; id: number}
    | {kind: "use_on_object"; slot: number; x: number; z: number}
    | {kind: "use_on_boundary"; slot: number; x: number; z: number; dir: number; id?: number}
    | {kind: "cast_self"; spell: number}
    | {kind: "cast_npc" | "cast_player"; spell: number; index: number}
    | {kind: "cast_item"; spell: number; slot: number}
    | {kind: "cast_ground"; spell: number; x: number; z: number; id: number}
    | {kind: "cast_object" | "cast_land"; spell: number; x: number; z: number}
    | {kind: "cast_boundary"; spell: number; x: number; z: number; dir: number}
    /** The chat line: a public line, or with a leading `::` the command packet (38), as the client sends them. */
    | {kind: "chat"; text: string}
    | {kind: "private_message"; name: string; text: string}
    | {kind: "friend_add_name" | "ignore_add_name"; name: string}
    | {kind: "combat_style"; style: number}
    /** Opens the report form (reportAbuse_State 1, orsc/mudclient.java:12224-12227, :13636-13640), `name` typed in. */
    | {kind: "report"; name: string}
    /** The report form's packet 206 (handleReportAbuseClick, :13793-14100): the name, the rule, the mute box. */
    | {kind: "report_abuse"; name: string; reason: number; mute: boolean}
    | {kind: "sleep_word"; word: string}
    | {kind: "heartbeat"}
    // What the world's menus name that sends nothing by itself: the page does what the client does.
    /** LANDSCAPE_WALK_HERE: a walk to the tile (orsc/mudclient.java:13668-13675). */
    | {kind: "walk_here"; x: number; z: number}
    /** NPC_, OBJECT_, WALL_ and GROUND_ITEM_EXAMINE: the definition's description, shown by the client itself. */
    | {kind: "examine"; of: "npc" | "object" | "boundary" | "ground"; id: number}
    /** CANCEL: the item or spell chosen let go (orsc/mudclient.java:13683-13690). */
    | {kind: "cancel_target"}
    /** The page's "Walk to" a tile out of the client's reach: the map's planner walks it (play/walkTo.ts). */
    | {kind: "walk_to"; x: number; z: number};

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

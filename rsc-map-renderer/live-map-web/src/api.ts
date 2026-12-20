import {
    asset,
    type HiddenTiles,
    onAssetsChange,
    perAssets,
    setAssetRoot,
    setHostOwnPaths,
} from "@rsc-map-renderer/world3d";

async function readJson<T>(r: Response): Promise<T> {
    return (await r.json()) as T;
}

export interface FloorsResponse {
    floors: number[];
    width: number;
    floorHeight: number;
    /**
     * The image sets the floors come in besides the plain one. `public`: each floor's terrain and walls images with the
     * wilderness blanked into them, and its features without the wilderness's, served beside the plain ones as
     * `floor/<n>.public.png`, `floor/<n>.walls-fill.public.png`, `floor/<n>.walls-lines.public.png` and
     * `floor/<n>.public.geojson`. Absent, the plain set alone.
     */
    imageSets?: string[];
    /** The tiles the public map draws as hidden on every floor, which its public floor images mark. */
    hidden?: HiddenTiles;
    /** How each floor image is also cut into tiles, beside it; absent, a floor is drawn from its whole images. */
    tiles?: FloorTiles;
}

/** A floor image's part, as {@link FloorTiles} names it. */
export type FloorTilesPart = "terrain" | "walls-fill" | "walls-lines";

/**
 * Each floor image as a pyramid of tiles of `px` pixels: level 0 the image, each next level half the one before, the
 * last one tile. Image `<name>.png`'s tile at column `c`, row `r` of level `k` is `<name>.tiles/<k>/<c>_<r>.png`.
 */
export interface FloorTiles {
    px: number;
    /** By part, its pixels per map tile at level 0. */
    pxPerTile: Record<FloorTilesPart, number>;
    /** By part, its count of levels. */
    levels: Record<FloorTilesPart, number>;
}

/** One of a floor's image sets ({@link FloorsResponse.imageSets}); undefined for the plain one. */
export type FloorImageSet = "public" | undefined;

export interface BotPosition {
    x: number;
    z: number;
    floor: number;
}

export interface MapEntity {
    serverIndex: number;
    id: number;
    name: string | null;
    x: number;
    z: number;
    inCombat: boolean;
    dir?: number | null;
    appearance?: string | null;
    combatLvl?: number | null;
    skulled?: boolean;
    hp?: number | null;
    maxHp?: number | null;
    dmg?: number | null;
    dmgTick?: number | null;
    msg?: string | null;
    msgTick?: number | null;
    bubble?: number | null;
    bubbleTick?: number | null;
    /** A ground item's stack size; on a player's row, the account's group. */
    amount?: number | null;
    /** A ground item that is a bank note. */
    noted?: boolean;
    /** A player's worn items, `slot:id:amount` joined by commas in slot order. */
    worn?: string | null;
    /** A ground item that only its owner, or the few the game lets see another's, sees yet. */
    privateItem?: boolean;
    /** A player whose view of the world is drawn round it: the viewer's own character. */
    sees?: boolean;
}

export interface BotLive {
    username: string;
    status: string;
    scriptClass: string | null;
    task?: string | null;
    description: string | null;
    serverTick: number | null;
    position: BotPosition | null;
    fatiguePercent: number | null;
    sleeping: boolean | null;
    inCombat: boolean | null;
    serverIndex?: number;
    appearance?: string | null;
    dir?: number | null;
    hits?: number | null;
    maxHits?: number | null;
    skulled?: boolean;
    dmg?: number | null;
    groundItems?: MapEntity[];
    npcs?: MapEntity[];
    players?: MapEntity[];
    objects?: MapEntity[];
    wallObjects?: MapEntity[];
    sessionId?: number | null;
    msg?: string | null;
    msgTick?: number | null;
    bubble?: number | null;
    bubbleTick?: number | null;
    projectiles?: {sprite: number; from: number; fromNpc: boolean; to: number; toPlayer: boolean}[];
    dialog?: string[];
    combatLvl?: number | null;
    groups?: string[];
    /** The bank, trade or duel screen on screen; sent only for a bot the view watches. */
    windows?: OpenWindows;
    /** The first line of {@link description}, for a bot a view lists without watching it. */
    doing?: string | null;
}

/** A stack on offer; `noted` for bank notes. An item that does not stack is offered one to a stack. */
export interface ExchangeStack {
    id: number;
    amount: number;
    noted: boolean;
}

/** A duel's rules, each forbidding what it names. */
export interface DuelRules {
    noRetreat: boolean;
    noMagic: boolean;
    noPrayer: boolean;
    noWeapons: boolean;
}

/** An open trade or duel's two sides and both accepts; on the confirm screen, what is about to change hands. */
export interface ExchangeSides {
    mine: ExchangeStack[];
    theirs: ExchangeStack[];
    accepted: boolean;
    theyAccepted: boolean;
    confirm: boolean;
}

export interface TradeWindow extends ExchangeSides {
    partner: string;
}

export interface DuelWindow extends ExchangeSides, DuelRules {
    opponent: string;
}

/**
 * A bank preset: what loading it leaves in the pack and on the body, both empty for one never saved; not `known`, and
 * both empty, until the server has sent it.
 */
export interface BankPreset {
    slot: number;
    known: boolean;
    pack: ExchangeStack[];
    worn: ExchangeStack[];
}

/**
 * The open bank, and the moves the world has in it: `notes` when a withdrawal may come as bank notes, `wornDeposits` when
 * a worn item may be deposited as a carried one; `depositAll` and `depositWorn` put the whole pack or everything worn in
 * at once, `unequip` a worn item straight in, `rearrange` moves the bank's stacks. `presets` holds one entry per preset
 * it keeps, in slot order; absent for a world without them.
 */
export interface BankScreen {
    notes: boolean;
    wornDeposits: boolean;
    depositAll: boolean;
    depositWorn: boolean;
    unequip: boolean;
    rearrange: boolean;
    presets?: BankPreset[];
}

/** One of a shop's stacks, in its order: how many it holds now, and how many at rest, which its prices move against. */
export interface ShopStack {
    id: number;
    amount: number;
    base: number;
}

/**
 * The open shop: its keeper's name, when the bot saw whom it talked to; its stock, in the shop's order; whether it is a
 * general store; and its prices' modifiers, in percent of an item's base price, which `sensitivity` moves by its stock's
 * distance from its rest (`shopPrice`).
 */
export interface ShopScreen {
    keeper?: string;
    general: boolean;
    sellModifier: number;
    buyModifier: number;
    sensitivity: number;
    items: ShopStack[];
}

/** The screens a bot has open: its bank, shop, trade or duel, and the dialogue's options; the closed ones are left out. */
export interface OpenWindows {
    bank?: BankScreen;
    shop?: ShopScreen;
    trade?: TradeWindow;
    duel?: DuelWindow;
    /** The options the dialogue offers, in order. */
    menu?: readonly string[];
}

/**
 * A move at the open bank, as both pages' `bank` endpoints take it: `withdraw` or `deposit` `amount` of `item`;
 * `deposit_inventory`, `deposit_worn`, or `unequip` the worn `item`; `swap` or `insert` the stack in bank slot `slot`
 * at `to`; `load_preset` or `save_preset` preset `slot`; or `close`.
 */
export interface BankMove {
    action:
        | "withdraw"
        | "deposit"
        | "deposit_inventory"
        | "deposit_worn"
        | "unequip"
        | "swap"
        | "insert"
        | "load_preset"
        | "save_preset"
        | "close";
    item?: number;
    amount?: number;
    noted?: boolean;
    slot?: number;
    to?: number;
}

/** A move in the open trade: the player's whole side, or one of the screens' buttons. */
export type TradeMove = {action: "offer"; items: ExchangeStack[]} | {action: "accept" | "confirm" | "decline"};

/** A move in the open duel: the stake, the rules, or one of the screens' buttons. */
export type DuelMove = TradeMove | {action: "rules"; rules: DuelRules};

export interface ObjectRespawn {
    x: number;
    z: number;
    id: number;
    t: number;
}

export interface GlobalPlayer {
    x: number;
    z: number;
    name: string | null;
}

export interface SkillState {
    level: number;
    maxLevel: number;
    xp: number;
}

export interface InventoryItem {
    slot: number;
    id: number;
    amount: number;
    equipped: boolean;
    /** A bank note for the item. */
    noted?: boolean;
}

export interface BankSlot {
    slot: number;
    id: number;
    amount: number;
}

export interface QuestState {
    id: number;
    name: string;
    stage: number;
    miniquest: boolean;
    stageLabel: string | null;
}

/** A bot's panel (the `bot` topic): its skills, inventory, bank and quests. */
export interface BotPanelState {
    status: string;
    skills: Record<string, SkillState>;
    inventory: InventoryItem[];
    /** The inventory's slots in the pack; the rest of it is worn outside the pack. */
    packSlotsUsed?: number;
    /** As the bank screen last showed it. */
    bank: BankSlot[];
    bankMaxSize: number | null;
    /** False until the bank has been opened, when an empty `bank` says nothing; unset where it is not known. */
    bankSeen?: boolean;
    quests: QuestState[];
    questPoints: number;
}

export interface ItemHolder {
    username: string;
    inventory: number;
    bank: number;
    equipped: boolean;
    perHour: number;
}

export interface ItemAggregate {
    id: number;
    name: string;
    total: number;
    inInventory: number;
    inBank: number;
    perHour: number;
    holders: ItemHolder[];
}

export type ItemDefs = Record<string, string>;

/** One row of the items list (`items/owned`): an item's totals, its holders counted. */
export interface ItemRow {
    id: number;
    name: string;
    total: number;
    inInventory: number;
    inBank: number;
    perHour: number;
    bots: number;
}

export async function fetchItemDefs(): Promise<ItemDefs> {
    const r = await fetch(asset("/api/items/defs"));
    if (!r.ok) throw new Error(`/api/items/defs → ${r.status}`);
    return readJson(r);
}

export interface Shop {
    id: string;
    name: string;
    kind: string;
    general: boolean;
    gated: boolean;
    x: number;
    z: number;
    npcIds: number[];
    sells: number[];
    buys: number[];
    buyModifier: number;
    sellModifier: number;
}

export interface TransportProperties {
    kind: "transport";
    name: string;
    cost: number;
    dx: number;
    dz: number;
    dfloor: number;
    req?: string;
}

interface DoorProperties {
    kind: "door";
    id: number;
    dir: number;
    openable: boolean;
    source: "boundary" | "scenery";
}

export interface NpcSpawnProperties {
    kind: "npcSpawn";
    serverIndex: number;
    id: number;
    name: string;
    aggressive?: boolean;
    combatLevel?: number;
    hits?: number;
    attack?: number;
    strength?: number;
    defense?: number;
    attackable?: boolean;
    ranged?: boolean;
    members?: boolean;
    respawnTime?: number;
    description?: string;
    box?: [number, number, number, number];
}

export type FeatureProperties = TransportProperties | DoorProperties | NpcSpawnProperties;

/** The 2D floors' description, fetched once per asset root and bake. */
export const fetchFloors: () => Promise<FloorsResponse> = perAssets(async () => {
    const r = await fetch(asset("/api/map/floors"));
    if (!r.ok) throw new Error(`/api/map/floors → ${r.status}`);
    return readJson<FloorsResponse>(r);
});

// Each floor's GeoJSON is fetched once per page and set, so a revisit has it on the render that switches to it. A
// failed fetch is forgotten, to be retried by the next ask.
const floorGeoJsonAsked = new Map<string, Promise<GeoJSON.FeatureCollection>>();
const floorGeoJsonLoaded = new Map<string, GeoJSON.FeatureCollection>();
let floorGeoJsonGen = 0;
onAssetsChange(() => {
    floorGeoJsonGen++;
    floorGeoJsonAsked.clear();
    floorGeoJsonLoaded.clear();
});

/** The floor's features, of the set its images are drawn from: `floor/<n>.public.geojson` for "public". */
export function fetchFloorGeoJson(floor: number, set?: FloorImageSet): Promise<GeoJSON.FeatureCollection> {
    const key = `${set ?? ""}:${floor}`;
    let p = floorGeoJsonAsked.get(key);
    if (!p) {
        // Once the root changes the maps are another root's: this fetch then leaves them alone.
        const gen = floorGeoJsonGen;
        const path = `/api/map/floor/${floor}${setSuffix(set)}.geojson`;
        p = (async () => {
            const r = await fetch(asset(path));
            if (!r.ok) throw new Error(`${path} → ${r.status}`);
            const fc = await readJson<GeoJSON.FeatureCollection>(r);
            if (gen === floorGeoJsonGen) floorGeoJsonLoaded.set(key, fc);
            return fc;
        })();
        p.catch(() => {
            if (gen === floorGeoJsonGen) floorGeoJsonAsked.delete(key);
        });
        floorGeoJsonAsked.set(key, p);
    }
    return p;
}

/** The floor's GeoJSON of `set` if it has been fetched, without asking for it. */
export function loadedFloorGeoJson(floor: number, set?: FloorImageSet): GeoJSON.FeatureCollection | null {
    return floorGeoJsonLoaded.get(`${set ?? ""}:${floor}`) ?? null;
}

function setSuffix(set: FloorImageSet): string {
    return set ? `.${set}` : "";
}

export function terrainPngUrl(floor: number, set?: FloorImageSet): string {
    return asset(`/api/map/floor/${floor}${setSuffix(set)}.png`);
}

export function wallsFillPngUrl(floor: number, set?: FloorImageSet): string {
    return asset(`/api/map/floor/${floor}.walls-fill${setSuffix(set)}.png`);
}

export function wallsLinesPngUrl(floor: number, set?: FloorImageSet): string {
    return asset(`/api/map/floor/${floor}.walls-lines${setSuffix(set)}.png`);
}

/** The 2D map's layers a bot host makes at runtime, of its own world and navigation, outside its bake's root. */
const HOST_LAYERS = /^\/api\/map\/floor\/[0-9]+\.(geojson|danger\.png|danger\.json|components\.bin)$/;

/**
 * Puts the map's assets under the root of the host's bake, which `/api/map/root` names, once it is baked: every asset
 * but the layers the host makes itself ({@link HOST_LAYERS}). Called before anything is fetched; while the host still
 * bakes, the assets stay at their paths without the root, which answer once the bake is done.
 */
export async function adoptHostBakeRoot(): Promise<void> {
    try {
        const r = await fetch("/api/map/root");
        if (!r.ok) return;
        const {root} = (await r.json()) as {root: string | null};
        if (!root) return;
        setAssetRoot(root, true);
        setHostOwnPaths((path) => HOST_LAYERS.test(path));
    } catch {
        // No root: the assets' own paths.
    }
}

export function dangerPngUrl(floor: number): string {
    return asset(`/api/map/floor/${floor}.danger.png`);
}

export interface FloorDanger {
    floor: number;
    combatLevel: number;
    ceiling: number;
    x: number[];
    z: number[];
    v: number[];
}

export async function fetchFloorDanger(floor: number): Promise<FloorDanger> {
    const r = await fetch(asset(`/api/map/floor/${floor}.danger.json`));
    if (!r.ok) throw new Error(`/api/map/floor/${floor}.danger.json → ${r.status}`);
    return readJson(r);
}

export interface ItemDefFull {
    name: string;
    stackable?: boolean;
    /** Never offered in a trade or a duel, as the game's client refuses to. */
    untradeable?: boolean;
    command?: string;
    wearable?: boolean;
    wield?: boolean;
    basePrice?: number;
    /** A worn item's slot on the equipment tab. */
    slot?: string;
    /** The slots it leaves no use for while worn: those whose every item would take it off (a 2-hander's shield). */
    blocks?: string[];
}

export async function fetchItemDefsFull(): Promise<Record<string, ItemDefFull>> {
    const r = await fetch(asset("/api/items/defs-full"));
    if (!r.ok) throw new Error(`/api/items/defs-full → ${r.status}`);
    return readJson(r);
}

let defsFullPromise: Promise<Record<string, ItemDefFull>> | null = null;
onAssetsChange(() => {
    defsFullPromise = null;
});

export function getItemDefsFull(): Promise<Record<string, ItemDefFull>> {
    defsFullPromise ??= fetchItemDefsFull().catch(() => {
        defsFullPromise = null;
        return {};
    });
    return defsFullPromise;
}

export interface AuthStatus {
    authed: boolean;
    authEnabled: boolean;
}

export async function fetchAuthStatus(): Promise<AuthStatus> {
    const r = await fetch("/api/auth/status");
    if (!r.ok) throw new Error(`/api/auth/status → ${r.status}`);
    return readJson(r);
}

export async function login(password: string): Promise<AuthStatus> {
    const r = await fetch("/api/auth/login", {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({password}),
    });
    if (r.status === 401) return {authed: false, authEnabled: true};
    if (!r.ok) throw new Error(`/api/auth/login → ${r.status}`);
    return readJson(r);
}

export async function logout(): Promise<AuthStatus> {
    const r = await fetch("/api/auth/logout", {method: "POST"});
    if (!r.ok) throw new Error(`/api/auth/logout → ${r.status}`);
    return readJson(r);
}

export interface SceneryPlacement {
    id: number;
    dir: number;
    x: number;
    z: number;
    floor: number;
}

export interface SceneryAtlasEntry {
    id: number;
    dir: number;
    x: number;
    y: number;
    w: number;
    h: number;
    ax: number;
    ay: number;
    ppt: number;
    tw: number;
    th: number;
    name: string;
}

export interface SceneryAtlasIndex {
    version: number;
    entries: SceneryAtlasEntry[];
}

export async function fetchScenery(): Promise<SceneryPlacement[]> {
    const r = await fetch(asset("/api/world/scenery.json"));
    if (!r.ok) throw new Error(`/api/world/scenery.json → ${r.status}`);
    return readJson(r);
}

export async function fetchSceneryAtlasIndex(): Promise<SceneryAtlasIndex> {
    const r = await fetch(asset("/api/map/scenery-atlas.json"));
    if (!r.ok) throw new Error(`/api/map/scenery-atlas.json → ${r.status}`);
    return readJson(r);
}

export function sceneryAtlasPngUrl(version: number): string {
    return asset(`/api/map/scenery-atlas.png?v=${version}`);
}

/** A line of players' chat, as the bots heard it; `heardBy` names who heard it, `kill` is a kill announcement's verb. */
export interface ChatMessage {
    timestamp: number;
    sender: string;
    senderIndex: number;
    text: string;
    heardBy: string[];
    outgoing: boolean;
    global: boolean;
    kill: string | null;
}

/** A line the server sent a bot, in its sequence. */
export interface ServerMessage {
    seq: number;
    tick: number;
    timestamp: number;
    text: string;
    type: number;
    colour: string | null;
}

/** A private message a bot sent (`sent`) or got, from or to `peer`. */
export interface PrivateMessage {
    seq: number;
    tick: number;
    timestamp: number;
    bot: string;
    peer: string;
    text: string;
    sent: boolean;
}

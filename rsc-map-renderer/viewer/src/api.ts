import type {World3DViewProps} from "./World3DView";
import {type Freshness, freshInit, stamped} from "./freshness";

const DEPLOY_BASE = import.meta.env.BASE_URL.replace(/\/$/, "");
let assetRoot = DEPLOY_BASE;
let rootIsImmutable = false;

/**
 * Puts every later {@link asset} path under `root` (an absolute path, no trailing slash) beneath the deploy base:
 * for a host that serves several worlds' assets, each under a root of its own. Called before anything is fetched.
 *
 * @param immutable what the root serves never changes (the root is named by its content), so the bake's manifest is
 *     read from the browser's cache like every other asset rather than revalidated on each load
 */
export function setAssetRoot(root: string, immutable = false): void {
    const next = DEPLOY_BASE + root;
    rootIsImmutable = immutable;
    if (next === assetRoot) return;
    assetRoot = next;
    forgetAssets();
}

const forgetters = new Set<() => void>();
let assetGeneration = 0;

/** Registers a cache of what the asset root serves: `forget` runs whenever another root or another bake is in. */
export function onAssetsChange(forget: () => void): void {
    forgetters.add(forget);
}

function forgetAssets(): void {
    assetGeneration++;
    lastBaked = null;
    manifestInFlight = null;
    for (const forget of forgetters) forget();
}

/**
 * `load` run once per asset root and bake, its promise shared by every caller until {@link onAssetsChange} fires; a
 * failed load is asked again on the next call.
 */
export function perAssets<T>(load: () => Promise<T>): () => Promise<T> {
    let p: Promise<T> | null = null;
    onAssetsChange(() => {
        p = null;
    });
    return () => {
        if (p) return p;
        const mine: Promise<T> = load().catch((e: unknown) => {
            if (p === mine) p = null;
            throw e;
        });
        p = mine;
        return mine;
    };
}

/** {@link perAssets} keyed by `key`, such as a floor. */
export function perAssetsKeyed<K, T>(load: (key: K) => Promise<T>): (key: K) => Promise<T> {
    const ps = new Map<K, Promise<T>>();
    onAssetsChange(() => ps.clear());
    return (key) => {
        const known = ps.get(key);
        if (known) return known;
        const mine: Promise<T> = load(key).catch((e: unknown) => {
            if (ps.get(key) === mine) ps.delete(key);
            throw e;
        });
        ps.set(key, mine);
        return mine;
    };
}

let hostOwns: ((path: string) => boolean) | null = null;

/**
 * Names the paths a host serves of its own rather than under the asset root (layers it makes at runtime): {@link asset}
 * keeps them beneath the deploy base alone. Called before anything is fetched.
 */
export function setHostOwnPaths(owns: (path: string) => boolean): void {
    hostOwns = owns;
}

/** `path`, an absolute `/api/...` path, under the deploy base (`VITE_BASE`) and the asset root. */
export function asset(path: string): string {
    return (hostOwns?.(path) ? DEPLOY_BASE : assetRoot) + path;
}

export interface BotPosition {
    x: number;
    z: number;
    floor: number;
}

/**
 * One thing an observer sees: an NPC, player, scenery object, wall object or ground item. Fields
 * left out are unknown. Tile z is absolute: `z = tileZ + floor * 944`, floor 0 ground to 3
 * underground. Event fields (`dmg`, `msg`, `bubble`) show once, at the server tick stamped beside them.
 */
export interface MapEntity {
    /** The server's handle for it, stable while it exists. */
    serverIndex: number;
    /** The definition id: NPC, item or scenery id; 0 for a player. */
    id: number;
    /** Null falls back to the definition's name. */
    name: string | null;
    x: number;
    z: number;
    inCombat: boolean;
    /** The tile edge of a wall object; the facing of anything else. */
    dir?: number | null;
    /** A player's appearance token, as {@link formatAppearance} writes it. */
    appearance?: string | null;
    combatLvl?: number | null;
    skulled?: boolean;
    hp?: number | null;
    maxHp?: number | null;
    /** Damage just taken, 0 for a blocked hit. */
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
    /** A player's worn items, `slot:id:amount` joined by commas in slot order; see {@link wornSlots}. */
    worn?: string | null;
    /** A ground item that only its owner, or the few the game lets see another's, sees yet. */
    privateItem?: boolean;
    /**
     * An NPC's or player's ground ring colour (0xRRGGBB). Hover, selection and combat colours win over
     * it unless `ringColorFirst`.
     */
    ringColor?: number;
    ringColorFirst?: boolean;
    /** An NPC's or player's nameplate fill (0xRRGGBB), drawn with dark text. */
    tagColor?: number;
    /** Shows the nameplate whatever the tag toggle and zoom say. */
    tagAlways?: boolean;
    /** An outline round the nameplate (0xRRGGBB); hover and selection outlines win over it. */
    tagOutline?: number;
    /** The nameplate drawn bold and bright, its outline thick: one to pick out at a glance. */
    tagStrong?: boolean;
    /** A player whose view of the world is drawn round it, as a bot's is: the viewer's own character. */
    sees?: boolean;
}

/**
 * A player's appearance as the server's appearance packet carries it. `sprites` holds one entry per
 * worn slot in draw order, up to 12: 0 for empty, else the animation id plus 1. `hair`, `top`, `bottom`
 * and `skin` are indices into the hair, clothing, clothing and skin palettes.
 */
export interface Appearance {
    sprites: number[];
    hair: number;
    top: number;
    bottom: number;
    skin: number;
}

/** The appearance as a token, `"s0,s1,…|hair,top,bottom,skin"`. */
export function formatAppearance(a: Appearance): string {
    return a.sprites.join(",") + "|" + [a.hair, a.top, a.bottom, a.skin].join(",");
}

export function parseAppearance(token: string): Appearance {
    const [l = "", c = ""] = token.split("|");
    const sprites = l ? l.split(",").map((n) => parseInt(n, 10) || 0) : [];
    const [hair = 0, top = 0, bottom = 0, skin = 0] = c.split(",").map((n) => parseInt(n, 10) || 0);
    return {sprites, hair, top, bottom, skin};
}

/**
 * Everything the observers see between them, one entry per thing: the feed deduplicates, NPCs and
 * players by server index and the rest by tile. `objects` are live scenery overriding the baked
 * world; `wallObjects` are addressed by tile edge.
 */
export interface WorldEntities {
    npcs: MapEntity[];
    players: MapEntity[];
    objects: MapEntity[];
    wallObjects: MapEntity[];
    groundItems: MapEntity[];
    /**
     * The server tick the entities are of, where the feed gives one: what an overhead line's, bubble's or splat's
     * tick is measured against, so one from before the page saw the world is not drawn.
     */
    tick?: number | null;
}

/**
 * One vantage point on the world, such as one of your bots, as of one server tick; what it sees
 * arrives pooled across all observers as {@link WorldEntities}. `status`, `scriptClass`, `task`,
 * `description`, `fatiguePercent`, `sessionId`, `dialog` and `groups` are for the host's own UI.
 */
export interface Observer {
    /** The observer's key in the `observers` array. */
    username: string;
    status: string;
    scriptClass: string | null;
    task?: string | null;
    description: string | null;
    serverTick: number | null;
    /** Null draws no sprite of its own. */
    position: BotPosition | null;
    /** No longer live: `position` is where it was last seen, and it draws as a faded ghost. */
    offline?: boolean;
    fatiguePercent: number | null;
    sleeping: boolean | null;
    inCombat: boolean | null;
    /** Its own server index, so it is not drawn again as a player it sees. */
    serverIndex?: number;
    /** Changes when the position jumps rather than walks, so the sprite is placed instead of glided. */
    snapSeq?: number;
    /** Its own ring colour (0xRRGGBB); with `ringColorFirst` it wins over the offline and combat colours. */
    ringColor?: number;
    ringColorFirst?: boolean;
    appearance?: string | null;
    dir?: number | null;
    hits?: number | null;
    skulled?: boolean;
    maxHits?: number | null;
    dmg?: number | null;
    sessionId?: number | null;
    msg?: string | null;
    msgTick?: number | null;
    bubble?: number | null;
    bubbleTick?: number | null;
    /** Projectiles launched this tick, each animated once. */
    projectiles?: {
        /** 0 orb, 1 magic, 2 ranged, 3 gnomeball, 4 skull, 5 spikeball. */
        sprite: number;
        from: number;
        fromNpc: boolean;
        to: number;
        toPlayer: boolean;
    }[];
    dialog?: string[];
    combatLvl?: number | null;
    groups?: string[];
}

/** A dead NPC at its spawn, expected back between `tMin` and `t` ticks from now. */
export interface NpcRespawn {
    serverIndex: number;
    id: number;
    name: string | null;
    x: number;
    z: number;
    t: number;
    tMin?: number;
    assumed?: boolean;
    checkedAgo?: number;
}

/** A depleted scenery object that comes back as `id` in `t` ticks (0 when due); z absolute. */
export interface ObjectRespawn {
    x: number;
    z: number;
    id: number;
    t: number;
}

/** One NPC spawn from the spawn table, which fixes its server index; its wander box is inclusive, z absolute. */
export interface NpcSpawnInfo {
    serverIndex: number;
    id: number;
    name: string | null;
    x: number;
    z: number;
    minX: number;
    minZ: number;
    maxX: number;
    maxZ: number;
}

/** `respawnSeconds` is the baked world's respawn time, 0 for an NPC that never respawns. */
export interface NpcDefInfo {
    id: number;
    name: string | null;
    description: string | null;
    combatLevel: number;
    hits: number;
    attack: number;
    strength: number;
    defense: number;
    maxHit: number;
    attackable: boolean;
    aggressive: boolean;
    ranged: boolean;
    members: boolean;
    respawnSeconds: number;
}

export interface RoutePoint {
    x: number;
    z: number;
    hop: boolean;
}

/** One walked tile of a recorded trail, z absolute; a teleport shows as a jump. */
export interface TrailPoint {
    x: number;
    z: number;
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

export interface WorldMeshCell {
    a: number;
    b: number;
    plane: number;
    botX0: number;
    botZ0: number;
    kinds: string[];
}

/**
 * One bundle of a plane's cell files, `bundle/<file>` under the bake: the cells of sector rows `bMin` to
 * `bMax`, `bytes` as fetched and `rawBytes` unpacked.
 */
export interface WorldMeshBundle {
    plane: number;
    file: string;
    bMin: number;
    bMax: number;
    cells: number;
    bytes: number;
    rawBytes: number;
}

/** The oldest world3d bake format this viewer can read; a host should refuse an older tree. */
export const REQUIRED_BAKE_VERSION = 31;

export interface WorldMeshManifest {
    version: number;
    baked: number;
    world?: string;
    /** Whether the world has a wilderness; a world with PK mode has none, and draws no wilderness levels. */
    wilderness: boolean;
    cellTiles: number;
    unitsPerTile: number;
    textures: number;
    botXTiles: number;
    botZTiles: number;
    cells: WorldMeshCell[];
    bundles: WorldMeshBundle[];
}

/** The world of a bake that does not name one. */
const UNSTAMPED_WORLD = "uranium";

/** A carried stack armed for "Use … with": its item, its name, and whether it is that item's bank notes. */
export interface UsedItem {
    id: number;
    name: string;
    noted: boolean;
}

/** The interactions a host's `sendInteract` may be asked for. */
export type InteractAction =
    | "object"
    | "object2"
    | "wall_object"
    | "wall_object2"
    | "ground_item"
    | "npc_talk"
    | "npc_attack"
    | "npc_command1"
    | "npc_command2"
    | "player_attack"
    | "player_trade"
    | "player_follow"
    | "player_duel"
    | "answer"
    | "item_command"
    | "item_wield"
    | "item_unwield"
    | "item_drop"
    | "use_item_on_object"
    | "use_item_on_wall_object"
    | "use_item_on_npc"
    | "use_item_on_ground_item"
    | "use_item_on_item";

let lastBaked: number | null = null;
let manifestInFlight: Promise<WorldMeshManifest> | null = null;

const BAKE: string = import.meta.env.VITE_BAKE ?? "";

/**
 * The bake's manifest, the stamp every other asset URL is versioned by. A static build's manifest is
 * cached under its build-time stamp, and an immutable root's ({@link setAssetRoot}) as the root's server says; any
 * other is revalidated on every read, so a new bake shows at once.
 */
export function fetchWorldMeshManifest(): Promise<WorldMeshManifest> {
    const generation = assetGeneration;
    manifestInFlight ??= (
        BAKE
            ? fetch(asset(`/api/world3d/manifest.json?v=${BAKE}`))
            : fetch(asset("/api/world3d/manifest.json"), rootIsImmutable ? {} : {cache: "no-cache"})
    )
        .then((res) => {
            if (!res.ok) throw new Error(`world3d manifest: ${res.status}`);
            return res.json() as Promise<WorldMeshManifest>;
        })
        .then((m) => {
            if (generation !== assetGeneration) return m;
            // A new bake under the same root: what was cached of the old one is stale.
            if (lastBaked != null && lastBaked !== m.baked) forgetAssets();
            lastBaked = m.baked;
            return m;
        })
        .finally(() => {
            if (generation === assetGeneration) manifestInFlight = null;
        });
    return manifestInFlight;
}

/** `path` under the deploy base with the bake stamp as `?v=`, reading the manifest first if needed. */
export async function versioned(path: string): Promise<string> {
    const baked = lastBaked ?? (await fetchWorldMeshManifest()).baked;
    return withStamp(path, baked);
}

/** {@link versioned} with the stamp known now; unstamped before the first manifest has been read. */
export function versionedNow(path: string): string {
    return lastBaked == null ? asset(path) : withStamp(path, lastBaked);
}

function withStamp(path: string, baked: number): string {
    return `${asset(path)}${path.includes("?") ? "&" : "?"}v=${baked}`;
}

/**
 * How the asset root's files are read fresh without the 3D world's manifest, which a bake may lack: a static build's
 * stamp on each URL, nothing under a root named by its content ({@link setAssetRoot}), else revalidated on each read.
 */
export function bakeFreshness(): Freshness {
    if (BAKE) return {stamp: BAKE, revalidate: false};
    return {stamp: null, revalidate: !rootIsImmutable};
}

/** `path` under the asset root, and how to fetch it, read fresh by {@link bakeFreshness}. */
export function freshAsset(path: string): {url: string; init: RequestInit} {
    const f = bakeFreshness();
    return {url: stamped(asset(path), f), init: freshInit(f)};
}

/**
 * A response's body, gunzipped when it starts with the gzip magic: the bake stores some files gzipped, and a server
 * may or may not have unzipped them on the way with a content encoding.
 */
export async function gunzippedBody(res: Response): Promise<ArrayBuffer> {
    const buf = await res.arrayBuffer();
    const head = new Uint8Array(buf, 0, Math.min(2, buf.byteLength));
    if (head.length < 2 || head[0] !== 0x1f || head[1] !== 0x8b) return buf;
    const unzipped = new Blob([buf]).stream().pipeThrough(new DecompressionStream("gzip"));
    return new Response(unzipped).arrayBuffer();
}

export function worldMeshBundleUrl(b: WorldMeshBundle, baked: number): string {
    return new URL(asset(`/api/world3d/bundle/${b.file}?v=${baked}`), location.href).href;
}

/** Every terrain, wall and model texture, texture `i` the square at row `i` of one image (`tex.png`). */
export function worldMeshTexturesUrl(baked: number): string {
    return asset(`/api/world3d/tex.png?v=${baked}`);
}

/** A sprite's box in pixels in the sprite sheet. */
export interface SpriteBox {
    x: number;
    y: number;
    w: number;
    h: number;
}

/**
 * The client's small sprites packed in one sheet: `splat-red`, `splat-blue`, `skull`, `projectile-<n>` and
 * `skill-<name>`.
 */
export interface SpriteSheet {
    url: string;
    width: number;
    height: number;
    sprites: Record<string, SpriteBox>;
}

/** The sprite sheet's index and image URL, fetched once per bake. */
export const fetchSpriteSheet: () => Promise<SpriteSheet> = perAssets(async () => {
    const index = await fetchJson<Omit<SpriteSheet, "url">>("/api/world3d/sprites.json");
    return {...index, url: versionedNow("/api/world3d/sprites.png")};
});

/** Every static scenery placement, fetched once per bake and shared: callers must not change it. */
export const fetchScenery: () => Promise<SceneryPlacement[]> = perAssets(() => fetchJson("/api/world/scenery.json"));

/** Fetched once per bake and shared: callers must not change it. */
export const fetchSceneryAtlasIndex: () => Promise<SceneryAtlasIndex> = perAssets(() =>
    fetchJson("/api/map/scenery-atlas.json"),
);

/**
 * What the 3D world draws at each spot of the hidden area on one floor, as heights (`OccluderField` in the bake): a grid
 * of `res` texels to a tile, texel `(i, j)` at tile `x0 + i / res`, floor row `z0 + j / res` (a tile's centre on whole
 * numbers). `heights` holds three planes, each row by row of `j`, in engine units up from 0: the ground, and the lowest
 * and highest point of what stands on it (both the ground where nothing does).
 */
export interface OccluderField {
    res: number;
    x0: number;
    z0: number;
    width: number;
    height: number;
    heights: Uint16Array;
}

const fetchOccluderLayout = perAssets(() =>
    fetchJson<Omit<OccluderField, "heights"> & {floors: number[]}>("/api/world3d/occluders.json"),
);

/** The occluder field of `floor`, fetched once per bake; null when the bake has none for it. */
export const fetchOccluderField: (floor: number) => Promise<OccluderField | null> = perAssetsKeyed(
    async (floor: number) => {
        const {floors, ...layout} = await fetchOccluderLayout();
        if (!floors.includes(floor)) return null;
        const r = await fetch(await versioned(`/api/world3d/occluders/f${floor}.bin`));
        if (!r.ok) {
            void r.body?.cancel().catch(() => undefined);
            throw new Error(`occluders f${floor} → ${r.status}`);
        }
        const heights = new Uint16Array(await gunzippedBody(r));
        if (heights.length !== 3 * layout.width * layout.height) throw new Error(`occluders f${floor}: wrong size`);
        return {...layout, heights};
    },
);

async function fetchJson<T>(path: string): Promise<T> {
    const r = await fetch(await versioned(path));
    if (!r.ok) {
        // An unread body holds its connection open.
        void r.body?.cancel().catch(() => undefined);
        throw new Error(`${path} → ${r.status}`);
    }
    return r.json() as Promise<T>;
}

/**
 * The ground floor's extent in tiles, inclusive: the box round its scenery, which stands only on land. Null without
 * scenery.
 */
export const fetchLandExtent: () => Promise<{x0: number; z0: number; x1: number; z1: number} | null> = perAssets(
    async () => {
        let box: {x0: number; z0: number; x1: number; z1: number} | null = null;
        for (const p of await fetchScenery()) {
            if (p.floor !== 0) continue;
            if (!box) box = {x0: p.x, z0: p.z, x1: p.x, z1: p.z};
            else {
                box.x0 = Math.min(box.x0, p.x);
                box.x1 = Math.max(box.x1, p.x);
                box.z0 = Math.min(box.z0, p.z);
                box.z1 = Math.max(box.z1, p.z);
            }
        }
        return box;
    },
);

/** One floor's transports, floor-local. */
export type FloorTransports = NonNullable<World3DViewProps["transports"]>;

type FloorTransportsFile = {world: string; transports: FloorTransports} | FloorTransports;

/** `floor`'s transports; none, with a warning, when they were baked for another world than the mesh. */
export const fetchFloorTransports: (floor: number) => Promise<FloorTransports> = perAssetsKeyed(loadFloorTransports);

async function loadFloorTransports(floor: number): Promise<FloorTransports> {
    const path = `/api/map/floor/${floor}.transports.json`;
    const [manifest, json] = await Promise.all([
        fetchWorldMeshManifest(),
        versioned(path)
            .then((url) => fetch(url))
            .then((r) => {
                if (!r.ok) throw new Error(`${path} → ${r.status}`);
                return r.json() as Promise<FloorTransportsFile>;
            }),
    ]);
    const file = Array.isArray(json) ? {world: UNSTAMPED_WORLD, transports: json} : json;
    const meshWorld = manifest.world ?? UNSTAMPED_WORLD;
    if (file.world !== meshWorld) {
        console.warn(`[transports] floor ${floor}: baked for ${file.world}, the map is ${meshWorld}`);
        return [];
    }
    return file.transports;
}

/**
 * The spawn table, fetched once per bake and shared: callers must not change it. A spawn of a negative id, which never
 * enters the world, is left out, so a spawn's row need not be its server index (npcFocus's `spawnAt`).
 */
export const fetchNpcSpawns: () => Promise<NpcSpawnInfo[]> = perAssets(async () =>
    (await fetchJson<NpcSpawnInfo[]>("/api/world/npc-spawns.json")).filter((s) => s.id >= 0),
);

/** Fetched once per bake and shared: callers must not change it. */
export const fetchNpcDefs: () => Promise<NpcDefInfo[]> = perAssets(() => fetchJson("/api/world/npc-defs.json"));

/** The object library's index (`objlib.json`), fetched once per bake and shared: callers must not change it. */
export const fetchObjectLibraryIndex: () => Promise<unknown> = perAssets(() => fetchJson("/api/world3d/objlib.json"));

/** The control verbs a live host provides; the viewer alone controls nothing. */
interface ViewerHost {
    sendWalk?(username: string, tile: {x: number; z: number}): Promise<void>;
    sendInteract?(
        username: string,
        action: InteractAction,
        x: number,
        z: number,
        id?: number,
        dir?: number,
        item?: number,
        noted?: boolean,
    ): Promise<void>;
}

let host: ViewerHost = {};

/** Installs the host's control verbs; without one {@link sendWalk} and {@link sendInteract} do nothing. */
export function configureViewerHost(h: ViewerHost): void {
    host = h;
}

export async function sendWalk(username: string, tile: {x: number; z: number}): Promise<void> {
    if (host.sendWalk) return host.sendWalk(username, tile);
}

export async function sendInteract(
    username: string,
    action: InteractAction,
    x: number,
    z: number,
    id = 0,
    dir = 0,
    item = 0,
    noted = false,
): Promise<void> {
    if (host.sendInteract) return host.sendInteract(username, action, x, z, id, dir, item, noted);
}

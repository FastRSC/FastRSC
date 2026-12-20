import {memo, type ReactNode, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState} from "react";
import {
    ClearableInput,
    TRANSPORT_WORD,
    type TransportPlace,
    transportHoverText,
    Tooltip,
} from "@rsc-map-renderer/world3d";
import {type TileThing, tileThingText} from "./tileText";
import {createPortal} from "react-dom";
import {autoUpdate, flip, offset, shift, useFloating} from "@floating-ui/react";
import L from "leaflet";
import {
    CircleMarker,
    GeoJSON,
    ImageOverlay,
    MapContainer,
    Marker,
    Pane,
    Polyline,
    useMap,
    useMapEvents,
} from "react-leaflet";
import {
    copyWithFlash,
    FloatingWindow,
    footprint,
    type Footprint,
    type PickedEntity,
    type WindowAnchor,
} from "@rsc-map-renderer/world3d";
import {
    bakedDoorEdges,
    doorEdgeOf,
    doorLine,
    edgesKey,
    fetchDoorData,
    liveDoorEdges,
    type LiveRow,
    type ObjectDef,
} from "@rsc-map-renderer/world3d";
import type {
    BotLive,
    FeatureProperties,
    FloorImageSet,
    FloorsResponse,
    MapEntity,
    NpcSpawnProperties,
    ObjectRespawn,
    Shop,
} from "./api";
import {
    dangerPngUrl,
    fetchFloorDanger,
    fetchFloorGeoJson,
    loadedFloorGeoJson,
    terrainPngUrl,
    wallsFillPngUrl,
    wallsLinesPngUrl,
} from "./api";
import {useBotInterest} from "./botInterest";
import {mirrorX, NORTH_UP_SIMPLE_CRS, tileCenter} from "./coords";
import {noop} from "./errors";
import type {FloorSetter} from "./floor";
import {FloorImageLayer} from "./FloorImageLayer";
import {type DotStyle, type Glide, GlidingDots} from "./GlidingDots";
import {ScenerySpriteLayer} from "./ScenerySpriteLayer";
import "./smoothWheelZoom";
import type {WorldPools} from "./worldPools";

const NO_PLACES: readonly TransportPlace[] = [];

/** Which of the map's layers are drawn. */
export interface MapLayers {
    terrain: boolean;
    walls: boolean;
    blocked: boolean;
    doors: boolean;
    transports: boolean;
    bots: boolean;
    npcs: boolean;
    npcSpawns: boolean;
    npcWanderZones: boolean;
    dangerZones: boolean;
    players: boolean;
    shops: boolean;
    objects: boolean;
    wallObjects: boolean;
    scenerySprites: boolean;
}

export interface TilePoint {
    x: number;
    z: number;
}

/** A game object, with what replaces it and in how many ticks, when it is spent and respawning. */
export type InspectorObject = MapEntity & {respawnName?: string; respawnTicks?: number};

/** What a page's own layers of the map are drawn from: the map's geometry and the entities it shows. */
export interface MapOverlayContext {
    width: number;
    floorHeight: number;
    floor: number;
    npcs: MapEntity[];
    /** The players the bots see, the bots themselves left out. */
    players: MapEntity[];
    objects: InspectorObject[];
    wallObjects: MapEntity[];
    fc: GeoJSON.FeatureCollection | null;
}

export interface WorldMapProps {
    floors: FloorsResponse;
    floor: number;
    layers: MapLayers;
    world: WorldPools;
    /** False while the map is hidden behind another view: it neither writes the URL nor pans to a selection. */
    active?: boolean;
    /**
     * The camera shared with the 3D world, kept in step as either moves: tiles, x as the server counts it, z
     * floor-local, `zoom` the view's height. Read when the map mounts and whenever it is shown.
     */
    sharedView?: {current: {x: number; z: number; zoom: number} | null};
    /** Whether the map keeps the URL's `x`, `z` and `zoom` in step itself; default true. */
    writeUrl?: boolean;
    /** Leaflet's own zoom buttons; default true. A page drawing its own drives the map through `onMap`. */
    zoomControl?: boolean;
    /** Told the Leaflet map once it exists, and null when it goes. */
    onMap?: (map: L.Map | null) => void;
    /**
     * Given, a click picks what is on the tile at once, a player before an NPC before an object, and reports null for
     * a tile with nothing on it, instead of pinning the tile's list.
     */
    onPickTile?: (pick: PickedEntity | null) => void;
    /**
     * With `onPickTile`, told what a click would pick where the pointer is and the tile under it (z absolute), when
     * either changes, with its page point; nulls off the map.
     */
    onHoverPick?: (
        pick: PickedEntity | null,
        at: {x: number; y: number} | null,
        tile: {x: number; z: number} | null,
    ) => void;
    /** With `onPickTile`, told what a primary press would pick, as it lands: what a click there then picks. */
    onPressPick?: (pick: PickedEntity | null) => void;
    /** With `onPickTile`, what stands on tile x, z (absolute) that the live world does not carry; null for nothing. */
    staticPickAt?: (x: number, z: number) => PickedEntity | null;
    /** Tiles the map draws no doors in, floor-local and inclusive, on every floor: where its images blank the world. */
    hiddenBox?: {x0: number; z0: number; x1: number; z1: number} | null;
    /** A spawn's tooltip without its NPC id and server index, for a viewer those mean nothing to. */
    plainLabels?: boolean;
    /** The page's transport places, listed in a tile's hover under their public names; z absolute. */
    transportPlaces?: readonly TransportPlace[];
    /** Picks a place from a tile's hover. */
    onPickTransportPlace?: (place: TransportPlace) => void;
    bots: BotLive[];
    /** The spent objects that respawn, named from `objectDefs`. */
    objectRespawns?: ObjectRespawn[];
    objectDefs?: Map<number, ObjectDef>;
    selectedBot: string | null;
    /** Bots drawn with the group's outline. */
    groupBots?: ReadonlySet<string> | null;
    shops?: Shop[];
    selectedShop?: string | null;
    onSelectBot: (username: string) => void;
    onSelectShop?: (id: string) => void;
    followBot: boolean;
    /**
     * What the map keeps centred on, over `followBot`: an entity by its key (`npc:<index>`, `pl:<id>`), or a player by
     * name; while it is out of the world, `followAt`'s tile (z absolute) instead.
     */
    followKey?: string | null;
    followAt?: {x: number; z: number} | null;
    /** A drag of the map lets go of what it follows, and calls this; a zoom keeps it. */
    onFollowBreak?: () => void;
    /** A change pans to the selected bot, keeping the zoom. */
    focusBot: number;
    panTarget: {x: number; z: number; floor: number; label: string; nonce: number} | null;
    onFloorChange: FloorSetter;
    onHover: (latlng: L.LatLng | null) => void;
    /** False while a page's own tool takes the clicks: a click picks nothing. */
    interactive?: boolean;
    onPickEntity?: (pick: PickedEntity) => void;
    /** A page's own layers, drawn inside the map. */
    overlays?: (ctx: MapOverlayContext) => ReactNode;
    /** Given, NPCs and players are drawn as dots that glide a step and are placed otherwise; else a marker each. */
    glide?: Glide;
    /** The floor images' set ({@link FloorsResponse.imageSets}), the features' too; the plain one, without it. */
    imageSet?: FloorImageSet;
}

const DOORS_RENDERER = L.svg({pane: "doorsPane", padding: 0.5});
const NPC_SPAWN_RENDERER = L.svg({pane: "npcSpawnsPane", padding: 0.5});
const NPC_WANDER_RENDERER = L.svg({pane: "npcWanderPane", padding: 0.5});

const BOT_RENDERER = L.svg({pane: "botsPane", padding: 0.5});

const DOOR_STYLE: L.PathOptions = {
    color: "#f0883e",
    weight: 3,
    opacity: 0.95,
    lineCap: "butt",
    renderer: DOORS_RENDERER,
};

const NPC_SPAWN_STYLE: L.CircleMarkerOptions = {
    radius: 4,
    color: "#222",
    weight: 1,
    fillColor: "#7ee787",
    fillOpacity: 0.9,
    renderer: NPC_SPAWN_RENDERER,
};
const NPC_SPAWN_STYLE_AGGRO: L.CircleMarkerOptions = {
    ...NPC_SPAWN_STYLE,
    fillColor: "#ff7b72",
};
const NPC_SPAWN_BOX_STYLE: L.PathOptions = {
    color: "#7ee787",
    weight: 1,
    opacity: 0.4,
    fill: false,
    interactive: false,
    renderer: NPC_WANDER_RENDERER,
};
const NPC_SPAWN_BOX_STYLE_AGGRO: L.PathOptions = {
    ...NPC_SPAWN_BOX_STYLE,
    color: "#ff3b3b",
};
const NPC_WANDER_HIGHLIGHT: L.PolylineOptions = {
    color: "#7ee787",
    weight: 3,
    opacity: 1,
    fill: true,
    fillColor: "#7ee787",
    fillOpacity: 0.12,
    interactive: false,
    renderer: NPC_WANDER_RENDERER,
};
const NPC_WANDER_HIGHLIGHT_AGGRO: L.PolylineOptions = {
    ...NPC_WANDER_HIGHLIGHT,
    color: "#ff3b3b",
    fillColor: "#ff3b3b",
};

const BOT_TILE_RADIUS = 0.65;

const BOT_PIXEL_RADIUS = 7;
const BOT_PIXEL_RADIUS_SELECTED = 9;
const BOT_TILE_RADIUS_SELECTED = BOT_TILE_RADIUS * (BOT_PIXEL_RADIUS_SELECTED / BOT_PIXEL_RADIUS);
const BOT_TILE_MODE_MIN_ZOOM = Math.log2(BOT_PIXEL_RADIUS / BOT_TILE_RADIUS);
const tileRadiusPx = (z: number, selected: boolean) =>
    (selected ? BOT_TILE_RADIUS_SELECTED : BOT_TILE_RADIUS) * Math.pow(2, z);

const BOT_STYLE: L.PathOptions = {
    color: "#0d1117",
    weight: 1,
    fillColor: "#4ea1ff",
    fillOpacity: 0.9,
    renderer: BOT_RENDERER,
};

const BOT_STYLE_OFFLINE: L.PathOptions = {
    color: "#0d1117",
    weight: 1,
    fillColor: "#6e7681",
    fillOpacity: 0.55,
    renderer: BOT_RENDERER,
};

const BOT_STYLE_SELECTED: L.PathOptions = {
    color: "#3a0a2e",
    weight: 2,
    fillColor: "#ff4ec9",
    fillOpacity: 0.95,
    renderer: BOT_RENDERER,
};

/** The outline of a bot in the group. */
export const GROUP_STROKE = "#f0a030";
const withGroupStroke = (s: L.PathOptions): L.PathOptions => ({...s, color: GROUP_STROKE, weight: 3});
const BOT_STYLE_GROUPED = withGroupStroke(BOT_STYLE);
const BOT_STYLE_OFFLINE_GROUPED = withGroupStroke(BOT_STYLE_OFFLINE);
const BOT_STYLE_SELECTED_GROUPED = withGroupStroke(BOT_STYLE_SELECTED);

function botStyle(selected: boolean, online: boolean, grouped = false): L.PathOptions {
    if (grouped) {
        if (selected) return BOT_STYLE_SELECTED_GROUPED;
        return online ? BOT_STYLE_GROUPED : BOT_STYLE_OFFLINE_GROUPED;
    }
    if (selected) return BOT_STYLE_SELECTED;
    return online ? BOT_STYLE : BOT_STYLE_OFFLINE;
}

const NPC_RENDERER = L.svg({pane: "npcsPane", padding: 0.5});
const PLAYER_RENDERER = L.svg({pane: "playersPane", padding: 0.5});

const NPC_PIXEL_RADIUS = 4;
const PLAYER_PIXEL_RADIUS = 5;
const PLAYER_TILE_RADIUS = BOT_TILE_RADIUS * (PLAYER_PIXEL_RADIUS / BOT_PIXEL_RADIUS);
/** A player's dot's radius in pixels at a zoom of the 2D map. */
export const playerRadiusPx = (z: number) =>
    z >= BOT_TILE_MODE_MIN_ZOOM ? PLAYER_TILE_RADIUS * Math.pow(2, z) : PLAYER_PIXEL_RADIUS;

const NPC_STYLE: L.PathOptions = {
    color: "#0d1117",
    weight: 1,
    fillColor: "#56d364",
    fillOpacity: 0.85,
    renderer: NPC_RENDERER,
};

const NPC_STYLE_COMBAT: L.PathOptions = {
    ...NPC_STYLE,
    fillColor: "#f85149",
};

const npcRadiusPx = () => NPC_PIXEL_RADIUS;

const NPC_DOT: DotStyle = {stroke: "#0d1117", weight: 1, fill: "#56d364", fillOpacity: 0.85};
const NPC_DOT_COMBAT_FILL = "#f85149";

const PLAYER_STYLE: L.PathOptions = {
    color: "#0d1117",
    weight: 1,
    fillColor: "#ff9e64",
    fillOpacity: 0.9,
    renderer: PLAYER_RENDERER,
};

const PLAYER_DOT: DotStyle = {stroke: "#0d1117", weight: 1, fill: "#ff9e64", fillOpacity: 0.9};

const OBJECT_RENDERER = L.canvas({pane: "objectsPane", padding: 0.5});
const WALL_OBJECT_RENDERER = L.canvas({pane: "wallObjectsPane", padding: 0.5});
const OBJECT_PIXEL_RADIUS = 3;
const WALL_OBJECT_PIXEL_RADIUS = 3;

const OBJECT_STYLE: L.PathOptions = {
    stroke: false,
    fillColor: "#d2a24c",
    fillOpacity: 0.8,
    renderer: OBJECT_RENDERER,
};

const WALL_OBJECT_STYLE: L.PathOptions = {
    stroke: false,
    fillColor: "#8b98a8",
    fillOpacity: 0.7,
    renderer: WALL_OBJECT_RENDERER,
};

const HIGHLIGHT_RENDERER = L.svg({pane: "botBadgePane", padding: 0.5});
const HIGHLIGHT_STYLE: L.PathOptions = {
    color: "#ffffff",
    weight: 3,
    opacity: 1,
    fill: false,
    renderer: HIGHLIGHT_RENDERER,
};

function tileKey(x: number, zLocal: number): string {
    return `${x},${zLocal}`;
}

function clusterCellTiles(zoom: number): number {
    if (zoom >= BOT_TILE_MODE_MIN_ZOOM) return 1;
    const pxPerTile = Math.pow(2, zoom);
    return Math.max(1, Math.round((2 * BOT_PIXEL_RADIUS) / pxPerTile));
}

function cellKey(x: number, zLocal: number, cell: number): string {
    if (cell <= 1) return tileKey(x, zLocal);
    return `${Math.floor(x / cell)},${Math.floor(zLocal / cell)}`;
}

const EMPTY_ENTITIES: MapEntity[] = [];

const EMPTY_SHOPS: Shop[] = [];

function entitiesByCell(
    entities: MapEntity[],
    floor: number,
    floorHeight: number,
    cell: number,
): Map<string, MapEntity[]> {
    const m = new Map<string, MapEntity[]>();
    for (const e of entities) {
        if (Math.floor(e.z / floorHeight) !== floor) continue;
        const k = cellKey(e.x, e.z - floor * floorHeight, cell);
        const arr = m.get(k);
        if (arr) arr.push(e);
        else m.set(k, [e]);
    }
    return m;
}

/** When a spent object respawns, as a suffix: " now" or " in 12t (~8s)"; empty when unknown. */
export function formatRespawnEta(ticks: number | undefined): string {
    if (ticks == null) return "";
    if (ticks <= 0) return " now";
    return ` in ${ticks}t (~${Math.round(ticks * 0.64)}s)`;
}

const BADGE_ICON_CACHE = new Map<string, L.DivIcon>();

function badgeIcon(count: number, diameterPx: number): L.DivIcon {
    const digits = String(count).length;
    const fontPx = Math.round(Math.max(9, Math.min(diameterPx * 0.9, (diameterPx * 1.5) / digits)));
    const box = Math.max(16, Math.ceil(diameterPx));
    const key = `${count}:${fontPx}:${box}`;
    let icon = BADGE_ICON_CACHE.get(key);
    if (!icon) {
        icon = L.divIcon({
            className: "bot-count-badge",
            html: `<span style="font-size:${fontPx}px">${count}</span>`,
            iconSize: [box, box],
            iconAnchor: [box / 2, box / 2],
        });
        BADGE_ICON_CACHE.set(key, icon);
    }
    return icon;
}

const EMPTY_BADGE_ICON = L.divIcon({className: "bot-count-badge", html: "", iconSize: [0, 0]});

const LUMBRIDGE_INITIAL_BOUNDS: [[number, number], [number, number]] = [
    [580, 1008 - 60],
    [700, 1008 - 180],
];

/** Shows `cam` on `map`, a world `width` tiles across, at once: its centre, and its zoom where it has one. */
export function showCamera(map: L.Map, cam: {x: number; z: number; zoom: number}, width: number): void {
    map.invalidateSize({pan: false});
    const h = map.getSize().y || 600;
    const lz = cam.zoom > 0 ? Math.log2(h / cam.zoom) : map.getZoom();
    map.setView(L.latLng(cam.z, mirrorX(cam.x, width)), lz, {animate: false});
}

function UrlViewSync({
    width,
    active,
    sharedView,
    writeUrl,
}: {
    width: number;
    active: boolean;
    sharedView?: {current: {x: number; z: number; zoom: number} | null};
    writeUrl: boolean;
}) {
    const map = useMap();
    const adoptingRef = useRef(false);
    // Shown, the map takes up the shared camera before the browser paints, so it never shows a frame of where it was.
    useLayoutEffect(() => {
        if (!active) return;
        const sv = sharedView?.current ? {...sharedView.current} : null;
        adoptingRef.current = true;
        try {
            map.invalidateSize({pan: false});
            if (sv) showCamera(map, sv, width);
        } finally {
            adoptingRef.current = false;
        }
    }, [map, width, active, sharedView]);
    useEffect(() => {
        if (!active) return;
        let timer: ReturnType<typeof setTimeout> | null = null;
        const write = () => {
            if (!writeUrl) return;
            const c = map.getCenter();
            const h = map.getSize().y || 600;
            const x = width - c.lng;
            const z = c.lat;
            const zoom = h / Math.pow(2, map.getZoom());
            if (sharedView) sharedView.current = {x, z, zoom};
            const p = new URLSearchParams(location.search);
            p.set("x", x.toFixed(1));
            p.set("z", z.toFixed(1));
            p.set("zoom", zoom.toFixed(1));
            history.replaceState(null, "", `${location.pathname}?${p}`);
        };
        const onMoveEnd = () => {
            if (adoptingRef.current) return;
            const c = map.getCenter();
            const h = map.getSize().y || 600;
            if (sharedView)
                sharedView.current = {
                    x: width - c.lng,
                    z: c.lat,
                    zoom: h / Math.pow(2, map.getZoom()),
                };
            if (timer) clearTimeout(timer);
            timer = setTimeout(write, 300);
        };
        map.on("moveend zoomend", onMoveEnd);
        return () => {
            map.off("moveend zoomend", onMoveEnd);
            if (timer) clearTimeout(timer);
        };
    }, [map, width, active, sharedView, writeUrl]);
    return null;
}

function MapHandle({onMap}: {onMap: (map: L.Map | null) => void}) {
    const map = useMap();
    useEffect(() => {
        onMap(map);
        return () => onMap(null);
    }, [map, onMap]);
    return null;
}

const NO_SHOPS: Shop[] = [];

// Hidden, the map keeps what it last drew: the live world's every change would otherwise re-render it unseen. It
// catches up on the render that shows it.
function sameWhileHidden(prev: WorldMapProps, next: WorldMapProps): boolean {
    if (prev.active !== false || next.active !== false) {
        const keys = Object.keys(next) as (keyof WorldMapProps)[];
        return keys.length === Object.keys(prev).length && keys.every((k) => Object.is(prev[k], next[k]));
    }
    return (
        prev.floors === next.floors &&
        prev.floor === next.floor &&
        prev.layers === next.layers &&
        prev.imageSet === next.imageSet
    );
}

/**
 * The 2D map of the world, one floor at a time: the landscape's layers, the bots, and the NPCs, players and objects
 * they see. Hovering a tile lists what is on it; a click selects the bot, shop or transport there, or pins the list.
 */
export const WorldMap = memo(function WorldMap({
    floors,
    floor,
    layers,
    world,
    active,
    sharedView,
    bots,
    objectRespawns,
    objectDefs,
    selectedBot,
    groupBots,
    shops = NO_SHOPS,
    selectedShop = null,
    onSelectBot,
    onSelectShop = noop,
    followBot,
    followKey,
    followAt,
    onFollowBreak,
    focusBot,
    panTarget,
    onFloorChange,
    onHover,
    interactive = true,
    onPickEntity,
    overlays,
    glide,
    writeUrl = true,
    zoomControl = true,
    onMap,
    onPickTile,
    onHoverPick,
    onPressPick,
    staticPickAt,
    imageSet,
    hiddenBox = null,
    plainLabels = false,
    transportPlaces,
    onPickTransportPlace,
}: WorldMapProps) {
    const fullBounds = useMemo<[[number, number], [number, number]]>(
        () => [
            [0, 0],
            [floors.floorHeight, floors.width],
        ],
        [floors.floorHeight, floors.width],
    );

    const fc = useFloorGeoJson(floor, imageSet);
    const doorTypes = useDoorTypes();
    const dangerByTile = useFloorDanger(floor, layers.dangerZones);

    const npcEntities = world.npcs;
    const playerEntities = useMemo(() => {
        const ownIndexes = new Set<number>();
        const ownNames = new Set<string>();
        for (const b of bots) {
            if (b.serverIndex != null) ownIndexes.add(b.serverIndex);
            ownNames.add(b.username.toLowerCase());
        }
        return world.players.filter(
            (p) => !ownIndexes.has(p.serverIndex) && !(p.name && ownNames.has(p.name.toLowerCase())),
        );
    }, [bots, world.players]);
    const followPlayerPos = useMemo(() => {
        const fh = floors.floorHeight;
        const at = (p: {x: number; z: number}) => ({x: p.x, z: p.z, floor: fh > 0 ? Math.floor(p.z / fh) : 0});
        if (followAt) return at(followAt);
        if (!followKey) return null;
        const key = /^(npc|pl):(\d+)$/.exec(followKey);
        const lc = followKey.toLowerCase();
        const p = key
            ? (key[1] === "npc" ? npcEntities : playerEntities).find((e) => e.serverIndex === Number(key[2]))
            : playerEntities.find((e) => e.name?.toLowerCase() === lc);
        return p ? at(p) : null;
    }, [followKey, followAt, npcEntities, playerEntities, floors.floorHeight]);
    const objectEntities = useMemo<InspectorObject[]>(() => {
        const base = world.objects.filter((o) => o.id >= 0);
        if (!objectRespawns || objectRespawns.length === 0) return base;
        const byTile = new Map<string, ObjectRespawn>();
        for (const r of objectRespawns) byTile.set(`${r.x},${r.z}`, r);
        return base.map((o) => {
            const r = byTile.get(`${o.x},${o.z}`);
            if (!r) return o;
            return {...o, respawnName: objectDefs?.get(r.id)?.name ?? `#${r.id}`, respawnTicks: r.t};
        });
    }, [world.objects, objectRespawns, objectDefs]);
    const wallEntities = useMemo(() => world.wallObjects.filter((w) => w.id >= 0), [world.wallObjects]);

    return (
        <MapContainer
            crs={NORTH_UP_SIMPLE_CRS}
            minZoom={-4}
            maxZoom={10}
            scrollWheelZoom={false}
            smoothWheelZoom
            smoothSensitivity={1}
            zoomSnap={0}
            zoomDelta={0.5}
            attributionControl={false}
            zoomControl={zoomControl}
            bounds={LUMBRIDGE_INITIAL_BOUNDS}
            maxBounds={L.latLngBounds(fullBounds).pad(0.2)}
            className="map-container"
        >
            <UrlViewSync width={floors.width} active={active ?? true} sharedView={sharedView} writeUrl={writeUrl} />
            {onMap && <MapHandle onMap={onMap} />}
            <Pane name="terrainPane" style={{zIndex: 200}} />
            <Pane name="wallsPane" style={{zIndex: 250}} />
            <Pane name="scenerySpritesPane" style={{zIndex: 260}} />
            <Pane name="wallLinesPane" style={{zIndex: 265}} />
            <Pane name="doorsPane" style={{zIndex: 270}} />
            <Pane name="dangerPane" style={{zIndex: 280}} />
            <Pane name="wallObjectsPane" style={{zIndex: 356}} />
            <Pane name="objectsPane" style={{zIndex: 358}} />
            <Pane name="playersPane" style={{zIndex: 390}} />
            <Pane name="shopsPane" style={{zIndex: 430}} />
            <Pane name="botsPane" style={{zIndex: 450}} />
            <Pane name="npcsPane" style={{zIndex: 460}} />
            <Pane name="npcWanderPane" style={{zIndex: 470}} />
            <Pane name="npcSpawnsPane" style={{zIndex: 490}} />
            <Pane name="botBadgePane" style={{zIndex: 640}} />
            <Pane name="selectionMaskPane" style={{zIndex: 645}} />

            {layers.terrain && (
                <FloorImageLayer
                    key={`terrain-${imageSet ?? "plain"}-${floor}`}
                    url={terrainPngUrl(floor, imageSet)}
                    part="terrain"
                    tiles={floors.tiles}
                    bounds={fullBounds}
                    pane="terrainPane"
                />
            )}
            {layers.blocked && (
                <FloorImageLayer
                    key={`walls-fill-${imageSet ?? "plain"}-${floor}`}
                    url={wallsFillPngUrl(floor, imageSet)}
                    part="walls-fill"
                    tiles={floors.tiles}
                    bounds={fullBounds}
                    pane="wallsPane"
                />
            )}
            {layers.walls && (
                <FloorImageLayer
                    key={`walls-lines-${imageSet ?? "plain"}-${floor}`}
                    url={wallsLinesPngUrl(floor, imageSet)}
                    part="walls-lines"
                    tiles={floors.tiles}
                    bounds={fullBounds}
                    pane="wallLinesPane"
                />
            )}
            {layers.dangerZones && (
                <ImageOverlay
                    key={`danger-${floor}`}
                    url={dangerPngUrl(floor)}
                    bounds={fullBounds}
                    pane="dangerPane"
                    opacity={1.0}
                />
            )}
            {layers.scenerySprites && (
                <ScenerySpriteLayer
                    floor={floor}
                    width={floors.width}
                    pane="scenerySpritesPane"
                    objects={world.objects}
                />
            )}

            <FloorGeoJsonLayers
                fc={fc}
                floor={floor}
                width={floors.width}
                showDoors={layers.doors}
                wallObjects={world.wallObjects}
                doorTypes={doorTypes}
                showNpcSpawns={layers.npcSpawns}
                showNpcWanderZones={layers.npcWanderZones}
                hiddenBox={hiddenBox}
                plain={plainLabels}
                onPickSpawn={onPickTile ?? undefined}
            />

            {layers.wallObjects && (
                <EntityMarkers
                    entities={wallEntities}
                    width={floors.width}
                    floorHeight={floors.floorHeight}
                    floor={floor}
                    pane="wallObjectsPane"
                    radius={WALL_OBJECT_PIXEL_RADIUS}
                    style={WALL_OBJECT_STYLE}
                />
            )}
            {layers.objects && (
                <EntityMarkers
                    entities={objectEntities}
                    width={floors.width}
                    floorHeight={floors.floorHeight}
                    floor={floor}
                    pane="objectsPane"
                    radius={OBJECT_PIXEL_RADIUS}
                    style={OBJECT_STYLE}
                />
            )}
            {layers.npcs && glide && (
                <GlidingDots
                    entities={npcEntities}
                    width={floors.width}
                    floorHeight={floors.floorHeight}
                    floor={floor}
                    pane="npcsPane"
                    radius={npcRadiusPx}
                    style={NPC_DOT}
                    combatFill={NPC_DOT_COMBAT_FILL}
                    glide={glide}
                />
            )}
            {layers.players && glide && (
                <GlidingDots
                    entities={playerEntities}
                    width={floors.width}
                    floorHeight={floors.floorHeight}
                    floor={floor}
                    pane="playersPane"
                    radius={playerRadiusPx}
                    style={PLAYER_DOT}
                    combatFill={null}
                    glide={glide}
                />
            )}
            {layers.npcs && !glide && (
                <EntityMarkers
                    entities={npcEntities}
                    width={floors.width}
                    floorHeight={floors.floorHeight}
                    floor={floor}
                    pane="npcsPane"
                    radius={NPC_PIXEL_RADIUS}
                    style={NPC_STYLE}
                    combatStyle={NPC_STYLE_COMBAT}
                />
            )}
            {layers.players && !glide && (
                <ScaledPlayerMarkers
                    entities={playerEntities}
                    width={floors.width}
                    floorHeight={floors.floorHeight}
                    floor={floor}
                    pane="playersPane"
                    style={PLAYER_STYLE}
                />
            )}

            {layers.shops && (
                <ShopMarkers
                    shops={shops}
                    selectedShop={selectedShop}
                    width={floors.width}
                    floorHeight={floors.floorHeight}
                    floor={floor}
                />
            )}

            {overlays?.({
                width: floors.width,
                floorHeight: floors.floorHeight,
                floor,
                npcs: npcEntities,
                players: playerEntities,
                objects: objectEntities,
                wallObjects: wallEntities,
                fc,
            })}

            <BotMarkers
                bots={layers.bots ? bots : NO_BOTS}
                selectedBot={selectedBot}
                groupBots={groupBots ?? null}
                width={floors.width}
                floorHeight={floors.floorHeight}
                floor={floor}
                followBot={followBot}
                followPos={followPlayerPos}
                onFollowBreak={followKey || followAt ? onFollowBreak : undefined}
                focusBot={focusBot}
                onFloorChange={onFloorChange}
                active={active ?? true}
            />

            <PanToTarget
                target={panTarget}
                width={floors.width}
                floorHeight={floors.floorHeight}
                floor={floor}
                onFloorChange={onFloorChange}
            />

            <HoverProbe onHover={onHover} />
            <TileInspector
                bots={layers.bots ? bots : NO_BOTS}
                npcs={layers.npcs ? npcEntities : EMPTY_ENTITIES}
                players={layers.players ? playerEntities : EMPTY_ENTITIES}
                objects={layers.objects ? objectEntities : EMPTY_ENTITIES}
                wallObjects={layers.wallObjects ? wallEntities : EMPTY_ENTITIES}
                shops={layers.shops ? shops : EMPTY_SHOPS}
                danger={layers.dangerZones ? dangerByTile : null}
                width={floors.width}
                floorHeight={floors.floorHeight}
                floor={floor}
                selectedBot={selectedBot}
                selectedShop={selectedShop}
                onSelectBot={onSelectBot}
                onSelectShop={onSelectShop}
                selectionEnabled={interactive}
                onPickEntity={onPickEntity}
                onPickTile={onPickTile}
                onHoverPick={onHoverPick}
                onPressPick={onPressPick}
                staticPickAt={staticPickAt}
                objectDefs={objectDefs}
                plain={plainLabels}
                transportPlaces={transportPlaces}
                onPickTransportPlace={onPickTransportPlace}
            />
        </MapContainer>
    );
}, sameWhileHidden);

export function useFloorGeoJson(floor: number, set?: FloorImageSet): GeoJSON.FeatureCollection | null {
    const [loaded, setLoaded] = useState<{key: string; fc: GeoJSON.FeatureCollection} | null>(null);
    const key = `${floor}:${set ?? ""}`;
    useEffect(() => {
        if (loadedFloorGeoJson(floor, set)) return;
        let cancelled = false;
        fetchFloorGeoJson(floor, set).then(
            (fc) => {
                if (!cancelled) setLoaded({key: `${floor}:${set ?? ""}`, fc});
            },
            () => {
                // Surface as empty until next floor change.
            },
        );
        return () => {
            cancelled = true;
        };
    }, [floor, set]);
    return loadedFloorGeoJson(floor, set) ?? (loaded?.key === key ? loaded.fc : null);
}

function useFloorDanger(floor: number, enabled: boolean): Map<string, number> | null {
    const [loaded, setLoaded] = useState<{floor: number; byTile: Map<string, number>} | null>(null);
    if (!enabled && loaded) setLoaded(null);
    useEffect(() => {
        if (!enabled) return;
        let cancelled = false;
        fetchFloorDanger(floor).then(
            (d) => {
                if (cancelled) return;
                const m = new Map<string, number>();
                for (let i = 0; i < d.x.length; i++) {
                    m.set(tileKey(d.x[i], d.z[i]), d.v[i]);
                }
                setLoaded({floor, byTile: m});
            },
            () => {
                // Surface as no data until the next floor change / re-toggle.
            },
        );
        return () => {
            cancelled = true;
        };
    }, [floor, enabled]);
    return enabled && loaded?.floor === floor ? loaded.byTile : null;
}

interface FloorGeoJsonLayersProps {
    fc: GeoJSON.FeatureCollection | null;
    floor: number;
    width: number;
    showDoors: boolean;
    /**
     * The live boundaries (`WorldPools.wallObjects`, z absolute): a baked door with another boundary standing on its edge
     * is drawn as that one, or not at all for none.
     */
    wallObjects: readonly LiveRow[];
    /** Each boundary's door type (1 blocks: a closed door), null while unknown: a door that does not block is open. */
    doorTypes: ReadonlyMap<number, number> | null;
    showNpcSpawns: boolean;
    showNpcWanderZones: boolean;
    hiddenBox: {x0: number; z0: number; x1: number; z1: number} | null;
    plain: boolean;
    /** Given, a click on a spawn picks it, and goes no further. */
    onPickSpawn?: (pick: PickedEntity) => void;
}

// Whether every point of a feature lies inside `box`, floor-local z.
function featureInside(f: GeoJSON.Feature, box: {x0: number; z0: number; x1: number; z1: number}): boolean {
    const pts = featurePoints(f);
    return pts.length > 0 && pts.every((pt) => pointInside(pt, box));
}

// Whether any of the feature's points lies in `box`.
function featureTouches(f: GeoJSON.Feature, box: {x0: number; z0: number; x1: number; z1: number}): boolean {
    return featurePoints(f).some((pt) => pointInside(pt, box));
}

function pointInside([x, z]: number[], box: {x0: number; z0: number; x1: number; z1: number}): boolean {
    return x >= box.x0 && x <= box.x1 + 1 && z >= box.z0 && z <= box.z1 + 1;
}

function featurePoints(f: GeoJSON.Feature): number[][] {
    return f.geometry.type === "Point"
        ? [f.geometry.coordinates]
        : f.geometry.type === "LineString"
          ? f.geometry.coordinates
          : f.geometry.type === "Polygon"
            ? f.geometry.coordinates.flat()
            : [];
}

const OPEN_DOOR_STYLE: L.PathOptions = {...DOOR_STYLE, dashArray: "2 3", opacity: 0.8};
const HIDDEN_DOOR_STYLE: L.PathOptions = {...DOOR_STYLE, opacity: 0};

/** A door drawn closed, open (it does not block: a doorframe, a gate standing open) or not at all. */
function doorStyleOf(boundary: number | undefined, doorTypes: ReadonlyMap<number, number> | null): L.PathOptions {
    const t = boundary == null ? undefined : doorTypes?.get(boundary);
    return t != null && t !== 1 ? OPEN_DOOR_STYLE : DOOR_STYLE;
}

/** Each boundary's door type, from the bake's door library; null until it loads, and for good when it cannot. */
function useDoorTypes(): ReadonlyMap<number, number> | null {
    const [types, setTypes] = useState<ReadonlyMap<number, number> | null>(null);
    useEffect(() => {
        let alive = true;
        void fetchDoorData().then((d) => {
            if (alive && d) setTypes(new Map([...d.defs.values()].map((def) => [def.id, def.doorType])));
        });
        return () => {
            alive = false;
        };
    }, []);
    return types;
}
const npcSpawnBoxStyle = (f?: GeoJSON.Feature) =>
    (f?.properties as NpcSpawnProperties | undefined)?.aggressive ? NPC_SPAWN_BOX_STYLE_AGGRO : NPC_SPAWN_BOX_STYLE;

const FloorGeoJsonLayers = memo(function FloorGeoJsonLayers({
    fc,
    floor,
    width,
    showDoors,
    wallObjects,
    doorTypes,
    showNpcSpawns,
    showNpcWanderZones,
    hiddenBox,
    plain,
    onPickSpawn,
}: FloorGeoJsonLayersProps) {
    const coordsToLatLng = useMemo(() => (c: [number, number]) => L.latLng(c[1], mirrorX(c[0], width)), [width]);
    const bakedDoors = useMemo(() => bakedDoorEdges(fc?.features ?? []), [fc]);
    // Kept while the live doors stay as they are: the pool's array is new at each update, the doors seldom change.
    const liveNow = liveDoorEdges(wallObjects, floor, bakedDoors);
    const liveKey = edgesKey(liveNow);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- keyed on the doors the rows change, not on their array
    const liveEdges = useMemo(() => liveNow, [liveKey, bakedDoors]);
    // A baked door whose edge a live boundary holds is drawn as that one; every door closed or open by its type.
    const doorStyle = useCallback(
        (f?: GeoJSON.Feature) => {
            const props = f?.properties as {source?: string; dir?: number; id?: number} | undefined;
            if (props?.source !== "boundary") return DOOR_STYLE;
            if (f?.geometry.type === "LineString" && liveEdges.size > 0) {
                const e = doorEdgeOf(props, f.geometry.coordinates);
                if (e && liveEdges.has(`${e.x},${e.z},${e.dir}`)) return HIDDEN_DOOR_STYLE;
            }
            return doorStyleOf(props.id, doorTypes);
        },
        [liveEdges, doorTypes],
    );
    const drawnLiveDoors = useMemo(() => {
        const out: {key: string; id: number; xz: [number, number][]; line: L.LatLng[]}[] = [];
        for (const [k, id] of liveEdges) {
            if (id < 0) continue;
            const [x, z, dir] = k.split(",").map(Number);
            const line = doorLine(x, z, dir);
            if (line) out.push({key: k, id, xz: line, line: line.map((c) => coordsToLatLng(c))});
        }
        return out;
    }, [liveEdges, coordsToLatLng]);

    const map = useMap();
    const highlightRef = useRef<L.Rectangle | null>(null);
    const clearHighlight = useCallback(() => {
        if (highlightRef.current) {
            map.removeLayer(highlightRef.current);
            highlightRef.current = null;
        }
    }, [map]);
    useEffect(() => clearHighlight, [floor, clearHighlight]);
    // The spawn last pointed at; numbered, so each one's tip starts afresh.
    const [spawnTip, setSpawnTip] = useState<{el: Element; p: NpcSpawnProperties; n: number} | null>(null);

    if (!fc) return null;

    return (
        <>
            {spawnTip && showNpcSpawns && (
                <Tooltip key={spawnTip.n} anchor={spawnTip.el} content={<NpcSpawnTip p={spawnTip.p} plain={plain} />} />
            )}
            {showDoors && (
                <GeoJSON
                    key={`doors-${floor}-${hiddenBox ? "hiding" : "all"}`}
                    data={fc}
                    coordsToLatLng={coordsToLatLng}
                    filter={(f) =>
                        (f.properties as FeatureProperties).kind === "door" &&
                        !(hiddenBox && featureInside(f as GeoJSON.Feature, hiddenBox))
                    }
                    style={doorStyle}
                />
            )}
            {showDoors &&
                drawnLiveDoors.map((d) =>
                    hiddenBox && d.xz.every((pt) => pointInside(pt, hiddenBox)) ? null : (
                        <Polyline
                            key={d.key}
                            positions={d.line}
                            renderer={DOORS_RENDERER}
                            pathOptions={doorStyleOf(d.id, doorTypes)}
                        />
                    ),
                )}
            {showNpcSpawns && (
                <GeoJSON
                    key={`npcspawns-${floor}-${hiddenBox ? "hiding" : "all"}-${plain ? "plain" : "full"}`}
                    data={fc}
                    coordsToLatLng={coordsToLatLng}
                    filter={(f) =>
                        (f.properties as FeatureProperties).kind === "npcSpawn" &&
                        f.geometry.type === "Point" &&
                        !(hiddenBox && featureTouches(f as GeoJSON.Feature, hiddenBox))
                    }
                    pointToLayer={(f, latlng) => {
                        const p = f.properties as NpcSpawnProperties;
                        const m = L.circleMarker(latlng, {
                            ...(p.aggressive ? NPC_SPAWN_STYLE_AGGRO : NPC_SPAWN_STYLE),
                            bubblingMouseEvents: !onPickSpawn,
                        });
                        if (onPickSpawn) {
                            m.on("click", () =>
                                onPickSpawn({
                                    kind: "npc",
                                    name: p.name,
                                    npcId: p.id,
                                    serverIndex: p.serverIndex,
                                    inCombat: false,
                                }),
                            );
                        }
                        m.on("mouseover", () => {
                            const el = m.getElement();
                            if (el) setSpawnTip((was) => (was?.el === el ? was : {el, p, n: (was?.n ?? 0) + 1}));
                        });
                        if (p.box) {
                            const [x0, z0, x1, z1] = p.box;
                            m.on("mouseover", () => {
                                clearHighlight();
                                const bounds = L.latLngBounds(coordsToLatLng([x0, z0]), coordsToLatLng([x1, z1]));
                                highlightRef.current = L.rectangle(
                                    bounds,
                                    p.aggressive ? NPC_WANDER_HIGHLIGHT_AGGRO : NPC_WANDER_HIGHLIGHT,
                                ).addTo(map);
                            });
                            m.on("mouseout", clearHighlight);
                        }
                        return m;
                    }}
                />
            )}
            {showNpcWanderZones && (
                <GeoJSON
                    key={`npcwander-${floor}-${hiddenBox ? "hiding" : "all"}`}
                    data={fc}
                    coordsToLatLng={coordsToLatLng}
                    filter={(f) =>
                        (f.properties as FeatureProperties).kind === "npcSpawn" &&
                        f.geometry.type === "Polygon" &&
                        !(hiddenBox && featureTouches(f as GeoJSON.Feature, hiddenBox))
                    }
                    style={npcSpawnBoxStyle}
                />
            )}
        </>
    );
});

function NpcSpawnTip({p, plain}: {p: NpcSpawnProperties; plain: boolean}) {
    const rows: [string, string][] = [];
    if (p.combatLevel != null) rows.push(["combat", String(p.combatLevel)]);
    if (p.hits != null) rows.push(["hits", String(p.hits)]);
    if (p.attack != null && (p.attack || p.strength || p.defense)) {
        rows.push(["att/str/def", `${p.attack}/${p.strength ?? 0}/${p.defense ?? 0}`]);
    }
    rows.push(["aggressive", p.aggressive ? "yes" : "no"]);
    rows.push(["attackable", p.attackable ? "yes" : "no"]);
    if (p.ranged) rows.push(["ranged", "yes"]);
    if (p.members) rows.push(["members", "yes"]);
    if (p.respawnTime != null) rows.push(["respawn", `${p.respawnTime} ticks`]);
    if (!plain) {
        rows.push(["npc id", String(p.id)]);
        rows.push(["server index", String(p.serverIndex)]);
    }
    return (
        <div className="npc-tip">
            <div className="npc-tip-name">{p.name}</div>
            {p.description && <div className="npc-tip-desc">{p.description}</div>}
            {rows.map(([label, value]) => (
                <div key={label} className="npc-tip-row">
                    <span>{label}</span>
                    <span>{value}</span>
                </div>
            ))}
        </div>
    );
}

let activeFlash: L.CircleMarker | null = null;

function flashTile(map: L.Map, latlng: L.LatLng, label: string) {
    if (activeFlash) {
        map.removeLayer(activeFlash);
        activeFlash = null;
    }
    const flash = L.circleMarker(latlng, {
        radius: 12,
        color: "#ffd166",
        weight: 3,
        fillColor: "#ffd166",
        fillOpacity: 0.4,
    }).addTo(map);
    flash.bindTooltip(`→ ${label}`, {permanent: true, direction: "top"}).openTooltip();
    activeFlash = flash;
    window.setTimeout(() => {
        if (activeFlash === flash) {
            map.removeLayer(flash);
            activeFlash = null;
        }
    }, 2500);
}

interface PanToTargetProps {
    target: {x: number; z: number; floor: number; label: string; nonce: number} | null;
    width: number;
    floorHeight: number;
    floor: number;
    onFloorChange: FloorSetter;
}

function PanToTarget({target, width, floorHeight, floor, onFloorChange}: PanToTargetProps) {
    const map = useMap();
    useEffect(() => {
        if (!target) return;
        if (target.floor !== floor) onFloorChange(target.floor, "pan-target");
        const latlng = tileCenter(target.x, target.z - target.floor * floorHeight, width);
        const go = () => {
            map.setView(latlng, Math.max(map.getZoom(), 1), {animate: true});
            flashTile(map, latlng, target.label);
        };
        if (target.floor !== floor) requestAnimationFrame(go);
        else go();
        // eslint-disable-next-line react-hooks/exhaustive-deps -- fires only on a new pan request (nonce)
    }, [target?.nonce]);
    return null;
}

interface BotMarkersProps {
    bots: BotLive[];
    selectedBot: string | null;
    groupBots: ReadonlySet<string> | null;
    width: number;
    floorHeight: number;
    floor: number;
    followBot: boolean;
    followPos?: {x: number; z: number; floor: number} | null;
    /** Told when the user drags the map off what it follows. */
    onFollowBreak?: () => void;
    focusBot: number;
    onFloorChange: FloorSetter;
    active: boolean;
}

const NO_BOTS: BotLive[] = [];

const BotMarkers = memo(function BotMarkers({
    bots,
    selectedBot,
    groupBots,
    width,
    floorHeight,
    floor,
    followBot,
    followPos,
    onFollowBreak,
    focusBot,
    onFloorChange,
    active,
}: BotMarkersProps) {
    const map = useMap();
    const [zoom, setZoom] = useState(map.getZoom());
    useMapEvents({
        zoom: () => setZoom(map.getZoom()),
        zoomend: () => setZoom(map.getZoom()),
        // Leaflet fires it for a user's drag alone, never for the pans that follow.
        dragstart: () => onFollowBreak?.(),
    });
    const tileMode = zoom >= BOT_TILE_MODE_MIN_ZOOM;

    const selected = bots.find((b) => b.username === selectedBot) ?? null;
    const selPos = selected?.position ?? null;
    const selKey = selPos ? `${selPos.x},${selPos.z}` : null;
    const folPos = followPos ?? (followBot ? selPos : null);
    const folKey = folPos ? `${folPos.x},${folPos.z}` : null;

    useEffect(() => {
        if (!folPos) return;
        if (folPos.floor !== floor) onFloorChange(folPos.floor, "follow");
    }, [folKey, folPos, floor, onFloorChange]);

    useEffect(() => {
        if (focusBot === 0 || !selPos) return;
        if (selPos.floor !== floor) onFloorChange(selPos.floor, "focus-on-select");
        if (!active) return;
        const latlng = tileCenter(selPos.x, selPos.z - selPos.floor * floorHeight, width);
        map.setView(latlng, map.getZoom(), {animate: true});
        // eslint-disable-next-line react-hooks/exhaustive-deps -- intentionally fires only on a new selection (focusBot tick)
    }, [focusBot]);

    useEffect(() => {
        if (folPos?.floor !== floor) return;
        const latlng = tileCenter(folPos.x, folPos.z - folPos.floor * floorHeight, width);
        map.panTo(latlng, {animate: true, duration: 0.25});
    }, [folKey, folPos, floor, width, floorHeight, map]);

    const cellTiles = clusterCellTiles(zoom);
    const display = useMemo(() => {
        const cells = new Map<string, BotLive[]>();
        for (const b of bots) {
            const p = b.position;
            if (p?.floor !== floor) continue;
            const k = cellKey(p.x, p.z - p.floor * floorHeight, cellTiles);
            const arr = cells.get(k);
            if (arr) arr.push(b);
            else cells.set(k, [b]);
        }
        const byUser = new Map<
            string,
            {
                cx: number;
                czLocal: number;
                count: number;
                repUser: string;
                hasSelected: boolean;
                anyOnline: boolean;
                anyGrouped: boolean;
            }
        >();
        for (const group of cells.values()) {
            let sx = 0;
            let sz = 0;
            let repUser = group[0].username;
            for (const b of group) {
                const p = b.position;
                if (!p) continue;
                sx += p.x;
                sz += p.z - p.floor * floorHeight;
                if (b.username < repUser) repUser = b.username;
            }
            const hasSelected = group.some((b) => b.username === selectedBot);
            if (hasSelected && selectedBot != null) repUser = selectedBot;
            const info = {
                cx: sx / group.length,
                czLocal: sz / group.length,
                count: group.length,
                repUser,
                hasSelected,
                anyOnline: group.some((b) => b.status === "ONLINE"),
                anyGrouped: groupBots != null && group.some((b) => groupBots.has(b.username)),
            };
            for (const b of group) byUser.set(b.username, info);
        }
        return byUser;
    }, [bots, floor, floorHeight, selectedBot, groupBots, cellTiles]);

    const selectedCircleRef = useRef<L.CircleMarker>(null);
    useEffect(() => {
        selectedCircleRef.current?.bringToFront();
    }, [selectedBot, selKey, zoom, tileMode]);

    return (
        <>
            {bots.map((b) => {
                const d = display.get(b.username);
                if (!d) return null;
                const isRep = d.repUser === b.username;
                const radius = !isRep
                    ? 0
                    : tileMode
                      ? tileRadiusPx(zoom, d.hasSelected)
                      : d.hasSelected
                        ? BOT_PIXEL_RADIUS_SELECTED
                        : BOT_PIXEL_RADIUS;
                return (
                    <CircleMarker
                        key={`b-${b.username}`}
                        ref={b.username === selectedBot ? selectedCircleRef : undefined}
                        center={tileCenter(d.cx, d.czLocal, width)}
                        radius={radius}
                        pathOptions={botStyle(d.hasSelected, d.anyOnline, d.anyGrouped)}
                        interactive={false}
                    />
                );
            })}
            {bots.map((b) => {
                const d = display.get(b.username);
                if (!d) return null;
                const show = d.repUser === b.username && d.count > 1;
                const diameterPx = tileMode
                    ? 2 * tileRadiusPx(zoom, d.hasSelected)
                    : 2 * (d.hasSelected ? BOT_PIXEL_RADIUS_SELECTED : BOT_PIXEL_RADIUS);
                return (
                    <Marker
                        key={`badge-${b.username}`}
                        position={tileCenter(d.cx, d.czLocal, width)}
                        icon={show ? badgeIcon(d.count, diameterPx) : EMPTY_BADGE_ICON}
                        pane="botBadgePane"
                        interactive={false}
                    />
                );
            })}
        </>
    );
});

interface EntityMarkersProps {
    entities: MapEntity[];
    width: number;
    floorHeight: number;
    floor: number;
    pane: string;
    radius: number;
    style: L.PathOptions;
    combatStyle?: L.PathOptions;
}

interface PoolEntry {
    e: MapEntity;
    present: boolean;
}

function usePersistentEntities(entities: MapEntity[], cap: number): PoolEntry[] {
    const [pool, setPool] = useState<{entities: MapEntity[] | null; cap: number; entries: PoolEntry[]}>({
        entities: null,
        cap,
        entries: [],
    });
    if (pool.entities === entities && pool.cap === cap) return pool.entries;
    const entries = nextPool(pool.entries, entities, cap);
    setPool({entities, cap, entries});
    return entries;
}

function nextPool(prev: readonly PoolEntry[], entities: MapEntity[], cap: number): PoolEntry[] {
    const fresh = new Map<number, MapEntity>();
    for (const e of entities) fresh.set(e.serverIndex, e);
    const pool = new Map<number, PoolEntry>();
    for (const old of prev) {
        const e = fresh.get(old.e.serverIndex);
        pool.set(old.e.serverIndex, e ? {e, present: true} : {e: old.e, present: false});
    }
    for (const [k, e] of fresh) {
        if (!pool.has(k)) pool.set(k, {e, present: true});
    }
    if (pool.size > cap) {
        for (const [k, v] of pool) {
            if (pool.size <= cap) break;
            if (!v.present) pool.delete(k);
        }
    }
    return [...pool.values()];
}

const ENTITY_POOL_CAP = 3000;

const ScaledPlayerMarkers = memo(function ScaledPlayerMarkers(props: Omit<EntityMarkersProps, "radius">) {
    const map = useMap();
    const [zoom, setZoom] = useState(map.getZoom());
    useMapEvents({
        zoom: () => setZoom(map.getZoom()),
        zoomend: () => setZoom(map.getZoom()),
    });
    return <EntityMarkers {...props} radius={playerRadiusPx(zoom)} />;
});

const EntityMarkers = memo(function EntityMarkers({
    entities,
    width,
    floorHeight,
    floor,
    pane,
    radius,
    style,
    combatStyle,
}: EntityMarkersProps) {
    const onFloor = useMemo(
        () => entities.filter((e) => Math.floor(e.z / floorHeight) === floor),
        [entities, floorHeight, floor],
    );
    const pooled = usePersistentEntities(onFloor, ENTITY_POOL_CAP);
    const hidden = useMemo<L.PathOptions>(() => ({...style, opacity: 0, fillOpacity: 0}), [style]);
    const shown = useMemo<L.PathOptions>(() => ({opacity: 1, fillOpacity: 1, ...style}), [style]);
    const shownCombat = useMemo<L.PathOptions | undefined>(
        () => (combatStyle ? {opacity: 1, fillOpacity: 1, ...combatStyle} : undefined),
        [combatStyle],
    );
    return (
        <>
            {pooled.map(({e, present}) => (
                <CircleMarker
                    key={e.serverIndex}
                    center={tileCenter(e.x, e.z - floor * floorHeight, width)}
                    radius={radius}
                    pathOptions={present ? (e.inCombat && shownCombat ? shownCombat : shown) : hidden}
                    pane={pane}
                    interactive={false}
                />
            ))}
        </>
    );
});

interface ShopMarkersProps {
    shops: Shop[];
    selectedShop: string | null;
    width: number;
    floorHeight: number;
    floor: number;
}

const SHOP_STYLE: L.PathOptions = {
    color: "#3a2c00",
    weight: 1,
    fillColor: "#ffcc33",
    fillOpacity: 0.95,
};
const SHOP_STYLE_SELECTED: L.PathOptions = {
    color: "#fff",
    weight: 2,
    fillColor: "#ff8c00",
    fillOpacity: 1,
};

const ShopMarkers = memo(function ShopMarkers({shops, selectedShop, width, floorHeight, floor}: ShopMarkersProps) {
    const onFloor = useMemo(
        () => shops.filter((s) => Math.floor(s.z / floorHeight) === floor),
        [shops, floorHeight, floor],
    );
    return (
        <>
            {onFloor.map((s) => {
                const selected = s.id === selectedShop;
                return (
                    <CircleMarker
                        key={s.id}
                        center={tileCenter(s.x, s.z - floor * floorHeight, width)}
                        radius={selected ? 7 : 5}
                        pathOptions={selected ? SHOP_STYLE_SELECTED : SHOP_STYLE}
                        pane="shopsPane"
                        interactive={false}
                    />
                );
            })}
        </>
    );
});

function BotRow({bot}: {bot: BotLive}) {
    const script = bot.scriptClass ? bot.scriptClass.replace(/^.*\./, "") : null;
    const flags = [bot.inCombat ? "combat" : null, bot.sleeping ? "sleeping" : null].filter(Boolean);
    return (
        <div className="ti-bot-col">
            <div className="ti-bot">
                <span className={`bot-status-dot ${bot.status === "ONLINE" ? "on" : "off"}`} />
                <span className="ti-bot-name">{bot.username}</span>
                {bot.fatiguePercent != null && <span className="ti-dim">fat {Math.round(bot.fatiguePercent)}%</span>}
                {script && <span className="ti-dim">{script}</span>}
                {flags.length > 0 && <span className="ti-dim">{flags.join(" · ")}</span>}
            </div>
            {bot.description && <div className="ti-bot-desc">{bot.description}</div>}
        </div>
    );
}

interface TileInspectorProps {
    bots: BotLive[];
    npcs: MapEntity[];
    players: MapEntity[];
    objects: InspectorObject[];
    wallObjects: MapEntity[];
    shops: Shop[];
    danger: Map<string, number> | null;
    width: number;
    floorHeight: number;
    floor: number;
    selectedBot: string | null;
    selectedShop: string | null;
    onSelectBot: (username: string) => void;
    onSelectShop: (id: string) => void;
    selectionEnabled: boolean;
    onPickEntity?: (pick: PickedEntity) => void;
    onPickTile?: (pick: PickedEntity | null) => void;
    /**
     * With `onPickTile`, told what a click would pick where the pointer is and the tile under it (z absolute), when
     * either changes, with its page point; nulls off the map.
     */
    onHoverPick?: (
        pick: PickedEntity | null,
        at: {x: number; y: number} | null,
        tile: {x: number; z: number} | null,
    ) => void;
    onPressPick?: (pick: PickedEntity | null) => void;
    /** With `onPickTile`, what stands on tile x, z (absolute) that the live world does not carry; null for nothing. */
    staticPickAt?: (x: number, z: number) => PickedEntity | null;
    /** The scenery definitions, whose sizes make an object hit on any tile of its footprint. */
    objectDefs?: Map<number, ObjectDef>;
    /** The public's text: names alone, no ids or indices. */
    plain: boolean;
    /** The page's transport places, listed in a tile's hover under their public names; z absolute. */
    transportPlaces?: readonly TransportPlace[];
    onPickTransportPlace?: (place: TransportPlace) => void;
}

interface TilePin {
    x: number;
    zLocal: number;
    absZ: number;
    px: number;
    py: number;
    botNames: string[];
    npcs: MapEntity[];
    players: MapEntity[];
    objects: InspectorObject[];
    wallObjects: MapEntity[];
    shopIds: string[];
}

function TileInspector({
    plain,
    transportPlaces,
    onPickTransportPlace,
    bots,
    npcs,
    players,
    objects,
    wallObjects,
    shops,
    danger,
    width,
    floorHeight,
    floor,
    selectedBot,
    selectedShop,
    onSelectBot,
    onSelectShop,
    selectionEnabled,
    onPickEntity,
    onPickTile,
    onHoverPick,
    onPressPick,
    staticPickAt,
    objectDefs,
}: TileInspectorProps) {
    const map = useMap();
    // The tile under the pointer, and the pointer's point in the map (px, py) and in the page (cx, cy).
    const [hover, setHover] = useState<{
        x: number;
        zLocal: number;
        px: number;
        py: number;
        cx: number;
        cy: number;
    } | null>(null);
    const [pinned, setPinned] = useState<TilePin | null>(null);
    const [zoom, setZoom] = useState(map.getZoom());
    const cellTiles = clusterCellTiles(zoom);
    const [highlight, setHighlight] = useState<{
        latlng: L.LatLng;
        kind: "bot" | "npc" | "player" | "object" | "wall" | "shop";
        selected: boolean;
    } | null>(null);

    const botsByCell = useMemo(() => {
        const m = new Map<string, BotLive[]>();
        for (const b of bots) {
            const p = b.position;
            if (p?.floor !== floor) continue;
            const k = cellKey(p.x, p.z - p.floor * floorHeight, cellTiles);
            const arr = m.get(k);
            if (arr) arr.push(b);
            else m.set(k, [b]);
        }
        return m;
    }, [bots, floor, floorHeight, cellTiles]);

    const placesByCell = useMemo(() => {
        const m = new Map<string, TransportPlace[]>();
        for (const p of transportPlaces ?? []) {
            if (p.floor !== floor) continue;
            const k = cellKey(p.x, p.z - floor * floorHeight, cellTiles);
            const arr = m.get(k);
            if (arr) arr.push(p);
            else m.set(k, [p]);
        }
        return m;
    }, [transportPlaces, floor, floorHeight, cellTiles]);

    const npcsByCell = useMemo(
        () => entitiesByCell(npcs, floor, floorHeight, cellTiles),
        [npcs, floor, floorHeight, cellTiles],
    );
    const playersByCell = useMemo(
        () => entitiesByCell(players, floor, floorHeight, cellTiles),
        [players, floor, floorHeight, cellTiles],
    );
    // An object is in every cell its footprint reaches, so a hover or click on any of its tiles finds it.
    const footOf = useCallback(
        (o: MapEntity): Footprint => {
            const def = objectDefs?.get(o.id);
            return footprint(o.x, o.z, o.dir ?? 0, def?.w ?? 1, def?.h ?? 1);
        },
        [objectDefs],
    );
    const objectsByCell = useMemo(() => {
        const m = new Map<string, InspectorObject[]>();
        for (const o of objects) {
            if (Math.floor(o.z / floorHeight) !== floor) continue;
            const f = footOf(o);
            const keys = new Set<string>();
            for (let x = f.x0; x <= f.x1; x++) {
                for (let z = f.z0; z <= f.z1; z++) keys.add(cellKey(x, z - floor * floorHeight, cellTiles));
            }
            for (const k of keys) {
                const arr = m.get(k);
                if (arr) arr.push(o);
                else m.set(k, [o]);
            }
        }
        return m;
    }, [objects, floor, floorHeight, cellTiles, footOf]);
    const wallsByCell = useMemo(
        () => entitiesByCell(wallObjects, floor, floorHeight, cellTiles),
        [wallObjects, floor, floorHeight, cellTiles],
    );
    const shopsByCell = useMemo(() => {
        const m = new Map<string, Shop[]>();
        for (const s of shops) {
            if (Math.floor(s.z / floorHeight) !== floor) continue;
            const k = cellKey(s.x, s.z - floor * floorHeight, cellTiles);
            const arr = m.get(k);
            if (arr) arr.push(s);
            else m.set(k, [s]);
        }
        return m;
    }, [shops, floor, floorHeight, cellTiles]);
    // What a click on the tiles of cell `k`, at tile x, z (absolute), picks: a player, else an NPC, an object or a
    // boundary there, else what the host says stands on the tile.
    const pickAt = (k: string, x: number, z: number): PickedEntity | null => {
        const p = playersByCell.get(k)?.at(0);
        const n = npcsByCell.get(k)?.at(0);
        const o = objectsByCell.get(k)?.at(0);
        const w = wallsByCell.get(k)?.at(0);
        if (p) {
            return {
                kind: "player",
                name: p.name,
                npcId: null,
                serverIndex: p.serverIndex,
                inCombat: p.inCombat,
                appearance: p.appearance,
                skulled: p.skulled,
            };
        }
        if (n) return {kind: "npc", name: n.name, npcId: n.id, serverIndex: n.serverIndex, inCombat: n.inCombat};
        if (o) {
            return {
                kind: "object",
                name: o.name,
                npcId: o.id,
                inCombat: false,
                foot: footOf(o),
                dir: o.dir ?? 0,
                at: {x: o.x, z: o.z},
            };
        }
        if (w) {
            return {
                kind: "boundary",
                name: w.name,
                npcId: w.id,
                inCombat: false,
                dir: w.dir ?? 0,
                at: {x: w.x, z: w.z},
            };
        }
        return staticPickAt?.(x, z) ?? null;
    };
    // A press is told what it lands on at once, ahead of the click it may end as; Leaflet tells a click only on release.
    const pressRef = useRef<((e: PointerEvent) => void) | null>(null);
    useEffect(() => {
        pressRef.current =
            onPickTile && onPressPick && selectionEnabled
                ? (e) => {
                      if (e.button !== 0 || (e.target instanceof Element && e.target.closest(".leaflet-control"))) {
                          return;
                      }
                      const at = map.mouseEventToLatLng(e);
                      const x = Math.floor(width - at.lng);
                      const zLocal = Math.floor(at.lat);
                      onPressPick(pickAt(cellKey(x, zLocal, cellTiles), x, zLocal + floor * floorHeight));
                  }
                : null;
    });
    useEffect(() => {
        const el = map.getContainer();
        const down = (e: PointerEvent) => pressRef.current?.(e);
        el.addEventListener("pointerdown", down);
        return () => el.removeEventListener("pointerdown", down);
    }, [map]);

    useMapEvents({
        zoom: () => setZoom(map.getZoom()),
        zoomend: () => setZoom(map.getZoom()),
        mousemove: (e) => {
            setHover({
                x: Math.floor(width - e.latlng.lng),
                zLocal: Math.floor(e.latlng.lat),
                px: e.containerPoint.x,
                py: e.containerPoint.y,
                cx: e.originalEvent.clientX,
                cy: e.originalEvent.clientY,
            });
        },
        mouseout: () => setHover(null),
        click: (e) => {
            if (!selectionEnabled) return;
            const x = Math.floor(width - e.latlng.lng);
            const zLocal = Math.floor(e.latlng.lat);
            const k = cellKey(x, zLocal, cellTiles);
            const tileBots = botsByCell.get(k) ?? [];
            const tileNpcs = npcsByCell.get(k) ?? [];
            const tilePlayers = playersByCell.get(k) ?? [];
            const tileObjects = objectsByCell.get(k) ?? [];
            const tileWalls = wallsByCell.get(k) ?? [];
            const tileShops = shopsByCell.get(k) ?? [];
            if (onPickTile) {
                onPickTile(pickAt(k, x, zLocal + floor * floorHeight));
                return;
            }
            const actionable = tileBots.length + tileShops.length;
            const total = actionable + tileNpcs.length + tilePlayers.length + tileObjects.length + tileWalls.length;
            if (total === 0) {
                setPinned(null);
            } else if (total === 1 && actionable === 1) {
                if (tileBots.length === 1) onSelectBot(tileBots[0].username);
                else onSelectShop(tileShops[0].id);
                setPinned(null);
            } else {
                setPinned({
                    x,
                    zLocal,
                    absZ: floor * floorHeight + zLocal,
                    px: e.containerPoint.x,
                    py: e.containerPoint.y,
                    botNames: tileBots.map((b) => b.username),
                    npcs: tileNpcs,
                    players: tilePlayers,
                    objects: tileObjects,
                    wallObjects: tileWalls,
                    shopIds: tileShops.map((s) => s.id),
                });
            }
        },
    });

    const hoverK = hover && cellKey(hover.x, hover.zLocal, cellTiles);
    const hoverBots = (hoverK ? botsByCell.get(hoverK) : undefined) ?? [];
    const hoverPlaces = (hoverK ? placesByCell.get(hoverK) : undefined) ?? NO_PLACES;
    const hoverNpcs = (hoverK ? npcsByCell.get(hoverK) : undefined) ?? [];
    const hoverPlayers = (hoverK ? playersByCell.get(hoverK) : undefined) ?? [];
    const hoverObjects = (hoverK ? objectsByCell.get(hoverK) : undefined) ?? [];
    const hoverWalls = (hoverK ? wallsByCell.get(hoverK) : undefined) ?? [];
    const hoverShops = (hoverK ? shopsByCell.get(hoverK) : undefined) ?? [];
    const hoverDanger = (hover ? danger?.get(tileKey(hover.x, hover.zLocal)) : undefined) ?? 0;
    const hoverThings =
        hoverBots.length +
        hoverPlaces.length +
        hoverNpcs.length +
        hoverPlayers.length +
        hoverObjects.length +
        hoverWalls.length +
        hoverShops.length;
    const hoverPick =
        onPickTile && hover
            ? pickAt(cellKey(hover.x, hover.zLocal, cellTiles), hover.x, hover.zLocal + floor * floorHeight)
            : null;
    // With a host that picks what is on a tile, the pointer says so over a tile a click would pick something on.
    const hoverClickable = selectionEnabled && (onPickTile ? hoverPick != null : hoverThings > 0);
    const hoverTile = hover ? {x: hover.x, z: hover.zLocal + floor * floorHeight} : null;
    const hoverPickKey =
        (hoverPick
            ? `${hoverPick.kind}:${hoverPick.serverIndex ?? ""}:${hoverPick.at?.x ?? ""},${hoverPick.at?.z ?? ""}:${hoverPick.npcId ?? ""}`
            : "") + (hoverTile ? `|${hoverTile.x},${hoverTile.z}` : "");
    useEffect(() => {
        onHoverPick?.(hoverPick, hover ? {x: hover.cx, y: hover.cy} : null, hoverTile);
        // eslint-disable-next-line react-hooks/exhaustive-deps -- told when what is under the pointer changes, not as it moves
    }, [hoverPickKey, onHoverPick]);

    useEffect(() => {
        const el = map.getContainer();
        el.classList.toggle("tile-clickable", hoverClickable);
        return () => el.classList.remove("tile-clickable");
    }, [map, hoverClickable]);

    const dismiss = () => {
        setPinned(null);
        setHighlight(null);
    };
    const actBot = (username: string) => {
        onSelectBot(username);
        dismiss();
    };
    const actShop = (id: string) => {
        onSelectShop(id);
        dismiss();
    };
    const actEntity = (pick: PickedEntity) => {
        onPickEntity?.(pick);
        dismiss();
    };
    const ringBot = (b: BotLive) => {
        const p = b.position;
        if (!p) return;
        setHighlight({
            latlng: tileCenter(p.x, p.z - p.floor * floorHeight, width),
            kind: "bot",
            selected: b.username === selectedBot,
        });
    };
    const ringEntity = (e: MapEntity, kind: "npc" | "player" | "object" | "wall") =>
        setHighlight({
            latlng: tileCenter(e.x, e.z - floor * floorHeight, width),
            kind,
            selected: false,
        });
    const ringShop = (s: Shop) =>
        setHighlight({
            latlng: tileCenter(s.x, s.z - floor * floorHeight, width),
            kind: "shop",
            selected: s.id === selectedShop,
        });

    const tileMode = zoom >= BOT_TILE_MODE_MIN_ZOOM;
    const highlightNode =
        pinned &&
        highlight &&
        (() => {
            const base =
                highlight.kind === "shop"
                    ? highlight.selected
                        ? 7
                        : 5
                    : highlight.kind === "npc"
                      ? NPC_PIXEL_RADIUS
                      : highlight.kind === "player"
                        ? PLAYER_PIXEL_RADIUS
                        : highlight.kind === "object"
                          ? OBJECT_PIXEL_RADIUS
                          : highlight.kind === "wall"
                            ? WALL_OBJECT_PIXEL_RADIUS
                            : tileMode
                              ? tileRadiusPx(zoom, highlight.selected)
                              : highlight.selected
                                ? BOT_PIXEL_RADIUS_SELECTED
                                : BOT_PIXEL_RADIUS;
            return (
                <CircleMarker
                    center={highlight.latlng}
                    radius={base + 4}
                    pathOptions={HIGHLIGHT_STYLE}
                    interactive={false}
                />
            );
        })();

    let pinnedBots: BotLive[] = [];
    let pinnedNpcs: MapEntity[] = [];
    let pinnedPlayers: MapEntity[] = [];
    let pinnedObjects: MapEntity[] = [];
    let pinnedWalls: MapEntity[] = [];
    let pinnedShops: Shop[] = [];
    if (pinned) {
        const botByName = new Map(bots.map((b) => [b.username, b]));
        const npcByIndex = new Map(npcs.map((e) => [e.serverIndex, e]));
        const playerByIndex = new Map(players.map((e) => [e.serverIndex, e]));
        const objectByIndex = new Map(objects.map((e) => [e.serverIndex, e]));
        const wallByIndex = new Map(wallObjects.map((e) => [e.serverIndex, e]));
        const shopById = new Map(shops.map((s) => [s.id, s]));
        pinnedBots = pinned.botNames.map((u) => botByName.get(u)).filter((b): b is BotLive => b != null);
        pinnedNpcs = pinned.npcs.map((e) => npcByIndex.get(e.serverIndex) ?? e);
        pinnedPlayers = pinned.players.map((e) => playerByIndex.get(e.serverIndex) ?? e);
        pinnedObjects = pinned.objects.map((e) => objectByIndex.get(e.serverIndex) ?? e);
        pinnedWalls = pinned.wallObjects.map((e) => wallByIndex.get(e.serverIndex) ?? e);
        pinnedShops = pinned.shopIds.map((id) => shopById.get(id)).filter((s): s is Shop => s != null);
    }

    const pinnedNode =
        pinned &&
        createPortal(
            <TilePopup
                plain={plain}
                pinned
                x={pinned.x}
                absZ={pinned.absZ}
                floor={floor}
                danger={danger?.get(tileKey(pinned.x, pinned.zLocal)) ?? 0}
                bots={pinnedBots}
                npcs={pinnedNpcs}
                players={pinnedPlayers}
                objects={pinnedObjects}
                wallObjects={pinnedWalls}
                shops={pinnedShops}
                at={{x: pinned.px, y: pinned.py}}
                bounds={map.getContainer()}
                selectedBot={selectedBot}
                selectedShop={selectedShop}
                onPickBot={actBot}
                onPickShop={actShop}
                onClose={dismiss}
                onRingBot={ringBot}
                onRingEntity={ringEntity}
                onRingShop={ringShop}
                onRingEnd={() => setHighlight(null)}
                onPickEntity={onPickEntity ? actEntity : undefined}
            />,
            map.getContainer().parentElement ?? map.getContainer(),
        );

    const onPinnedTile = pinned !== null && hoverK !== null && hoverK === cellKey(pinned.x, pinned.zLocal, cellTiles);
    const hoverNode =
        hover &&
        !onPinnedTile &&
        (hoverThings > 0 || hoverDanger > 0) &&
        createPortal(
            <TilePopup
                plain={plain}
                pinned={false}
                x={hover.x}
                absZ={floor * floorHeight + hover.zLocal}
                floor={floor}
                danger={hoverDanger}
                bots={hoverBots}
                places={hoverPlaces}
                onPickPlace={onPickTransportPlace}
                npcs={hoverNpcs}
                players={hoverPlayers}
                objects={hoverObjects}
                wallObjects={hoverWalls}
                shops={hoverShops}
                at={{x: hover.px, y: hover.py}}
                bounds={map.getContainer()}
                selectedBot={selectedBot}
                selectedShop={selectedShop}
                onPickBot={actBot}
                onPickShop={actShop}
                onClose={() => setPinned(null)}
                hint={selectionEnabled && hoverThings > 1}
                onPickEntity={onPickEntity ? actEntity : undefined}
            />,
            map.getContainer(),
        );

    return (
        <>
            {highlightNode}
            {hoverNode}
            {pinnedNode}
        </>
    );
}

/** Where a transport lands, as "(x, z) fN" with z absolute. */
export function transportDest(p: {dx: number; dz: number; dfloor: number}, floorHeight: number): string {
    return `(${p.dx}, ${p.dz + p.dfloor * floorHeight}) f${p.dfloor}`;
}

interface TilePopupProps {
    /** The public's text: names alone, no ids or indices; transports only as `places`, by their public names. */
    plain: boolean;
    /** The page's transport places on the tile. */
    places?: readonly TransportPlace[];
    onPickPlace?: (place: TransportPlace) => void;
    pinned: boolean;
    x: number;
    absZ: number;
    floor: number;
    danger?: number;
    bots: BotLive[];
    npcs: MapEntity[];
    players: MapEntity[];
    objects: InspectorObject[];
    wallObjects: MapEntity[];
    shops: Shop[];
    /** Where it opens from, in CSS pixels from the top left of `bounds`, the map it stays inside. */
    at: {x: number; y: number};
    bounds: HTMLElement;
    selectedBot: string | null;
    selectedShop: string | null;
    onPickBot: (username: string) => void;
    onPickShop: (id: string) => void;
    onClose: () => void;
    onRingBot?: (b: BotLive) => void;
    onRingEntity?: (e: MapEntity, kind: "npc" | "player" | "object" | "wall") => void;
    onRingShop?: (s: Shop) => void;
    onRingEnd?: () => void;
    hint?: boolean;
    onPickEntity?: (pick: PickedEntity) => void;
}

// Below and right of the pointer, else whichever corner of it the map has room for.
const TILE_POPUP_MIDDLEWARE = (boundary: HTMLElement) => [
    offset({mainAxis: 14, crossAxis: 14}),
    flip({boundary, crossAxis: true, fallbackPlacements: ["bottom-end", "top-start", "top-end"], padding: 4}),
    shift({boundary, padding: 4}),
];

function TilePopup({
    plain,
    places = NO_PLACES,
    onPickPlace,
    pinned,
    x,
    absZ,
    floor,
    danger,
    bots,
    npcs,
    players,
    objects,
    wallObjects,
    shops,
    at,
    bounds,
    selectedBot,
    selectedShop,
    onPickBot,
    onPickShop,
    onClose,
    onRingBot,
    onRingEntity,
    onRingShop,
    onRingEnd,
    hint,
    onPickEntity,
}: TilePopupProps) {
    useBotInterest(
        bots.map((b) => b.username),
        "watched",
    );
    const [floating, setFloating] = useState<HTMLElement | null>(null);
    const {refs, floatingStyles} = useFloating({
        placement: "bottom-start",
        middleware: TILE_POPUP_MIDDLEWARE(bounds),
        elements: {floating},
        whileElementsMounted: autoUpdate,
    });
    useLayoutEffect(() => {
        refs.setPositionReference({
            getBoundingClientRect: () => {
                const box = bounds.getBoundingClientRect();
                return new DOMRect(box.left + at.x, box.top + at.y, 0, 0);
            },
            contextElement: bounds,
        });
    }, [refs, bounds, at.x, at.y]);
    return (
        <div
            ref={setFloating}
            className={"tile-inspector" + (pinned ? " tile-inspector-pinned" : "")}
            style={floatingStyles}
        >
            <div className="ti-coords">
                <span>
                    ({x}, {absZ}) · floor {floor}
                </span>
                <button aria-label="close" type="button" className="ti-close" onClick={onClose}>
                    ×
                </button>
            </div>
            {danger != null && danger > 0 && <div className="ti-danger">danger {danger}</div>}
            {bots.length > 0 && (
                <div className="ti-section">
                    <div className="ti-head">bots ({bots.length})</div>
                    {bots.map((b) => (
                        <button
                            type="button"
                            key={b.username}
                            className={"ti-pick" + (b.username === selectedBot ? " ti-pick-current" : "")}
                            onClick={() => onPickBot(b.username)}
                            onMouseEnter={() => onRingBot?.(b)}
                            onMouseLeave={() => onRingEnd?.()}
                        >
                            <BotRow bot={b} />
                        </button>
                    ))}
                </div>
            )}
            {shops.length > 0 && (
                <div className="ti-section">
                    <div className="ti-head">shops ({shops.length})</div>
                    {shops.map((s) => (
                        <button
                            type="button"
                            key={s.id}
                            className={"ti-pick ti-shop" + (s.id === selectedShop ? " ti-pick-current" : "")}
                            onClick={() => onPickShop(s.id)}
                            onMouseEnter={() => onRingShop?.(s)}
                            onMouseLeave={() => onRingEnd?.()}
                        >
                            <span className="ti-shop-name">{s.name}</span>
                            {s.general && <span className="ti-dim">general store</span>}
                            {s.gated && <span className="ti-req">gated</span>}
                        </button>
                    ))}
                </div>
            )}
            {places.length > 0 && (
                <div className="ti-section">
                    <div className="ti-head">transports ({places.length})</div>
                    {places.map((p) => (
                        <button
                            type="button"
                            key={p.key}
                            className="ti-pick ti-transport"
                            onClick={() => onPickPlace?.(p)}
                        >
                            <span className="ti-transport-name">{transportHoverText(p)}</span>
                            <span className="ti-dim">{TRANSPORT_WORD[p.kind]}</span>
                        </button>
                    ))}
                </div>
            )}
            {npcs.length > 0 && (
                <div className="ti-section">
                    <div className="ti-head">npcs ({npcs.length})</div>
                    {npcs.map((n) => (
                        <button
                            type="button"
                            key={n.serverIndex}
                            className="ti-pick ti-entity ti-entity-npc"
                            onClick={() =>
                                onPickEntity?.({
                                    kind: "npc",
                                    name: n.name,
                                    npcId: n.id,
                                    serverIndex: n.serverIndex,
                                    inCombat: n.inCombat,
                                })
                            }
                            onMouseEnter={() => onRingEntity?.(n, "npc")}
                            onMouseLeave={() => onRingEnd?.()}
                        >
                            <TileThingLine kind="npc" thing={n} plain={plain} />
                        </button>
                    ))}
                </div>
            )}
            {players.length > 0 && (
                <div className="ti-section">
                    <div className="ti-head">other players ({players.length})</div>
                    {players.map((p) => (
                        <button
                            type="button"
                            key={p.serverIndex}
                            className="ti-pick ti-entity ti-entity-player"
                            onClick={() =>
                                onPickEntity?.({
                                    kind: "player",
                                    name: p.name,
                                    npcId: null,
                                    inCombat: p.inCombat,
                                    appearance: p.appearance,
                                    skulled: p.skulled,
                                })
                            }
                            onMouseEnter={() => onRingEntity?.(p, "player")}
                            onMouseLeave={() => onRingEnd?.()}
                        >
                            <TileThingLine kind="player" thing={p} plain={plain} />
                            {p.skulled && <span className="ti-req">skulled</span>}
                        </button>
                    ))}
                </div>
            )}
            {objects.length > 0 && (
                <div className="ti-section">
                    <div className="ti-head">objects ({objects.length})</div>
                    {objects.map((o) => (
                        <div
                            key={o.serverIndex}
                            className="ti-pick ti-entity ti-entity-object"
                            onMouseEnter={() => onRingEntity?.(o, "object")}
                            onMouseLeave={() => onRingEnd?.()}
                        >
                            <TileThingLine kind="object" thing={o} plain={plain} />
                            {o.respawnName && (
                                <span className="ti-respawn">
                                    → {o.respawnName}
                                    {formatRespawnEta(o.respawnTicks)}
                                </span>
                            )}
                        </div>
                    ))}
                </div>
            )}
            {wallObjects.length > 0 && (
                <div className="ti-section">
                    <div className="ti-head">walls ({wallObjects.length})</div>
                    {wallObjects.map((w) => (
                        <div
                            key={w.serverIndex}
                            className="ti-pick ti-entity ti-entity-wall"
                            onMouseEnter={() => onRingEntity?.(w, "wall")}
                            onMouseLeave={() => onRingEnd?.()}
                        >
                            <TileThingLine kind="wall" thing={w} plain={plain} />
                        </div>
                    ))}
                </div>
            )}
            {hint && <div className="ti-hint">click to pin · pick one</div>}
        </div>
    );
}

function TileThingLine({
    kind,
    thing,
    plain,
}: {
    kind: TileThing;
    thing: {name?: string | null; id: number; serverIndex: number; inCombat?: boolean};
    plain: boolean;
}) {
    const t = tileThingText(kind, thing, plain);
    return (
        <>
            <span className="ti-entity-name">{t.name}</span>
            {t.note && <span className="ti-dim">{t.note}</span>}
        </>
    );
}

interface HoverProbeProps {
    onHover: (latlng: L.LatLng | null) => void;
}

function HoverProbe({onHover}: HoverProbeProps) {
    useMapEvents({
        mousemove: (e) => onHover(e.latlng),
        mouseout: () => onHover(null),
    });
    return null;
}

export interface SelectedRow {
    layer: string;
    name: string;
    id: number | null;
    serverIndex: number | null;
    x: number;
    z: number;
    extra: string;
}

/** Draws above everything but the badges: what a selection or a search picks out. */
export const SELECTION_MASK_RENDERER = L.svg({pane: "selectionMaskPane", padding: 0.5});

export const SELECTION_HOVER_RING: L.PathOptions = {
    color: "#ffffff",
    weight: 3,
    opacity: 1,
    fill: false,
    interactive: false,
    renderer: SELECTION_MASK_RENDERER,
};

interface SelectionPanelProps {
    rows: SelectedRow[];
    floor: number;
    /** Shown above the rows. */
    head?: ReactNode;
    offFloor?: boolean;
    onFocus: (row: SelectedRow) => void;
    onHoverRow: (row: SelectedRow | null) => void;
    onClose: () => void;
    title?: string;
    foot?: string;
    windowId?: string;
    anchor?: WindowAnchor;
}

/** A list of things on the map, filtered by layer and searched by exact name, id or index; a click focuses one. */
export function SelectionPanel({
    rows,
    floor,
    head,
    offFloor = false,
    onFocus,
    onHoverRow,
    onClose,
    title = "selection",
    foot,
    windowId = "selection",
    anchor = TOP_RIGHT,
}: SelectionPanelProps) {
    const [q, setQ] = useState("");
    const [layerFilter, setLayerFilter] = useState<string | null>(null);

    const layerCounts = useMemo(() => {
        const m = new Map<string, number>();
        for (const r of rows) m.set(r.layer, (m.get(r.layer) ?? 0) + 1);
        return [...m.entries()];
    }, [rows]);

    const filtered = useMemo(() => {
        const needle = q.trim().toLowerCase();
        return rows.filter(
            (r) =>
                (layerFilter == null || r.layer === layerFilter) &&
                (needle === "" ||
                    r.name.toLowerCase() === needle ||
                    (r.id != null && String(r.id) === needle) ||
                    (r.serverIndex != null && String(r.serverIndex) === needle)),
        );
    }, [rows, q, layerFilter]);

    const copy = (button: HTMLElement) => {
        const header = ["name", "x", "z", "serverIndex", "id", "layer", "info"].join("\t");
        const body = filtered
            .map((r) => [r.name, r.x, r.z, r.serverIndex ?? "", r.id ?? "", r.layer, r.extra].join("\t"))
            .join("\n");
        const text = `${header}\n${body}`;
        copyWithFlash(text, button);
    };

    const showLayer = layerCounts.length > 1 && layerFilter == null;

    return (
        <FloatingWindow
            id={windowId}
            title={`${title} · ${rows.length}`}
            className="area-panel"
            resizable
            anchor={anchor}
            onClose={onClose}
        >
            {head}
            <div className="area-panel-chips">
                <button
                    type="button"
                    className={"area-chip" + (layerFilter == null ? " active" : "")}
                    onClick={() => setLayerFilter(null)}
                >
                    all ({rows.length})
                </button>
                {layerCounts.map(([layer, n]) => (
                    <button
                        type="button"
                        key={layer}
                        className={"area-chip" + (layerFilter === layer ? " active" : "")}
                        onClick={() => setLayerFilter(layer === layerFilter ? null : layer)}
                    >
                        {layer} ({n})
                    </button>
                ))}
            </div>
            <div className="area-panel-controls">
                <ClearableInput
                    className="area-panel-search"
                    type="search"
                    placeholder="exact name / id / index…"
                    value={q}
                    onChange={(e) => setQ(e.target.value)}
                    autoFocus
                />
                <button
                    type="button"
                    className="area-copy"
                    onClick={(e) => copy(e.currentTarget)}
                    disabled={filtered.length === 0}
                >
                    {`copy ${filtered.length}`}
                </button>
            </div>
            <div className="area-table-wrap">
                {filtered.length === 0 ? (
                    <div className="hint">{rows.length === 0 ? "nothing in the selection" : "no matches"}</div>
                ) : (
                    <table className="area-table">
                        <thead>
                            <tr>
                                <th>name</th>
                                <th>x</th>
                                <th>z</th>
                                <th>idx</th>
                                <th>id</th>
                                {showLayer && <th>layer</th>}
                            </tr>
                        </thead>
                        <tbody>
                            {filtered.map((r, i) => (
                                <Tooltip key={i} content={r.extra || undefined}>
                                    <tr
                                        className="area-row"
                                        onClick={() => onFocus(r)}
                                        onMouseEnter={() => onHoverRow(r)}
                                        onMouseLeave={() => onHoverRow(null)}
                                    >
                                        <td className="area-name">{r.name}</td>
                                        <td>{r.x}</td>
                                        <td>{r.z}</td>
                                        <td>{r.serverIndex ?? ""}</td>
                                        <td>{r.id ?? ""}</td>
                                        {showLayer && <td className="area-dim">{r.layer}</td>}
                                    </tr>
                                </Tooltip>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
            <div className="area-panel-foot">
                floor {floor} · z is absolute
                {offFloor ? " · not on this floor" : foot ? ` · ${foot}` : ""}
            </div>
        </FloatingWindow>
    );
}

const TOP_RIGHT: WindowAnchor = {top: 8, right: 8};

interface CoordReadoutProps {
    hover: L.LatLng | null;
    width: number;
    floorHeight: number;
    floor: number;
}

/** The tile under the cursor: x and absolute z, the floor, and z within the floor. */
export function CoordReadout({hover, width, floorHeight, floor}: CoordReadoutProps) {
    if (!hover) {
        return <div className="coord-readout">—</div>;
    }
    const x = Math.floor(width - hover.lng);
    const z = Math.floor(hover.lat);
    const absZ = floor * floorHeight + z;

    return (
        <div className="coord-readout">
            ({x}, {absZ}) floor {floor} · local z={z}
        </div>
    );
}

import {
    type CSSProperties,
    type ReactNode,
    type RefObject,
    useCallback,
    useEffect,
    useEffectEvent,
    useLayoutEffect,
    useMemo,
    useRef,
    useState,
    useSyncExternalStore,
} from "react";
import L from "leaflet";
import {
    ClearableInput,
    copyWithFlash,
    preloadItemAtlas,
    preloadPlayerPortraits,
    fetchDoorData,
    fetchNpcDefs,
    fetchNpcSpawns,
    fetchScenery,
    floorIndexForKey,
    Icon,
    NO_MARKS,
    type NpcDefInfo,
    type NpcSpawnInfo,
    overlay,
    type PickedEntity,
    footprint,
    ownerKeyOf,
    playerEntries,
    type SearchEntry,
    type SearchMarks,
    SearchBox,
    searchOverlay,
    selectionOverlay,
    type Footprint,
    setAssetRoot,
    type SharedCamera,
    TeleportBubbles,
    teleportBubblesOverlay,
    WorldProjectiles,
    type ViewLoading,
    type HiddenTiles,
    inHiddenTiles,
    wildernessBlankOverlay,
    World3DView,
    type World3DHandle,
    usePageLock,
    nameGroundItems,
    focusKey,
    followTarget,
    sameSelected,
    stillTile,
    npcEntries,
    npcFocus,
    readFocus,
    resolveNpc,
    type Observer,
    type Selection,
    type TileMenu,
    selectionOf,
    spawnsByIndex,
    writeFocus,
    portrait,
    CameraRail,
    useLayoutClass,
    cameraFromUrl,
    clearCamera,
    landCamera,
    sameCamera,
    writeCamera,
    FLOOR_NAME,
    floorStep,
    ViewToggle,
    BottomSheet,
    Panel,
    type PickedRoute,
    Switches,
    type SwitchRow,
    type TransportLayer2D,
    useObjectDefs,
    useTransportDoors,
    useTransports,
} from "@rsc-map-renderer/world3d";
import {
    ActionBubbles2D,
    errorMessage,
    fetchFloorGeoJson,
    fetchFloors,
    fetchItemDefs,
    type FloorsResponse,
    type FloorSurface,
    FLUSH_URL_EVENT,
    getItemDefsFull,
    type Glide,
    Inspector,
    type ItemDefs,
    type MapEntity,
    type MapLayers,
    noop,
    type NpcSpawnProperties,
    playerRadiusPx,
    reloadPage,
    SearchMarks2D,
    SelectionRing2D,
    SightLines,
    TeleportBubbles2D,
    Projectiles2D,
    Toasts,
    Transports2D,
    useFloorController,
    useLiveStream,
    useToasts,
    ViewBoundary,
    WildernessFog,
    WildernessLabel,
    WildernessLevels,
    type WireBubble,
    type WireProjectile,
    type WireChat,
    type WireMemory,
    type WireTickTime,
    WorldMap,
    type WorldPools,
    type LiveTransport,
} from "@rsc-map-renderer/livemap";
import {type OwnCharacter, ownCharactersOf} from "./ownCharacters";
import {itemLookup} from "./own/client";
import {OwnStreams} from "./own/streams";
import {StockGuiFor, type StockSubject} from "./stock/StockGuiFor";
import {PLAY_PARAM, usePlay} from "./play/usePlay";
import {useWalkTo, useWalkToRoutes, WalkToBar, WalkToRoute2D, type WalkToRoutes} from "./play/WalkToUi";
import {useOwnOffline} from "./play/ownOffline";
import {readStockScale, STOCK_SCALES, type StockScale, writeStockScale} from "./stock/scale";
import {
    BakedPlaces,
    chatBoxLines,
    distinctBubbles,
    drawnBubbles,
    drawnShots,
    type DrawnView,
    drawnWorld,
    interestSlots,
    interestWanted,
    ownCandidatesOf,
} from "./ownWorld";
import {type Realm, realmOf} from "./realms";
import {type GameTile, gameTile, gameTileText} from "./gameTile";
import {readThing, writeThing} from "./thingParam";
import {TickGraph} from "./TickGraph";
import {Recenter} from "./Recenter";
import {DEFAULT_TICK_MS, TickTimes} from "./tickTimes";
import {FogTuner, fogTunerWanted} from "./FogTuner";
import {ChatFeed} from "./chatFeed";
import {PlayerList} from "./PlayerList";
import {WorldChat} from "./WorldChat";
import {sceneryAt} from "./stock/camera";
import type {CameraMove} from "./stock/keys";
import {MapWorlds} from "./MapWorlds";
import {worldRows} from "./worldRows";
import {loginFromSession} from "./loginState";
import {type Holdings, type StaffStatus, type WorldChatFrame, type WorldInfo} from "./worldApi";
import {selectedPlayerKey} from "./audience";
import {type HoldingsOf, holdingsSource, putHoldings, resetHoldings, wantHoldings} from "./holdings";
import {WORLDS_EVERY_MS, fetchWorlds} from "../home/api";
import {useSite} from "../home/boot";
import {FULL} from "../home/content";
import {FLOOR_KEYS} from "../home/logic";
import {PageIcon} from "../home/icons";
import {usePoll} from "../home/useData";
import {loginHref, SiteBrand, SiteNav, SiteTabBar, UserLink} from "../home/SiteBar";
import {Sk} from "../home/Skeleton";

type View = "world" | "map";

/** Runs `f` once the next frame is painted. */
function afterPaint(f: () => void): void {
    requestAnimationFrame(() => setTimeout(f, 0));
}

// The chat lines a page keeps: some seconds' worth where a world says hundreds a second.
const CHAT_CAP = 5000;
const NO_BOTS: never[] = [];
/** How often the URL is brought in step with the camera and the page's choices. */
const URL_EVERY_MS = 500;
/** After this long building the 3D view's first frame unseen, the loader card shows. */
const LOADER_AFTER_MS = 400;
/** The view's height in tiles a search hit or a player is shown at, when the view is further out. */
const CLOSE_UP_TILES = 60;
const FLOOR_HEIGHT = 944;
/** The world's width in tiles, as every realm's map has it. */
const WORLD_WIDTH = 1008;

interface Layers extends MapLayers {
    wilderness: boolean;
}

interface ViewOptions {
    roofs: boolean;
    tags: boolean;
    below: boolean;
    /** The followed player's name tag in the site's accent, always shown. */
    mark: boolean;
}

const DEFAULT_LAYERS: Layers = {
    terrain: true,
    walls: true,
    blocked: true,
    doors: true,
    transports: false,
    bots: false,
    npcs: true,
    npcSpawns: false,
    npcWanderZones: false,
    dangerZones: false,
    players: true,
    wilderness: true,
    shops: false,
    objects: false,
    wallObjects: false,
    scenerySprites: false,
};

const VIEW_ROWS: SwitchRow<keyof ViewOptions>[] = [
    {key: "roofs", label: "Roofs"},
    {key: "tags", label: "Name tags"},
    {key: "below", label: "Floors below"},
    {key: "mark", label: "Mark followed"},
];
const MAP_ROWS: SwitchRow<keyof Layers>[] = [
    {key: "players", label: "Players"},
    {key: "npcs", label: "NPCs"},
    {key: "transports", label: "Transports"},
];
const MAP_ROWS_2D: SwitchRow<keyof Layers>[] = [{key: "npcWanderZones", label: "NPC wander zones", swatch: "#7ee3ff"}];
const TERRAIN_ROWS: SwitchRow<keyof Layers>[] = [
    {key: "terrain", label: "Terrain"},
    {key: "walls", label: "Walls"},
    {key: "blocked", label: "Blocked tiles"},
    {key: "doors", label: "Doors"},
];

/** A marked player's tag: the site's accent behind it, bold, shown at any distance. */
const MARKED = {tagColor: 0xe9b949, tagAlways: true, tagStrong: true} as const;

/** The 2D map's camera for the minimap: north up. */
const NORTH_UP = {current: null};
/** C_LAST_ZOOM's default, which F3 puts the zoom back to (keys.ts). */
const CLIENT_ZOOM = 75;
/** ORSCharacterDirection's rotations (orsc/enumerations/ORSCharacterDirection.java:4-13), by the direction sent. */
const DIRECTION_ROTATIONS = [128, 96, 64, 32, 0, 224, 192, 160, 128, 0];
const EMPTY_WORLD: WorldPools = {npcs: [], players: [], objects: [], wallObjects: [], groundItems: []};
// The INTEREST's reach past the camera's height, tiles; how often it is looked at again, and how long a stream that
// failed to read is left out of it, ms.
const OWN_NEAR_TILES = 32;
const OWN_ASK_MS = 1_000;
const OWN_RESEED_MS = 2_000;
// A floor's rows: a tile's z less its floor's.
const FLOOR_ROWS = 944;
const NO_PLAYERS: WorldPools["players"] = [];
const BY_NAME = new Intl.Collator();
const NO_SPAWNS: NpcSpawnInfo[] = [];
// Every tile of every floor: what the public's views leave out while the drawn tiles are unknown.
const EVERY_TILE: HiddenTiles = {x0: -Infinity, x1: Infinity, z0: -Infinity, z1: Infinity};
const NO_ENTRIES: SearchEntry[] = [];

/** The selection the address names: an NPC by `npc=<index>`, else a player by its public id, `pl=<id>`. */
function initialSelection(q: URLSearchParams): Selection | null {
    const f = readFocus(q);
    if (f) return {npc: f};
    const pl = q.get(PLAYER_PARAM);
    if (pl != null && /^\d+$/.test(pl)) {
        return {thing: {kind: "player", name: null, npcId: null, serverIndex: Number(pl), inCombat: false}};
    }
    const thing = readThing(q);
    return thing ? {thing} : null;
}

/**
 * The player the URL names by name (`player=`), lower-cased, and as written; whether it asks to follow it; and, with
 * `offline=1`, the tile (`x`, `z` absolute) it was last at, where the embedded map draws its ghost, with the look
 * (`look`, the world feed's appearance token) it is drawn with where the URL gives one.
 */
function namedPlayer(q: URLSearchParams): {
    name: string;
    label: string;
    follow: boolean;
    offlineAt: {x: number; z: number; appearance: string | null} | null;
} | null {
    const name = q.get(PLAYER_NAME_PARAM);
    if (!name) return null;
    const x = Number(q.get("x"));
    const z = Number(q.get("z"));
    const offline =
        q.get(OFFLINE_PARAM) === "1" && q.has("x") && q.has("z") && Number.isInteger(x) && Number.isInteger(z);
    const look = q.get(LOOK_PARAM);
    return {
        name: name.toLowerCase(),
        label: name,
        follow: q.get(FOLLOW_PARAM) === "1",
        offlineAt: offline ? {x, z, appearance: look != null && LOOK_TOKEN.test(look) ? look : null} : null,
    };
}

// The room between the chat box or the tick graph and the panels above them, px.
const BOTTOM_MARGIN = 8;

/**
 * The URL's parameters for a player selected, by its public id (a still thing's is {@link THING_PARAM}), and for
 * following what is selected.
 */
const PLAYER_PARAM = "pl";
const FOLLOW_PARAM = "follow";
/** A player named by its name, for staff, who see names: picked, and followed with `follow`, once its world shows it. */
const PLAYER_NAME_PARAM = "player";
/** The named player is offline: the embedded map holds on its ghost at the address's tile until its world shows it. */
const OFFLINE_PARAM = "offline";
/** The offline named player's look, its ghost's: the world feed's appearance token. */
const LOOK_PARAM = "look";
/** An appearance token: twelve sprites, or none, then the four colours. */
const LOOK_TOKEN = /^(\d+(,\d+){11})?\|\d+(,\d+){3}$/;

function initialView(q: URLSearchParams): View {
    return q.get("tab") === "map" ? "map" : "world";
}

function initialWorld(q: URLSearchParams): number | null {
    const w = Number(q.get("world"));
    return Number.isInteger(w) && w > 0 ? w : null;
}

function initialViewOptions(q: URLSearchParams): ViewOptions {
    return {
        roofs: q.get("roofs") === "1",
        tags: q.get("tags") !== "0",
        below: q.get("below") === "1",
        mark: q.get("mark") === "1",
    };
}

const typing = (e: KeyboardEvent) => {
    const t = e.target as HTMLElement | null;
    return (
        t != null &&
        (t.isContentEditable || t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT")
    );
};

type StartPanel = "worlds" | "search" | null;
type EndPanel = "layers" | "players" | null;

declare global {
    interface Window {
        __mapTileMenu?: TileMenu | null;
        __mapTilePoint?: ((x: number, z: number) => [number, number]) | null;
    }
}

const LOGGED_OUT: StaffStatus = {authed: false, username: null};

/**
 * The world map of fastrsc's realms: anyone sees the public map, every world's players without their names, its NPCs
 * and ground items outside the blanked wilderness; staff who log in see everything, with each world's chat. A world of
 * another realm switches the page to that realm's map in place. One overlay over both views holds every control.
 *
 * It fills the `/map` page, its address the page's URL, which it keeps in step; `embedded`, it is the view alone inside
 * another page (the staff character page), filling the box it is put in, its address what that page gives, the page's
 * URL and keys left alone. Its feed comes through `transport`, the login it is served as is `session`.
 */
export default function App({
    realms: initialRealms,
    initialRealm,
    initialStaff = LOGGED_OUT,
    transport,
    session,
    address,
    camera,
    embedded = false,
    onTeleport,
    ghost = null,
}: {
    realms: readonly Realm[];
    initialRealm: Realm;
    /** Who the page opened logged in as; asked before it, so its first frame lays out what they see. */
    initialStaff?: StaffStatus;
    transport: LiveTransport;
    /** The login the page is served as (`pageState.ts`), null while unknown. */
    session: StaffStatus | null;
    /** What the map opens on: the world, view, floor, selection and named player, as `/map`'s query names them. */
    address: URLSearchParams;
    /** The camera it opens on; absent, the address's. */
    camera?: SharedCamera | null;
    embedded?: boolean;
    /** Offered on a ground tile's menu to staff, as "Teleport player", when given: the page may move the character. */
    onTeleport?: ((to: GameTile) => void) | null;
    /**
     * Embedded, the offline named player's tile (`z` absolute) and look as the page holds them now, after the address's:
     * a save read again (an edit) moves its ghost there.
     */
    ghost?: {x: number; z: number; look: string | null} | null;
}) {
    const pageLock = usePageLock();
    // The root: the page's zoom locked to it on the `/map` page; embedded, where its keys are heard.
    const [root, setRoot] = useState<HTMLDivElement | null>(null);
    const rootRef = useCallback(
        (el: HTMLDivElement | null) => {
            setRoot(el);
            if (!embedded) pageLock(el);
        },
        [embedded, pageLock],
    );
    // Who the page shows logged in: the login the page is served as, once known.
    const [staffStatus, setStaffStatus] = useState<StaffStatus>(initialStaff);
    const [sessionSeen, setSessionSeen] = useState<unknown>(null);
    if (session != null && session !== sessionSeen) {
        setSessionSeen(session);
        setStaffStatus((prev) => loginFromSession(prev, session));
    }
    // The session logged in, staff's or an owner's of characters.
    const staff = staffStatus.authed ? staffStatus : null;
    const isStaff = staff != null && staff.staff !== false;
    const [fogTuneClosed, setFogTuneClosed] = useState(false);
    const fogTuneShown = !fogTuneClosed && fogTunerWanted(isStaff);
    // Staff see through the fog, but over it while they tune it.
    const fogShown = !isStaff || fogTuneShown;
    const ownNames = useMemo(() => new Set((staff?.characters ?? []).map((n) => n.toLowerCase())), [staff?.characters]);
    // The login's characters online in the world watched, as its `own` event names them: an owner's page alone.
    const [ownOnline, setOwnOnline] = useState<readonly OwnCharacter[]>([]);
    // The streams of the characters the page asked for (§7.5), by INTEREST slot: what each one's game client holds.
    const ownStreams = useMemo(() => new OwnStreams(), []);
    const [ownLanded, setOwnLanded] = useState(0);
    // By slot, when a stream last failed to read: its name is left out of the INTEREST a while, so it is seeded anew.
    const ownBrokenRef = useRef(new Map<number, number>());
    const liveTickRef = useRef<number | null>(null);
    // The public world as it last landed, and the realm's NPCs' names: what a stream's projectiles and lines are keyed and
    // named by as they land.
    const liveWorldRef = useRef<WorldPools>(EMPTY_WORLD);
    const npcNameRef = useRef<(id: number) => string | null>(() => null);
    // Staff hear every world's chat, marked where none of their characters heard a line; an owner the lines that reach
    // its characters.
    const chatShown = staff != null;
    const {layout, hover} = useLayoutClass();
    const [bottomBar, setBottomBar] = useState<HTMLDivElement | null>(null);
    const narrow = layout === "narrow";
    const site = useSite();
    const {toasts, show: toast, dismiss} = useToasts();

    const [realms] = useState(initialRealms);
    const [realm, setRealm] = useState(() => {
        setAssetRoot(initialRealm.root, true);
        return initialRealm;
    });
    // Every asset the page shows is the realm's: naming another root forgets what was fetched of the one before.
    const showRealm = useCallback((r: Realm) => {
        setAssetRoot(r.root, true);
        setRealm(r);
    }, []);

    const [view, setView] = useState<View>(() => initialView(address));
    // A 3D view that failed (no WebGL 2) leaves the 2D map, as for a realm with no 3D bake.
    const [failed3d, setFailed3d] = useState(false);
    const has3d = realm.baked && !failed3d;
    const shownView: View = has3d ? view : "map";
    const surface: FloorSurface = shownView === "map" ? "map" : "world";
    const floorCtl = useFloorController(surface, floorIndexForKey(address.get("floor")));
    const floor = floorCtl.floor;
    const [layers, setLayers] = useState<Layers>(DEFAULT_LAYERS);
    // The NPCs' layer draws the spawn layer with it; the wilderness's levels are drawn for everyone, over its fog.
    const shownLayers = useMemo(() => ({...layers, npcSpawns: layers.npcs, wilderness: true}), [layers]);
    const [viewOptions, setViewOptions] = useState<ViewOptions>(() => initialViewOptions(address));

    // The camera both views share, and keep through a switch of view, world or realm.
    const [urlCamera] = useState(() => (camera !== undefined ? camera : cameraFromUrl()));
    const sharedViewRef = useRef<SharedCamera | null>(urlCamera);
    // The camera the page opened on, or the compass's, while the viewer has not moved it: a switch of view reopens it.
    const fittedRef = useRef<SharedCamera | null>(null);
    const [cameraReady, setCameraReady] = useState(urlCamera != null);
    const stageRef = useRef<HTMLDivElement>(null);
    // The page's bars are its region grid's, beside the stage.
    const fitTo = useCallback(
        (v: View) =>
            landCamera(v, stageRef.current, stageRef.current?.parentElement ?? null, WORLD_WIDTH).then((cam) => {
                sharedViewRef.current = cam;
                fittedRef.current = cam;
            }),
        [],
    );
    // Once, for the view the page opens on.
    const fitOpening = useEffectEvent((alive: () => boolean) => {
        if (cameraReady) return;
        fitTo(shownView).then(
            () => alive() && setCameraReady(true),
            () => alive() && setCameraReady(true),
        );
    });
    useEffect(() => {
        let alive = true;
        fitOpening(() => alive);
        return () => {
            alive = false;
        };
    }, []);
    // The 2D view's dots are placed afresh each time it is shown, as the 3D view's are.
    const [mapShows, setMapShows] = useState(0);
    const pickView = useCallback(
        (v: View) => {
            if (v === shownView || (v === "world" && !has3d)) return;
            if (v === "map") setMapShows((n) => n + 1);
            const fitted = fittedRef.current;
            if (fitted && sameCamera(sharedViewRef.current, fitted)) {
                // Still the opening camera, or the compass's: the other view opens alike, before it shows.
                void fitTo(v)
                    .catch(() => undefined)
                    .then(() => setView(v));
            } else {
                fittedRef.current = null;
                setView(v);
            }
        },
        [shownView, has3d, fitTo],
    );

    const w3dRef = useRef<World3DHandle>(null);
    // The compass double clicked: the whole world north up on the ground floor, on a phone filling the screen.
    const resetCamera = useCallback(() => {
        floorCtl.setterFor("chrome")(0);
        void fitTo("world")
            .catch(() => undefined)
            .then(async () => {
                const cam = sharedViewRef.current;
                if (!cam) return;
                await w3dRef.current?.easeTo(cam);
                // The URL's timer may have taken the eased camera, mid-way, for the viewer's own: the fit holds again.
                if (sameCamera(sharedViewRef.current, cam)) fittedRef.current = cam;
            });
    }, [fitTo, floorCtl]);
    const [leaflet, setLeaflet] = useState<L.Map | null>(null);
    // The one selection, which every pick sets: the map's, the search's, the URL's. An NPC is held by its focus alone.
    const [opened] = useState(() => initialSelection(address));
    const [selection, setSelection] = useState<Selection | null>(opened);
    // What the camera follows: the selection it was turned on for, so any other selection, or none, ends it.
    const [followFor, setFollowFor] = useState<Selection | null>(() =>
        address.get(FOLLOW_PARAM) === "1" ? opened : null,
    );
    const following = followFor != null && followFor === selection;
    // A player the address names, picked (and followed where it says) once its world shows it: staff see every name,
    // an owner its own characters'.
    const [named] = useState(() => namedPlayer(address));
    // Whether what the camera follows is the named player, shown or not.
    const followsNamed =
        following &&
        named != null &&
        selection.thing?.kind === "player" &&
        selection.thing.name?.toLowerCase() === named.name;
    const [namedPicked, setNamedPicked] = useState(false);
    const selectedPlayer = selectedPlayerKey(selection);
    const selectedNpc = selection?.npc ?? null;
    // Where the results stack over the inspector, they fold to their summary on each pick until it is clicked, or the
    // query changes.
    const [resultsUnfolded, setResultsUnfolded] = useState(false);
    const unfoldResults = useCallback(() => setResultsUnfolded(true), []);
    // The pointer's readout changes with every tile crossed: held outside the page's state, so a move redraws only it.
    const [hoverText] = useState(textStore);
    const setHoverText = hoverText.set;
    const [loading3d, setLoading3d] = useState<ViewLoading | null>(null);
    const [compassHost, setCompassHost] = useState<HTMLDivElement | null>(null);

    // The slots: start holds one of the world list, the search's results and the inspector, in that order; end the
    // panel last opened. Below 1024px wide, one side at a time; narrow, both share the sheet.
    const [start, setStart] = useState<StartPanel>(null);
    const [end, setEnd] = useState<EndPanel>(null);
    const [searchHasQuery, setSearchHasQuery] = useState(false);
    const exclusive = layout !== "wide";
    const openStart = useCallback(
        (p: StartPanel) => {
            setStart(p);
            if (p && exclusive) setEnd(null);
        },
        [exclusive],
    );
    const openEnd = useCallback(
        (p: EndPanel) => {
            setEnd(p);
            if (p && exclusive) {
                setStart(null);
                setSelection(null);
            }
        },
        [exclusive],
    );

    const [worlds, setWorlds] = useState<WorldInfo[]>([]);
    // The world the URL names, else the one the service starts a socket on: its realm's first, named from the first frame.
    const [watching, setWatching] = useState<number | null>(
        () => initialWorld(address) ?? initialRealm.worlds.at(0) ?? null,
    );
    const chat = useMemo(() => new ChatFeed(CHAT_CAP), []);
    const teleportBubbles = useMemo(() => new TeleportBubbles(), []);
    const projectiles = useMemo(() => new WorldProjectiles(), []);
    const watchingRef = useRef(watching);
    useEffect(() => {
        watchingRef.current = watching;
    }, [watching]);
    const onEvent = useCallback(
        (event: string, data: unknown) => {
            switch (event) {
                case "worlds": {
                    const list = data as WorldInfo[];
                    setWorlds(list);
                    // A world the service has not: the socket watches the first, which its chat history names next.
                    if (
                        watchingRef.current != null &&
                        list.length > 0 &&
                        !list.some((w) => w.world === watchingRef.current)
                    ) {
                        watchingRef.current = null;
                        setWatching(null);
                    }
                    break;
                }
                case "details": {
                    putHoldings(data as Holdings);
                    break;
                }
                case "own": {
                    const own = ownCharactersOf(data, watchingRef.current);
                    if (own) setOwnOnline(own);
                    break;
                }
                case "ownStream": {
                    if (!(data instanceof Uint8Array)) break;
                    const {slot, landed} = ownStreams.frame(data, liveTickRef.current);
                    if (landed === "ignored") break;
                    if (landed === "failed") ownBrokenRef.current.set(slot, Date.now());
                    const v = landed === "changed" ? ownStreams.view(slot) : null;
                    if (v) {
                        // What the client was sent this tick that the map flies, shows and lists as it lands.
                        const now = performance.now();
                        projectiles.add(drawnShots(liveWorldRef.current, v), now);
                        teleportBubbles.add(distinctBubbles(teleportBubbles.live(now), drawnBubbles(v), now), now);
                        chat.appendStream(liveTickRef.current ?? 0, Date.now(), chatBoxLines(v, npcNameRef.current));
                    }
                    setOwnLanded((n) => n + 1);
                    break;
                }
                case "ownReset": {
                    ownStreams.clear();
                    setOwnLanded((n) => n + 1);
                    break;
                }
                case "chat-history": {
                    const f = data as WorldChatFrame;
                    if (watchingRef.current == null) {
                        watchingRef.current = f.world;
                        setWatching(f.world);
                    }
                    if (f.world === watchingRef.current) chat.replace(f.lines);
                    break;
                }
            }
        },
        [chat, ownStreams, projectiles, teleportBubbles],
    );
    const onWorldChat = useCallback(
        (n: number, tick: number, lines: WireChat[]) => {
            if (n === watchingRef.current) chat.append(tick, lines);
        },
        [chat],
    );
    const onWorldBubbles = useCallback(
        (n: number, _tick: number, bubbles: WireBubble[]) => {
            if (n !== watchingRef.current) return;
            const now = performance.now();
            teleportBubbles.add(distinctBubbles(teleportBubbles.live(now), bubbles, now), now);
        },
        [teleportBubbles],
    );
    const onWorldProjectiles = useCallback(
        (n: number, _tick: number, shots: WireProjectile[]) => {
            if (n !== watchingRef.current) return;
            projectiles.add(
                shots.map((p) => ({
                    fromNpc: p.fromPool === "npcs",
                    from: p.from,
                    toNpc: p.toPool === "npcs",
                    to: p.to,
                    type: p.type,
                })),
                performance.now(),
            );
        },
        [projectiles],
    );
    const tickTimes = useMemo(() => new TickTimes(), []);
    // The watched world's tick, as its hello names it: a step is drawn over it, and an overhead's age is counted in it.
    const [tickMs, setTickMs] = useState(DEFAULT_TICK_MS);
    // The watched world's tick records, for a headless check to land a tick of its own among them.
    useEffect(() => {
        window.__mapTickTimes = tickTimes;
    }, [tickTimes]);
    const onWorldTimes = useCallback(
        (n: number, ms: number | null, full: boolean, ticks: WireTickTime[], memory: WireMemory[]) => {
            if (n !== watchingRef.current) return;
            tickTimes.land(n, ms, full, ticks, memory);
            setTickMs(ms ?? DEFAULT_TICK_MS);
        },
        [tickTimes],
    );
    const onDisconnect = useCallback(() => {
        chat.clear();
        teleportBubbles.clear();
        projectiles.clear();
        tickTimes.clear();
        setOwnOnline([]);
        ownStreams.clear();
        setOwnLanded((n) => n + 1);
    }, [chat, teleportBubbles, projectiles, tickTimes, ownStreams]);
    // A new feed starts on the world picked, so a reconnect never shows another first.
    const feedArgs = useCallback(
        (): Record<string, string> => (watchingRef.current != null ? {world: String(watchingRef.current)} : {}),
        [],
    );
    // A world's seed, or a full snapshot of it, is a world of its own: nothing drawn of the one before glides on.
    const [epoch, setEpoch] = useState(0);
    const onFullWorld = useCallback(
        (n: number | null) => {
            setEpoch((e) => e + 1);
            teleportBubbles.clear();
            projectiles.clear();
            // The world the socket watches, as its hello names it: the realm's first when the page asked for none.
            if (n != null && watchingRef.current == null) {
                watchingRef.current = n;
                setWatching(n);
            }
        },
        [teleportBubbles, projectiles],
    );
    // The epoch a switch of world waits past: until the new world's seed, the views are handed nothing of the old.
    const [seedAfter, setSeedAfter] = useState(0);
    const seeded = epoch > seedAfter;
    const {
        connection,
        world: liveWorld,
        send,
    } = useLiveStream(transport, undefined, {
        onEvent,
        onDisconnect,
        onWorldChat,
        onWorldBubbles,
        onWorldProjectiles,
        onWorldTimes,
        onFullWorld,
        feedArgs,
    });
    // Ground items arrive as ids: named here from the realm's item definitions, for every view's labels.
    // Held with the realm they are of, so another realm's never name this one's items.
    const [namesOf, setNamesOf] = useState<{root: string; defs: ItemDefs} | null>(null);
    const itemNames = namesOf?.root === realm.root ? namesOf.defs : null;
    useEffect(() => {
        let alive = true;
        const root = realm.root;
        fetchItemDefs().then(
            (defs) => alive && setNamesOf({root, defs}),
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, [realm.root]);
    useEffect(() => {
        liveTickRef.current = liveWorld.tick ?? null;
        liveWorldRef.current = liveWorld;
    }, [liveWorld]);
    // The bake's scenery and boundaries: within a character's grid a baked one its client does not hold is drawn gone.
    const [bakedOf, setBakedOf] = useState<{root: string; places: BakedPlaces} | null>(null);
    useEffect(() => {
        let alive = true;
        const root = realm.root;
        Promise.all([fetchScenery(), fetchDoorData()]).then(
            ([scenery, doors]) =>
                alive &&
                setBakedOf({
                    root,
                    places: new BakedPlaces(
                        scenery.map((p) => ({id: p.id, x: p.x, z: p.floor * FLOOR_ROWS + p.z, dir: p.dir})),
                        (doors?.boundaries ?? []).map((p) => ({
                            id: p.id,
                            x: p.x,
                            z: p.floor * FLOOR_ROWS + p.z,
                            dir: p.dir,
                        })),
                    ),
                }),
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, [realm.root]);
    const baked = bakedOf?.root === realm.root ? bakedOf.places : BakedPlaces.NONE;
    const world = useMemo(() => {
        const views: DrawnView[] = [];
        for (const {view, tickOffset} of ownStreams.all().values()) {
            views.push({view, tickOffset});
        }
        // ownLanded: the views changed in place.
        const w = seeded && ownLanded >= 0 ? drawnWorld(liveWorld, views, baked) : EMPTY_WORLD;
        // The session's own characters see: both views draw their view of the world round them.
        const own = ownNames.size > 0 && w.players.some((p) => p.name != null && ownNames.has(p.name.toLowerCase()));
        const players = own
            ? w.players.map((p) => (p.name != null && ownNames.has(p.name.toLowerCase()) ? {...p, sees: true} : p))
            : w.players;
        const named = itemNames && w.groundItems.length > 0;
        if (!named && !own) return w;
        return {
            ...w,
            players,
            groundItems: named ? nameGroundItems(w.groundItems, itemNames) : w.groundItems,
        };
    }, [seeded, liveWorld, itemNames, ownNames, ownStreams, ownLanded, baked]);
    // Where the own characters stand, absolute tiles: the fog of war is cleared over what they see.
    // A character the public is not shown is still where its `own` event puts it.
    const ownKey = [
        ...world.players.filter((p) => p.sees).map((p) => `${p.x},${p.z}`),
        ...ownOnline
            .filter((c) => !world.players.some((p) => p.sees && p.name?.toLowerCase() === c.name.toLowerCase()))
            .map((c) => `${c.x},${c.z}`),
    ].join(";");
    const ownAt = useMemo(
        () =>
            ownKey === ""
                ? []
                : ownKey.split(";").map((t) => {
                      const [x, z] = t.split(",").map(Number);
                      return {x, z};
                  }),
        [ownKey],
    );
    // The INTEREST: the login's characters on or near the camera's view, and the one followed, if it is one of them; a
    // stream that failed to read is left out a while, so it comes back seeded.
    const ownSlotsRef = useRef<string[]>([]);
    // The same names, for what is drawn from a stream: the stock GUI's character.
    const [ownSlotNames, setOwnSlotNames] = useState<readonly string[]>([]);
    // The character the page plays (§7.8), on the watched world.
    const play = usePlay({
        world: watching,
        flags: realmOf(realms, watching).client,
        streams: ownStreams,
        names: ownSlotNames,
        landed: ownLanded,
        drawn: world,
        touch: !hover,
        told: (text) => toast({key: "play", kind: "error", text}),
        initial: embedded ? null : address.get(PLAY_PARAM),
        root: realm.root,
        realmKey: realm.key,
    });
    const walkStatus = useWalkTo(play.walk);
    const walkRoutes = useWalkToRoutes(walkStatus);
    const playedName = play.playing?.name ?? null;
    const playHover = play.onHoverPick;
    const followedName = (() => {
        const key = following ? selectedPlayerKey(selection) : null;
        const name = key == null ? null : world.players.find((p) => p.serverIndex === key)?.name;
        return name != null && ownNames.has(name.toLowerCase()) ? name : null;
    })();
    const ownCandidates = useMemo(
        () => ownCandidatesOf(ownOnline, liveWorld.players, ownNames),
        [ownOnline, liveWorld.players, ownNames],
    );
    // The address's own character, asked for wherever the camera is until it is picked, and while it is followed: its
    // stream is how an owner's page sees it at all, the public's rows naming no one.
    const namedOwn = named != null && ownNames.has(named.name) && (!namedPicked || followsNamed) ? named.label : null;
    useEffect(() => {
        if (ownCandidates.length === 0 && ownSlotsRef.current.length === 0 && playedName == null && namedOwn == null)
            return;
        const ask = () => {
            const cam = sharedViewRef.current;
            const reach = (cam?.zoom ?? 0) + OWN_NEAR_TILES;
            const now = Date.now();
            const broken = new Set<string>();
            for (const [slot, at] of ownBrokenRef.current) {
                if (now - at < OWN_RESEED_MS) broken.add((ownSlotsRef.current[slot] ?? "").toLowerCase());
                else ownBrokenRef.current.delete(slot);
            }
            const wanted = interestWanted(
                [playedName, followedName, namedOwn],
                ownCandidates,
                cam,
                reach,
                FLOOR_ROWS,
                broken,
            );
            const slots = interestSlots(ownSlotsRef.current, wanted);
            if (slots.join("\n") === ownSlotsRef.current.join("\n")) return;
            ownSlotsRef.current = slots;
            setOwnSlotNames(slots);
            send({op: "interest", names: slots});
        };
        ask();
        const timer = setInterval(ask, OWN_ASK_MS);
        return () => clearInterval(timer);
    }, [ownCandidates, followedName, playedName, namedOwn, send, ownLanded]);
    // The played character's stream, seeded before the page's client world could follow it: let go and asked for
    // again, so it seeds afresh.
    const reseed = play.reseed;
    useEffect(() => {
        if (reseed == null) return;
        const lc = reseed.toLowerCase();
        const slots = ownSlotsRef.current;
        if (!slots.some((n) => n.toLowerCase() === lc)) return;
        send({op: "interest", names: slots.map((n) => (n.toLowerCase() === lc ? "" : n))});
        send({op: "interest", names: slots});
    }, [reseed, send]);
    // Where the world's players and ground items are, for a headless check to find them.
    useEffect(() => {
        window.__mapPlaces = () => ({
            players: world.players.map((p) => [p.x, p.z]),
            ground: world.groundItems.map((g) => [g.x, g.z, g.id, g.amount ?? 1]),
            keys: world.players.map((p) => p.serverIndex),
            looks: world.players.map((p) => p.appearance ?? null),
            worn: world.players.map((p) => p.worn ?? null),
            objects: world.objects.map((o) => [o.x, o.z, o.id, o.dir ?? null]),
            walls: world.wallObjects.map((w) => [w.x, w.z, w.id, w.dir ?? null]),
        });
        // A player's bust for a look, as an image's URL: for a headless check to see one dressed as it likes.
        window.__mapBust = async (appearance: string) =>
            (await portrait({kind: "player", appearance, bust: true}))?.canvas.toDataURL() ?? null;
    }, [world]);
    // Where a tile's middle (z absolute) is on the 2D map, in the page's pixels: for a headless check to point at one.
    useEffect(() => {
        if (!leaflet) return;
        window.__mapTilePoint = (x, z) => {
            const f = Math.floor(z / FLOOR_HEIGHT);
            const p = leaflet.latLngToContainerPoint(L.latLng(z - f * FLOOR_HEIGHT + 0.5, WORLD_WIDTH - x - 0.5));
            const r = leaflet.getContainer().getBoundingClientRect();
            return [r.left + p.x, r.top + p.y];
        };
        return () => {
            window.__mapTilePoint = null;
        };
    }, [leaflet]);
    const watchedRow = useMemo(
        () => worldRows(realms, worlds).find((r) => r.world === watching),
        [realms, worlds, watching],
    );
    // The website's worlds: whether each is full, and the world panel's loads.
    const siteWorlds = usePoll(fetchWorlds, WORLDS_EVERY_MS);
    const watchedFull = siteWorlds?.find((w) => w.world === watching)?.full ?? false;
    useEffect(() => {
        if (connection === "error") {
            toast({key: "conn", kind: "info", text: `Reconnecting to World ${watchingRef.current ?? ""}…`});
        } else if (connection === "outdated") {
            toast({
                key: "conn",
                kind: "error",
                text: "A new version of the map is out.",
                action: {label: "Reload", run: () => reloadPage()},
            });
        } else if (connection === "live") {
            dismiss("conn");
        }
    }, [connection, toast, dismiss]);
    const loginUnchecked = staffStatus.unchecked === true;
    useEffect(() => {
        if (loginUnchecked) {
            toast({key: "login", kind: "error", text: "Can't check your login right now. Showing the public map."});
        } else {
            dismiss("login");
        }
    }, [loginUnchecked, toast, dismiss]);
    // Only the world changes: the camera, floor and view stay where they are. A world of another realm brings that
    // realm's map in place of this one's.
    const pickWorld = (n: number) => {
        setStart(null);
        if (n === watching) return;
        const r = realmOf(realms, n);
        const row = worldRows(realms, worlds).find((w) => w.world === n);
        if (row && !row.info?.live) toast({key: "offline", kind: "info", text: `World ${n} is offline.`});
        if (r !== realm) showRealm(r);
        watchingRef.current = n;
        setWatching(n);
        chat.clear();
        teleportBubbles.clear();
        projectiles.clear();
        setSelection(null);
        setHoverText("");
        setOwnOnline([]);
        setSeedAfter(epoch);
        send({op: "world", world: n});
    };
    const glide = useMemo<Glide>(
        () => ({tickMs, stepTiles: 1, epoch: epoch * 1024 + mapShows}),
        [tickMs, epoch, mapShows],
    );

    // One URL for the page: the camera, once moved off the fit, and the page's choices. Embedded, the page's is its own.
    useEffect(() => {
        if (embedded) return;
        let written = `${location.pathname}${location.search}`;
        const write = () => {
            const p = new URLSearchParams(location.search);
            const cam = sharedViewRef.current;
            const fitted = fittedRef.current;
            if (cam && !(fitted && sameCamera(cam, fitted))) {
                writeCamera(p, cam);
                fittedRef.current = null;
            } else {
                clearCamera(p);
            }
            if (shownView === "world") p.delete("tab");
            else p.set("tab", shownView);
            if (watching != null) p.set("world", String(watching));
            p.set("floor", FLOOR_KEYS[floor]);
            p.set("roofs", viewOptions.roofs ? "1" : "0");
            p.set("tags", viewOptions.tags ? "1" : "0");
            if (viewOptions.below) p.set("below", "1");
            else p.delete("below");
            if (viewOptions.mark) p.set("mark", "1");
            else p.delete("mark");
            writeFocus(p, selectedNpc);
            if (selectedPlayer != null) p.set(PLAYER_PARAM, String(selectedPlayer));
            else p.delete(PLAYER_PARAM);
            writeThing(p, selection?.thing);
            if (following) p.set(FOLLOW_PARAM, "1");
            else p.delete(FOLLOW_PARAM);
            if (playedName != null) p.set(PLAY_PARAM, playedName);
            else p.delete(PLAY_PARAM);
            const url = `${location.pathname}?${p}`;
            if (url === written) return;
            written = url;
            history.replaceState(null, "", url);
        };
        const timer = setInterval(write, URL_EVERY_MS);
        window.addEventListener(FLUSH_URL_EVENT, write);
        return () => {
            clearInterval(timer);
            window.removeEventListener(FLUSH_URL_EVENT, write);
        };
    }, [
        embedded,
        shownView,
        watching,
        floor,
        viewOptions,
        selectedNpc,
        selectedPlayer,
        selection,
        following,
        playedName,
    ]);

    const [filter, setFilter] = useState("");
    const playersShown = end === "players" && isStaff;
    // Sorted only while the Players panel shows them.
    const players = useMemo(() => {
        if (!playersShown) return NO_PLAYERS;
        const f = filter.trim().toLowerCase();
        return liveWorld.players
            .filter((p) => !f || (p.name ?? "").toLowerCase().includes(f))
            .sort((a, b) => BY_NAME.compare(a.name ?? "", b.name ?? ""));
    }, [playersShown, liveWorld.players, filter]);

    // Takes the shown view to a tile, z absolute, closing in when it is further out than a close-up.
    const panTo = useCallback(
        (t: {x: number; z: number; floor: number}) => {
            if (shownView === "world") {
                w3dRef.current?.panTo(t);
                return;
            }
            if (!leaflet) return;
            if (t.floor !== floor) floorCtl.setterFor("chrome")(t.floor);
            const h = leaflet.getSize().y || 600;
            const zoom = Math.max(leaflet.getZoom(), Math.log2(h / CLOSE_UP_TILES));
            const at = L.latLng(t.z - t.floor * FLOOR_HEIGHT + 0.5, WORLD_WIDTH - t.x - 0.5);
            // Centred in what the open start panel leaves of the map, beside it rather than under it.
            const panel = document.querySelector<HTMLElement>('[data-region="start"] > *');
            const covered = panel && layout !== "narrow" ? panel.getBoundingClientRect().right : 0;
            const centre = leaflet.project(at, zoom).subtract(L.point(covered / 2, 0));
            leaflet.setView(leaflet.unproject(centre, zoom), zoom);
        },
        [shownView, leaflet, floor, floorCtl, layout],
    );
    // The players as they last landed, read when a name is clicked: a click handler that changed with every tick would
    // draw every chat line again on each.
    const playersRef = useRef(liveWorld.players);
    useEffect(() => {
        playersRef.current = liveWorld.players;
    }, [liveWorld.players]);
    const panToPlayer = useCallback(
        (name: string, index: number) => {
            const lower = name.toLowerCase();
            const p = playersRef.current.find(
                (e) => (index >= 0 && e.serverIndex === index) || e.name?.toLowerCase() === lower,
            );
            if (p) panTo({x: p.x, z: p.z, floor: Math.floor(p.z / FLOOR_HEIGHT)});
        },
        [panTo],
    );
    const zoomBy = useCallback(
        (factor: number) => {
            if (shownView === "world") w3dRef.current?.zoomBy(factor);
            else if (leaflet) leaflet.setZoom(leaflet.getZoom() - Math.log2(factor));
        },
        [shownView, leaflet],
    );
    const stepFloor = useCallback(
        (up: boolean) => {
            const f = floorStep(floor, up);
            if (f != null) floorCtl.setterFor("chrome")(f);
        },
        [floor, floorCtl],
    );

    // The realm's spawns and NPC definitions: the search's index and the inspector's detail.
    const [realmData, setRealmData] = useState<{
        root: string;
        spawns: NpcSpawnInfo[];
        defs: ReadonlyMap<number, NpcDefInfo> | null;
    } | null>(null);
    useEffect(() => {
        let alive = true;
        Promise.all([fetchNpcSpawns(), fetchNpcDefs().catch(() => defsFromSpawnFeatures(isStaff))]).then(
            ([spawns, defs]) =>
                alive && setRealmData({root: realm.root, spawns, defs: defs && new Map(defs.map((d) => [d.id, d]))}),
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, [realm, isStaff]);
    // The tiles the public map draws as hidden, which the public's views of static data leave out.
    const [hiddenOf, setHiddenOf] = useState<{root: string; tiles: HiddenTiles | null} | null>(null);
    useEffect(() => {
        let alive = true;
        fetchFloors().then(
            (f) => alive && setHiddenOf({root: realm.root, tiles: f.hidden ?? null}),
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, [realm]);
    const spawns = realmData?.root === realm.root ? realmData.spawns : NO_SPAWNS;
    useEffect(() => {
        const defs = realmData?.root === realm.root ? realmData.defs : null;
        npcNameRef.current = (id) => defs?.get(id)?.name ?? null;
    }, [realmData, realm.root]);
    const hidden = hiddenOf?.root === realm.root ? hiddenOf.tiles : null;
    // Whether a tile, z absolute, lies outside the tiles drawn as hidden: none while they are unknown.
    const outsideDrawn = useCallback(
        (x: number, z: number) => hidden != null && !inHiddenTiles(hidden, x, z),
        [hidden],
    );
    const outsideDrawnEntry = useCallback((e: SearchEntry) => outsideDrawn(e.x, e.z), [outsideDrawn]);
    // The spawns an NPC focus resolves against: the public's leave out the drawn tiles, as every view of theirs does.
    const spawnIndex = useMemo(
        () => spawnsByIndex(isStaff ? spawns : spawns.filter((s) => outsideDrawn(s.x, s.z))),
        [spawns, isStaff, outsideDrawn],
    );
    // What the player the pointer last rested on or pressed holds is sent ahead of a click, so its card opens filled;
    // the player inspected is asked for as the click lands, before anything is drawn. The service keeps both current,
    // and what the page holds of any other is forgotten. A pointer leaving the player keeps its peek: it is where the
    // pointer is likeliest to come back to, and the map's hover and the Players list share it.
    useLayoutEffect(() => resetHoldings(), [connection, watching]);
    const peek = useCallback(
        (key: number) => {
            if (staff != null && connection === "live" && wantHoldings(watching, "peeked", key)) {
                send({op: "peek", key});
            }
        },
        [staff, connection, watching, send],
    );
    const inspect = useCallback(
        (key: number | null) => {
            if (connection === "live" && wantHoldings(watching, "inspected", key))
                send({op: "inspect", key: key ?? -1});
        },
        [connection, watching, send],
    );
    const onPressPick = useCallback(
        (p: PickedEntity | null) => {
            if (p?.kind === "player" && p.serverIndex != null) peek(p.serverIndex);
        },
        [peek],
    );
    // Selects what a click landed on, wherever it was clicked. An open search stays, its results there to step through.
    // The thing already selected stays the same selection, so a click on what the camera follows keeps it; a pile
    // takes what it holds now, its follow with it.
    const pick = useCallback(
        (p: PickedEntity | null): Selection | null => {
            if (staff != null && p?.kind === "player" && p.serverIndex != null) inspect(p.serverIndex);
            const picked = p ? selectionOf(p, spawnIndex) : null;
            const same = picked && selection && sameSelected(picked, selection) ? selection : null;
            const sel: Selection | null =
                same?.thing?.kind === "item" && picked?.thing
                    ? {thing: picked.thing, route: same.route}
                    : (same ?? picked);
            if (same && sel !== same) setFollowFor((f) => (f === same ? sel : f));
            setSelection(sel);
            setResultsUnfolded(false);
            if (p) {
                setStart((s) => (s === "search" ? s : null));
                if (exclusive) setEnd(null);
            }
            return sel;
        },
        [exclusive, spawnIndex, selection, staff, inspect],
    );
    const defs = realmData?.root === realm.root ? realmData.defs : null;
    // Any NPC as the world shows it now, for the search's rows.
    // A public search result's detail: the NPC's combat level, which its definitions give.
    const npcLevel = useCallback(
        (s: NpcSpawnInfo) => {
            const lvl = defs?.get(s.id)?.combatLevel;
            return lvl ? `level ${lvl}` : "";
        },
        [defs],
    );
    // The realm's transports, and the boundaries they may be set in: what a thing's ways on are, layer on or off.
    const doors = useTransportDoors(realm.root);
    const objectDefs = useObjectDefs();
    const transportsError = useCallback(
        () => toast({key: "transports", kind: "error", text: "Transports can't load."}),
        [toast],
    );
    const shownViewElement = useCallback(
        () => document.querySelector(shownView === "world" ? "#world3d-view" : "#map"),
        [shownView],
    );
    const canHover = useMemo(() => window.matchMedia("(hover: hover)").matches, []);
    const selectedOwner = ownerKeyOf(selection);
    // A way on picked: the thing it is a property of selected with that route chosen, and the view at its landing.
    const onPickRoute = useCallback(
        ({lit, landing, select}: PickedRoute) => {
            const sel = select ? pick(select) : selection;
            if (sel) setSelection({...sel, route: lit});
            panTo({x: landing.x, z: landing.z, floor: Math.floor(landing.z / FLOOR_HEIGHT)});
        },
        [pick, selection, panTo],
    );
    const transports = useTransports({
        root: realm.root,
        view: shownView === "world" ? "3d" : "2d",
        viewElement: shownViewElement,
        overview: layers.transports,
        spawns: spawnIndex,
        npcs: world.npcs,
        doors,
        liveWalls: world.wallObjects,
        canHover,
        selectedOwner,
        selectedRoute: selection?.route ?? null,
        pick,
        onPickRoute,
        onLoadError: transportsError,
    });
    const {places: transportPlaces, owners, onHoverPick: onHoverTransports} = transports;
    // The tile under the pointer, z absolute, for the embedded map's readout.
    const [embedTile, setEmbedTile] = useState<{x: number; z: number} | null>(null);
    const onHoverPick = useCallback(
        (p: PickedEntity | null, at: {x: number; y: number} | null, tile: {x: number; z: number} | null) => {
            if (p?.kind === "player" && p.serverIndex != null) peek(p.serverIndex);
            onHoverTransports(p, at, tile);
            if (embedded) setEmbedTile(tile);
            playHover(p, tile);
        },
        [embedded, peek, onHoverTransports, playHover],
    );
    const [marks, setMarks] = useState<SearchMarks>(NO_MARKS);
    const searchMarks3d = useMemo(() => searchOverlay({left: 380, top: 60}), []);
    const playerHits = useMemo(
        () => (isStaff ? playerEntries(liveWorld.players) : NO_ENTRIES),
        [isStaff, liveWorld.players],
    );
    const selection3d = useMemo(() => selectionOverlay(), []);
    const bubbles3d = useMemo(() => teleportBubblesOverlay(), []);
    // A still thing as the URL named it carries its kind, tile and id alone: its name, footprint and pile are filled in
    // from the definitions, the transports and the world.
    const thingNow = useMemo((): PickedEntity | null => {
        const t = selection?.thing;
        if (!t?.at) return t ?? null;
        const at = t.at;
        if (t.kind === "object" && t.npcId != null) {
            const def = objectDefs.get(t.npcId);
            return {
                ...t,
                name: t.name ?? def?.name ?? null,
                foot: t.foot ?? footprint(at.x, at.z, t.dir ?? 0, def?.w ?? 1, def?.h ?? 1),
            };
        }
        if (t.kind === "boundary" && t.npcId != null) return {...t, name: t.name ?? doors?.names.get(t.npcId) ?? null};
        if (t.kind === "item" && !t.items) {
            const pile = world.groundItems
                .filter((g) => g.x === at.x && g.z === at.z)
                .map((g) => ({id: g.id, name: g.name ?? null, amount: g.amount ?? 1, noted: g.noted === true}));
            return {...t, items: pile, name: pile.at(0)?.name ?? null, npcId: pile.at(0)?.id ?? null};
        }
        if (t.kind === "place" && t.name == null) {
            const place = transportPlaces.find(
                (p) => p.x === at.x && p.z === at.z && owners.ownerOf.get(p.key)?.kind === "place",
            );
            return {...t, name: place?.title ?? null};
        }
        return t;
    }, [selection, objectDefs, doors, world.groundItems, transportPlaces, owners]);
    const selectedFoot = thingNow?.kind === "object" ? (thingNow.foot ?? null) : null;
    // The selected NPC's spawn tile and wander zone, drawn as the search draws a lit NPC's while it is selected.
    const focusSpawn = selectedNpc ? (spawnIndex.get(selectedNpc.npc) ?? null) : null;
    const focusEntry = useMemo(() => (focusSpawn ? (npcEntries([focusSpawn])[0] ?? null) : null), [focusSpawn]);
    const shownMarks = useMemo(() => ({...marks, focus: focusEntry}), [marks, focusEntry]);
    const fog3d = useMemo(() => (hidden ? wildernessBlankOverlay("Wilderness", hidden) : null), [hidden]);
    const hidden3d = useMemo(() => (fog3d ? [overlay("wilderness-blank", fog3d, ownAt)] : []), [fog3d, ownAt]);
    const overlays3d = useMemo(
        () => [
            ...(fogShown ? hidden3d : []),
            transports.overlay3d,
            overlay("search", searchMarks3d, shownMarks),
            overlay("selection", selection3d, selectedFoot),
            overlay("bubbles", bubbles3d, teleportBubbles),
        ],
        [
            fogShown,
            hidden3d,
            transports.overlay3d,
            searchMarks3d,
            shownMarks,
            selection3d,
            selectedFoot,
            bubbles3d,
            teleportBubbles,
        ],
    );
    const searchInputRef = useRef<HTMLInputElement>(null);
    const [resultsHost, setResultsHost] = useState<HTMLDivElement | null>(null);
    // The results are portalled into their host, so a click on them reaches it only as the DOM's.
    useEffect(() => {
        if (!resultsHost) return;
        const unfold = () => {
            if (resultsHost.classList.contains("folded")) setResultsUnfolded(true);
        };
        resultsHost.addEventListener("click", unfold);
        return () => resultsHost.removeEventListener("click", unfold);
    }, [resultsHost]);
    const onSearchQuery = useCallback(
        (has: boolean) => {
            setSearchHasQuery(has);
            if (has) openStart("search");
            else setStart((s) => (s === "search" ? null : s));
        },
        [openStart],
    );
    const onSearchGo = (e: SearchEntry) => {
        // An NPC's result goes to the NPC where it is now, its spawn while it is not in the world.
        const now = e.npc ? resolveNpc(npcFocus(e.npc.serverIndex), world.npcs, spawnIndex) : null;
        panTo(now ? {x: now.x, z: now.z, floor: Math.floor(now.z / FLOOR_HEIGHT)} : {x: e.x, z: e.z, floor: e.floor});
        if (e.kind === "object" || e.kind === "boundary") {
            pick({
                kind: e.kind,
                name: e.title,
                npcId: e.defId,
                inCombat: false,
                foot: e.kind === "object" ? (e.foot ?? {x0: e.x, z0: e.z, x1: e.x, z1: e.z}) : null,
                at: {x: e.x, z: e.z},
            });
        } else if (e.npc) {
            pick({
                kind: "npc",
                name: e.title,
                npcId: e.npc.id,
                serverIndex: e.npc.serverIndex,
                inCombat: false,
            });
        } else if (e.kind === "player") {
            pick({kind: "player", name: e.title, npcId: null, inCombat: false});
        }
    };

    // The selected NPC as the world shows it now: the NPC while it is in it, its ghost at its spawn while not.
    const npcNow = useMemo(
        () => (selection?.npc ? resolveNpc(selection.npc, world.npcs, spawnIndex) : null),
        [selection, world.npcs, spawnIndex],
    );
    // A focus nothing answers to once the spawns are in (a spawn-less NPC gone, an index no NPC has) is no selection.
    if (selection?.npc && npcNow == null && spawns.length > 0) setSelection(null);
    const npcNowId = npcNow?.id;
    const npcNowName = npcNow?.name;
    const npcNowFighting = npcNow?.live?.inCombat ?? false;
    const picked = useMemo(
        (): PickedEntity | null =>
            thingNow ??
            (selection?.npc && npcNowId != null
                ? {
                      kind: "npc",
                      name: npcNowName ?? null,
                      npcId: npcNowId,
                      serverIndex: selection.npc.npc,
                      inCombat: npcNowFighting,
                  }
                : null),
        [thingNow, selection, npcNowId, npcNowName, npcNowFighting],
    );
    // A player by its index, else its name.
    const pickedLive = useMemo(() => {
        if (selection?.npc) return npcNow?.live ?? null;
        if (!picked) return null;
        if (picked.kind === "player") {
            // By index, and by name where both have one, so a newcomer given a gone player's index is not taken.
            const lc = picked.name?.toLowerCase();
            const named = (p: (typeof world.players)[number]) => !lc || !p.name || p.name.toLowerCase() === lc;
            if (picked.serverIndex != null) {
                return world.players.find((p) => p.serverIndex === picked.serverIndex && named(p)) ?? null;
            }
            return lc ? (world.players.find((p) => p.name?.toLowerCase() === lc) ?? null) : null;
        }
        return null;
    }, [selection, npcNow, picked, world]);
    // As the views draw it: an owner's own characters are named only by their streams.
    const namedLive = useMemo(
        () =>
            named && (isStaff || ownNames.has(named.name))
                ? (world.players.find((e) => e.name?.toLowerCase() === named.name) ?? null)
                : null,
        [named, isStaff, ownNames, world.players],
    );
    // Where the named player was last seen, or saved as the address says while it is offline: the embedded map draws
    // its ghost there while its world does not show it.
    const [namedLast, setNamedLast] = useState<{x: number; z: number; appearance: string | null} | null>(
        () => named?.offlineAt ?? null,
    );
    if (
        namedLive &&
        (namedLive.x !== namedLast?.x ||
            namedLive.z !== namedLast.z ||
            (namedLive.appearance ?? null) !== namedLast.appearance)
    ) {
        setNamedLast({x: namedLive.x, z: namedLive.z, appearance: namedLive.appearance ?? null});
    }
    // The page's own word on where the offline player is: its ghost moved when the page reads the save again.
    const [ghostGiven, setGhostGiven] = useState(ghost);
    if (ghost && (ghost.x !== ghostGiven?.x || ghost.z !== ghostGiven.z || ghost.look !== ghostGiven.look)) {
        setGhostGiven(ghost);
        if (!namedLive) {
            setNamedLast({
                x: ghost.x,
                z: ghost.z,
                appearance: ghost.look != null && LOOK_TOKEN.test(ghost.look) ? ghost.look : null,
            });
        }
    }
    const ghostAt = embedded && isStaff && named != null && namedLive == null ? namedLast : null;
    // What the camera follows: the NPC or player while the world shows it, under the key the views draw it by (staff
    // follow a player by name, as their views name players); else the tile it holds at, its ghost's or where the
    // player was last seen, until it is back.
    const [lastSeen, setLastSeen] = useState<{of: Selection; x: number; z: number} | null>(null);
    const followSeen: {x: number; z: number} | null =
        lastSeen?.of === followFor ? lastSeen : followsNamed ? ghostAt : null;
    const followNow = following ? (npcNow ?? pickedLive) : null;
    if (followFor && followNow && (followNow.x !== followSeen?.x || followNow.z !== followSeen.z)) {
        setLastSeen({of: followFor, x: followNow.x, z: followNow.z});
    }
    // A thing that never moves is held on where it stands, its floor's with it.
    const stillNow = picked ? stillTile(picked) : null;
    // One object while the thing stays put, so the views it is handed to see no change.
    const stillX = stillNow?.x;
    const stillZ = stillNow?.z;
    const still = useMemo(
        () => (stillX !== undefined && stillZ !== undefined ? {x: stillX, z: stillZ} : null),
        [stillX, stillZ],
    );
    const followed = following
        ? still
            ? {key: null, held: still}
            : followTarget({
                  focus: selection.npc ?? null,
                  npc: npcNow,
                  player: pickedLive,
                  lastSeen: followSeen,
                  byName: isStaff,
              })
        : null;
    const followKey = followed?.key ?? null;
    // The followed player, its tag marked while the view options say so.
    const markIndex =
        viewOptions.mark && following && picked?.kind === "player" && pickedLive ? pickedLive.serverIndex : null;
    const markedWorld = useMemo(
        () =>
            markIndex == null
                ? world
                : {...world, players: world.players.map((p) => (p.serverIndex === markIndex ? {...p, ...MARKED} : p))},
        [world, markIndex],
    );
    const followHeld = followed?.held ?? null;
    // The views take up a new follow once the frame after it began is painted: the card the click opened shows first,
    // and the camera's move costs a frame of its own. A follow ending reaches them at once.
    const [followTaken, setFollowTaken] = useState<Selection | null>(null);
    const followGoing = followFor != null && followTaken != null && sameSelected(followTaken, followFor);
    useEffect(() => {
        if (followFor == null || followGoing) return;
        let timer = 0;
        const frame = requestAnimationFrame(() => {
            timer = window.setTimeout(() => setFollowTaken(followFor), 0);
        });
        return () => {
            cancelAnimationFrame(frame);
            clearTimeout(timer);
        };
    }, [followFor, followGoing]);
    // Staff see every player, so one gone from their view logged out: the follow ends. The public cannot tell a
    // logout from a stretch in the wilderness or opted out, so theirs holds where it was last seen.
    // The embedded map keeps its named player's, on its ghost.
    if (
        isStaff &&
        following &&
        selection.thing?.kind === "player" &&
        pickedLive == null &&
        followSeen != null &&
        !(embedded && followsNamed)
    ) {
        setFollowFor(null);
    }
    // A Players row clicked: followed, or no longer when it was. The card it opens is painted before the map moves.
    const pickedIndex = pickedLive?.serverIndex ?? null;
    const pickListed = useCallback(
        (p: MapEntity) => {
            if (following && pickedIndex === p.serverIndex) {
                setFollowFor(null);
                return;
            }
            setFollowFor(
                pick({kind: "player", name: p.name, npcId: null, serverIndex: p.serverIndex, inCombat: p.inCombat}),
            );
            afterPaint(() => panTo({x: p.x, z: p.z, floor: Math.floor(p.z / FLOOR_HEIGHT)}));
        },
        [following, pickedIndex, pick, panTo],
    );
    const pickNamed = useCallback(
        (p: MapEntity, follow: boolean) => {
            const sel = pick({
                kind: "player",
                name: p.name,
                npcId: null,
                serverIndex: p.serverIndex,
                inCombat: p.inCombat,
            });
            if (follow) setFollowFor(sel);
            panTo({x: p.x, z: p.z, floor: Math.floor(p.z / FLOOR_HEIGHT)});
        },
        [pick, panTo],
    );
    // The named player's ghost followed: by name, so the player is followed again as soon as its world shows it.
    const followGhost = useCallback(() => {
        if (named)
            setFollowFor(pick({kind: "player", name: named.label, npcId: null, serverIndex: null, inCombat: false}));
    }, [named, pick]);
    const namedRef = useRef(named);
    useEffect(() => {
        const n = namedRef.current;
        if (n == null) return;
        if (namedLive == null) {
            // Opened offline: on its ghost from the first frame.
            if (!embedded || n.offlineAt == null) return;
            namedRef.current = null;
            afterPaint(() => {
                if (n.follow) followGhost();
                setNamedPicked(true);
            });
            return;
        }
        namedRef.current = null;
        afterPaint(() => {
            pickNamed(namedLive, n.follow);
            setNamedPicked(true);
        });
    }, [embedded, namedLive, pickNamed, followGhost]);
    // The named player back (a login) while its ghost is followed: picked again under the index it now has.
    const followedIndex = followsNamed && selection.thing?.kind === "player" ? selection.thing.serverIndex : null;
    useEffect(() => {
        if (!embedded || !followsNamed || namedLive == null || followedIndex === namedLive.serverIndex) return;
        afterPaint(() => pickNamed(namedLive, true));
    }, [embedded, followsNamed, followedIndex, namedLive, pickNamed]);
    // The embedded map's way back to the named player, or its ghost, once picked, while the camera is off them.
    const recenter = embedded && namedPicked && (namedLive != null || ghostAt != null) && !followsNamed;
    const recenterTo = () => (namedLive ? pickNamed(namedLive, true) : followGhost());
    // A ground tile's "Teleport player", for staff on a page that may move the character: the page stages the move.
    const teleportRef = useRef(onTeleport);
    useEffect(() => {
        teleportRef.current = onTeleport;
    });
    const teleportOffered = onTeleport != null;
    const tileMenu = useMemo<TileMenu | undefined>(
        () =>
            teleportOffered && isStaff
                ? (tile) => [{verb: "Teleport player", run: () => teleportRef.current?.(gameTile(tile))}]
                : undefined,
        [teleportOffered, isStaff],
    );
    // The ground tiles' menu, for a headless check without a 3D view to right-click in.
    useEffect(() => {
        window.__mapTileMenu = tileMenu ?? null;
        return () => {
            window.__mapTileMenu = null;
        };
    }, [tileMenu]);
    // The named player's ghost, drawn as an offline bot is, its last look kept; on the map page, the owner's offline
    // characters' too, where their saves stand (§7.8).
    const offlineOwn = useOwnOffline(
        realm.key,
        !embedded && staff != null,
        ownOnline
            .map((c) => c.name.toLowerCase())
            .sort()
            .join(","),
    );
    const ghosts = useMemo<Observer[]>(
        () =>
            offlineOwn.length > 0
                ? offlineOwn.map((c) => ({
                      username: c.name,
                      status: "",
                      scriptClass: null,
                      description: null,
                      serverTick: null,
                      position: {x: c.x, z: c.z, floor: Math.floor(c.z / FLOOR_HEIGHT)},
                      offline: true,
                      fatiguePercent: null,
                      sleeping: null,
                      inCombat: null,
                      appearance: null,
                  }))
                : ghostAt && named
                  ? [
                        {
                            username: named.label,
                            status: "",
                            scriptClass: null,
                            description: null,
                            serverTick: null,
                            position: {x: ghostAt.x, z: ghostAt.z, floor: Math.floor(ghostAt.z / FLOOR_HEIGHT)},
                            offline: true,
                            fatiguePercent: null,
                            sleeping: null,
                            inCombat: null,
                            appearance: ghostAt.appearance,
                        },
                    ]
                  : NO_BOTS,
        [ghostAt, named, offlineOwn],
    );
    // A view's pick: none while the page plays, whose clicks are the character's; an owner's ghost picks its character.
    const {onPickInView} = transports;
    const playGranted = play.granted;
    const viewPick = useCallback(
        (p: PickedEntity | null) => {
            if (playGranted) return;
            const own = p?.kind === "bot" ? offlineOwn.find((c) => c.name === p.name) : undefined;
            onPickInView(own ? {kind: "player", name: own.name, npcId: null, serverIndex: null, inCombat: false} : p);
        },
        [playGranted, offlineOwn, onPickInView],
    );
    // The ghosts the 3D view is handed, for a headless check to find each one's look.
    useEffect(() => {
        Object.assign(window, {
            __mapGhosts: () => ghosts.map((g) => ({name: g.username, ...g.position, appearance: g.appearance})),
        });
    }, [ghosts]);
    // What a card's portrait, inventory and bank draw with, fetched once a login may open one: its first open waits for
    // no sprite.
    const mayHold = isStaff || ownKey !== "";
    useEffect(() => {
        if (!mayHold) return;
        preloadItemAtlas();
        preloadPlayerPortraits();
        // The streams' client states read item amounts by them, and wait for them.
        void getItemDefsFull()
            .then((defs) => {
                if (Object.keys(defs).length > 0) ownStreams.setItems(itemLookup(defs));
            })
            .catch(() => undefined);
    }, [mayHold, ownStreams]);
    // The player inspected, for a session the service may send what it holds; it decides whom it does. A click asks
    // for it as it lands (pick); this asks for whatever else the selection comes to, before the card's first paint.
    const inspectKey = staff != null && picked?.kind === "player" && pickedLive ? pickedLive.serverIndex : null;
    useLayoutEffect(() => inspect(inspectKey), [inspect, inspectKey, watching]);
    // Staff are sent what every player holds, an owner what its own characters do.
    const sees = isStaff || pickedLive?.sees === true;
    const holdingsOf = useMemo(
        (): HoldingsOf | null =>
            inspectKey != null && watching != null
                ? {world: watching, key: inspectKey, expect: connection === "live" && sees}
                : null,
        [inspectKey, watching, connection, sees],
    );
    // The stock game GUI, for a player whose holdings the session is sent (docs/2026-12-09-map-client.md §13.8).
    const stockOf = holdingsOf != null && sees ? `${holdingsOf.world}:${holdingsOf.key}` : null;
    const [stockScale, setStockScale] = useState<StockScale>(readStockScale);
    const stockSubject = useMemo((): StockSubject | null => {
        if (stockOf == null || holdingsOf == null) return null;
        const index = pickedLive?.serverIndex ?? null;
        // Its stream, where the session has it: the slot asked for by its name.
        const name = pickedLive?.name?.toLowerCase();
        let own = null;
        for (const [slot, {view}] of ownStreams.all()) {
            if (name != null && ownSlotNames[slot]?.toLowerCase() === name) own = view;
        }
        return {
            id: stockOf,
            source: holdingsSource(holdingsOf),
            client: own?.client ?? null,
            family: own?.family ?? 0,
            landed: ownLanded,
            combatLevel: pickedLive?.combatLvl ?? null,
            at: pickedLive ? {x: pickedLive.x, z: pickedLive.z} : null,
            world,
            serverIndex: index,
        };
    }, [stockOf, holdingsOf, pickedLive, ownStreams, ownSlotNames, ownLanded, world]);
    // The played character drawn where the world shows it, under the key the views draw it by.
    const playedLc = playedName?.toLowerCase() ?? null;
    const playedLive = useMemo(
        () => (playedLc == null ? null : (world.players.find((p) => p.name?.toLowerCase() === playedLc) ?? null)),
        [playedLc, world.players],
    );
    // While the page plays, the GUI is the played character's, whatever is selected.
    const playView = play.view;
    const playedSubject = useMemo(
        (): StockSubject | null =>
            playedName != null && watching != null && playView
                ? {
                      id: `play:${watching}:${playedName}`,
                      source: null,
                      client: playView.client,
                      family: playView.family,
                      landed: ownLanded,
                      combatLevel: playView.selfLook?.combat ?? null,
                      at: {x: playView.self.x, z: playView.self.y},
                      world,
                      serverIndex: playedLive?.serverIndex ?? null,
                      inCombat: playedLive?.inCombat === true,
                  }
                : null,
        [playedName, watching, playView, ownLanded, world, playedLive],
    );
    // The camera follows the played character once it is granted, and again from the indicator (§8.3).
    const followPlayed = useCallback(() => {
        if (!playedLive) return;
        setFollowFor(
            pick({
                kind: "player",
                name: playedLive.name,
                npcId: null,
                serverIndex: playedLive.serverIndex,
                inCombat: playedLive.inCombat,
            }),
        );
    }, [playedLive, pick]);
    // The client's camera keys turn and zoom the 3D view. Its zoom is read back from the view, in the client's steps:
    // the view's zoom at the grant's first zoom key is C_LAST_ZOOM's 75, and whatever zooms the view after moves it.
    const zoomStepRef = useRef<number | null>(null);
    // F1's interlace, the 3D view's while the page plays; with the client's Fog option on, its nearer fog too
    // (mudclient.java:5346-5357).
    const [interlace, setInterlace] = useState(false);
    const interlaced = interlace && play.granted;
    const interlaceFog = interlaced && play.view?.client.options?.hideFog === true;
    // The pitch first person left, which leaving it gives back.
    const thirdPitchRef = useRef<number | null>(null);
    const playSprite = play.view?.self.sprite ?? null;
    const onPlayCamera = useCallback(
        (move: CameraMove) => {
            if (move.kind === "interlace") {
                setInterlace(move.on);
                return;
            }
            if (shownView !== "world") return;
            const cam = sharedViewRef.current;
            if (!cam) return;
            if (move.kind === "turn") {
                sharedViewRef.current = {...cam, yaw: (cam.yaw ?? 0) + move.degrees};
                w3dRef.current?.adoptShared();
                return;
            }
            if (move.kind === "pitch") {
                // cameraPitch up is the view's pitch, its look down, less.
                sharedViewRef.current = {...cam, pitch: (cam.pitch ?? 0) - (move.by * 360) / 1024};
                w3dRef.current?.adoptShared();
                return;
            }
            const step = zoomStepRef.current ?? cam.zoom / CLIENT_ZOOM;
            zoomStepRef.current = step;
            if (!(step > 0) || !(cam.zoom > 0)) return;
            // The client's cameraRotation as the view's yaw (rotationOf's inverse), the way round nearer the yaw now.
            const yawOf = (rotation: number) => {
                const now = cam.yaw ?? 0;
                const to = ((128 - rotation) * 360) / 256;
                return now + ((((to - now) % 360) + 540) % 360) - 180;
            };
            if (move.kind === "angle") {
                // The auto camera's eighth: cameraRotation eases to cameraAngle * 32 (mudclient.java:1511-1550).
                void w3dRef.current?.easeTo({...cam, yaw: yawOf(move.angle * 32)});
                return;
            }
            if (move.kind === "first_person") {
                // toggleFirstPersonView (mudclient.java:18938-18943): zoom 75, the character's direction, level in first
                // person.
                if (move.on) thirdPitchRef.current = cam.pitch ?? null;
                const pitch = move.on ? 0 : (thirdPitchRef.current ?? cam.pitch);
                const rotation = playSprite === null ? null : DIRECTION_ROTATIONS[playSprite];
                void w3dRef.current?.easeTo({
                    ...cam,
                    zoom: CLIENT_ZOOM * step,
                    pitch,
                    ...(rotation == null ? {} : {yaw: yawOf(rotation)}),
                });
                return;
            }
            const from = cam.zoom / step;
            const to = move.kind === "zoom" ? Math.max(1, from + move.by) : CLIENT_ZOOM;
            if (to !== from) w3dRef.current?.zoomBy(to / from);
        },
        [shownView, playSprite],
    );
    const onPlayScale = useCallback((sc: StockScale) => {
        writeStockScale(sc);
        setStockScale(sc);
    }, []);
    const playWorld = play.clientWorld;
    const playScenery = useMemo(() => (playWorld ? sceneryAt(playWorld) : undefined), [playWorld]);
    const npcName = useCallback((id: number) => defs?.get(id)?.name ?? null, [defs]);
    const followedGrantRef = useRef<number | null>(null);
    const grantId = play.granted ? (play.playing?.id ?? null) : null;
    useEffect(() => {
        if (grantId == null || followedGrantRef.current === grantId || !playedLive) return;
        followedGrantRef.current = grantId;
        zoomStepRef.current = null;
        followPlayed();
    }, [grantId, playedLive, followPlayed]);
    // The one selection both views draw, by the key they draw it under.
    const selectedKey = selection?.npc
        ? focusKey(selection.npc)
        : picked?.kind === "player" && (pickedLive?.serverIndex ?? picked.serverIndex) != null
          ? `pl:${pickedLive?.serverIndex ?? picked.serverIndex}`
          : null;
    const copyLink = (button: HTMLElement) => {
        const p = new URLSearchParams(embedded ? address : location.search);
        writeFocus(p, selection?.npc ?? null);
        writeThing(p, selection?.thing);
        // Centred on what is selected where it is now: a ghost at its spawn, a still thing where it stands.
        const at = npcNow ?? pickedLive ?? still;
        const cam = sharedViewRef.current;
        if (cam) writeCamera(p, at ? {...cam, x: at.x + 0.5, z: (at.z % FLOOR_HEIGHT) + 0.5} : cam);
        if (at) p.set("floor", FLOOR_KEYS[Math.floor(at.z / FLOOR_HEIGHT)] ?? "ground");
        const url = `${location.origin}${embedded ? "/map" : location.pathname}?${p}`;
        copyWithFlash(url, button);
    };

    const [loadingSince, setLoadingSince] = useState<number | null>(null);
    const [loaderSince, setLoaderSince] = useState<number | null>(null);
    const onLoading = useCallback((p: ViewLoading | null) => {
        setLoading3d(p);
        setLoadingSince((since) => (p && !p.holding ? (since ?? performance.now()) : null));
    }, []);
    // The card shows only once the first build takes a while: a quick one shows nothing but the map, all at once.
    useEffect(() => {
        if (loadingSince == null) return;
        const t = setTimeout(() => setLoaderSince(loadingSince), LOADER_AFTER_MS);
        return () => clearTimeout(t);
    }, [loadingSince]);
    const building = shownView === "world" && has3d && ((loading3d != null && !loading3d.holding) || !cameraReady);
    const showLoader = building && loadingSince != null && loaderSince === loadingSince;
    const holding = shownView === "world" && loading3d?.holding === true;
    // One load's bar only ever fills: its parts' total grows as the view finds more to fetch, which would pull the
    // fraction back, so the bar holds the most it has shown. Another floor's load starts a bar of its own, once.
    const [bar, setBar] = useState<{load: string; frac: number; n: number; active: boolean}>({
        load: "",
        frac: 0,
        n: 0,
        active: false,
    });
    if (loading3d == null) {
        if (bar.active) setBar({...bar, active: false});
    } else {
        const load = loading3d.floor ?? "";
        const frac = Math.min(1, loading3d.done / Math.max(1, loading3d.total));
        if (!bar.active || bar.load !== load) setBar({load, frac, n: bar.n + 1, active: true});
        else if (frac > bar.frac) setBar({...bar, frac});
    }
    const percent = bar.active ? Math.round(100 * bar.frac) : 0;

    const footless = layout === "narrow" || layout === "short";

    // Keys: / search, Esc closes, + and − zoom, v the view, l the layers, PageUp and PageDown the floor.
    const keysRef = useRef<(e: KeyboardEvent) => void>(noop);
    useEffect(() => {
        keysRef.current = (e: KeyboardEvent) => {
            if (e.key === "Escape") {
                // The selection first, then the panels.
                if (picked) setSelection(null);
                else if (start) setStart(null);
                else if (end) setEnd(null);
                return;
            }
            if (typing(e) || e.ctrlKey || e.metaKey || e.altKey) return;
            if (e.key === "/") searchInputRef.current?.focus();
            else if (e.key === "+" || e.key === "=") zoomBy(1 / 1.6);
            else if (e.key === "-") zoomBy(1.6);
            else if (e.key === "v") pickView(shownView === "world" ? "map" : "world");
            else if (e.key === "l") openEnd(end === "layers" ? null : "layers");
            else if (e.key === "PageUp") stepFloor(true);
            else if (e.key === "PageDown") stepFloor(false);
            else return;
            e.preventDefault();
        };
    });
    // Embedded, the keys pressed in it alone: the rest are the page's.
    useEffect(() => {
        const at = embedded ? root : window;
        if (at == null) return;
        const onKey = (e: Event) => keysRef.current(e as KeyboardEvent);
        at.addEventListener("keydown", onKey);
        return () => at.removeEventListener("keydown", onKey);
    }, [embedded, root]);

    const dotClass =
        connection !== "live" || !seeded ? "dot warn" : watchedRow && !watchedRow.info?.live ? "dot off" : "dot";
    const viewToggle = (stacked: boolean) => (
        <ViewToggle view={shownView} has3d={has3d} stacked={stacked} onPick={pickView} />
    );

    // What the start slot holds, by the slot's order: the search's results, the inspector. The world list is no part of
    // the map's: it opens under the world button, over whatever the map shows.
    const startShows: "search" | "inspector" | null =
        start === "search" && searchHasQuery ? "search" : picked ? "inspector" : null;
    // A player picked by its index (`pl=`) has its name from the world once it shows it.
    const pickedLabel = picked?.kind === "player" ? (picked.name ?? pickedLive?.name ?? null) : null;
    const pickedName = pickedLabel?.toLowerCase();
    const exactHits = isStaff || picked?.kind !== "player" || (pickedName != null && ownNames.has(pickedName));
    // Play on an owned character's card: offline, the world logs it in; online on the watched world, the page joins its
    // session (§7.8).
    const playable =
        !embedded &&
        watching != null &&
        pickedLabel != null &&
        pickedName !== playedName?.toLowerCase() &&
        (offlineOwn.some((c) => c.name.toLowerCase() === pickedName) ||
            (pickedName != null && ownNames.has(pickedName) && pickedLive != null));
    const playButton = playable ? (
        <button type="button" className="btn primary" data-control="play" onClick={() => play.play(pickedLabel)}>
            Play
        </button>
    ) : null;
    const staffButton =
        isStaff && pickedLabel && watchedRow ? (
            <a
                className="btn"
                href={`/staff/c/${encodeURIComponent(watchedRow.realm.key)}/${encodeURIComponent(pickedLabel)}`}
                data-control="staff-character"
            >
                <Icon name="user" />
                Staff page
            </a>
        ) : null;
    const inspector: ReactNode = picked ? (
        <Inspector
            pick={picked}
            live={pickedLive}
            spawns={spawns}
            defs={defs}
            routes={transports.routes}
            litRoute={transports.lit}
            onHoverRoute={transports.onHoverRoute}
            onPickRoute={transports.pickRoute}
            showNames={isStaff}
            exactHits={exactHits}
            holdings={holdingsSource(holdingsOf)}
            worldReady={seeded}
            canFollow={picked.kind === "player" || picked.kind === "npc" || stillTile(picked) != null}
            following={following}
            onFollow={() => setFollowFor(following ? null : selection)}
            onCopyLink={copyLink}
            actions={
                playButton || staffButton ? (
                    <>
                        {playButton}
                        {staffButton}
                    </>
                ) : undefined
            }
            onClose={() => setSelection(null)}
        />
    ) : null;
    const worldButtonRef = useRef<HTMLButtonElement>(null);
    // Where the world list opens: under the top bar, as far below it as the client page's, its left edge the world
    // button's, in the window.
    const [worldsAt, setWorldsAt] = useState<{left: number; top: number} | null>(null);
    const worldsOpen = start === "worlds" && !narrow;
    useLayoutEffect(() => {
        if (!worldsOpen) return;
        const place = () => {
            const b = worldButtonRef.current?.getBoundingClientRect();
            const bar = worldButtonRef.current?.closest(".topbar")?.getBoundingClientRect();
            setWorldsAt(b && bar ? {left: b.left, top: bar.bottom} : null);
        };
        place();
        window.addEventListener("resize", place);
        return () => window.removeEventListener("resize", place);
    }, [worldsOpen]);
    const worldsPanel: ReactNode =
        start === "worlds" ? (
            <MapWorlds
                realms={realms}
                worlds={worlds}
                site={siteWorlds}
                watching={watching}
                onPick={pickWorld}
                onClose={() => setStart(null)}
            />
        ) : null;
    const startPanel: ReactNode =
        startShows === "search" ? (
            <>
                <div
                    className={"panel surface search-panel" + (picked && !resultsUnfolded ? " folded" : "")}
                    data-control="search-results"
                    ref={setResultsHost}
                />
                {inspector}
            </>
        ) : startShows === "inspector" ? (
            inspector
        ) : null;
    const setLayer = (k: keyof Layers, on: boolean) => setLayers((l) => ({...l, [k]: on}));
    const layersBody = (
        <>
            <Switches
                rows={VIEW_ROWS}
                on={(k) => viewOptions[k]}
                onChange={(k, on) => setViewOptions((o) => ({...o, [k]: on}))}
            />
            <Switches
                rows={shownView === "map" ? [...MAP_ROWS, ...MAP_ROWS_2D] : MAP_ROWS}
                on={(k) => shownLayers[k]}
                onChange={setLayer}
            />
            {shownView === "map" && (
                <Switches label="Terrain" rows={TERRAIN_ROWS} on={(k) => shownLayers[k]} onChange={setLayer} />
            )}
            <div className="section-label">Game interface</div>
            <div className="seg stock-scale" role="radiogroup" aria-label="Game interface size">
                {STOCK_SCALES.map((sc) => (
                    <button
                        type="button"
                        key={sc}
                        role="radio"
                        aria-checked={stockScale === sc}
                        onClick={() => {
                            writeStockScale(sc);
                            setStockScale(sc);
                        }}
                    >
                        {sc === "auto" ? "Auto" : `${sc}×`}
                    </button>
                ))}
            </div>
        </>
    );
    const endPanel: ReactNode =
        end === "players" && isStaff ? (
            <Panel title={`Players (${liveWorld.players.length})`} onClose={() => setEnd(null)} control="players-panel">
                <div className="panel-filter">
                    <span className="field">
                        <Icon name="search" />
                        <ClearableInput
                            // Escape closes the panel.
                            escapeClears={false}
                            type="search"
                            placeholder="Find a player"
                            aria-label="find a player"
                            value={filter}
                            onChange={(e) => setFilter(e.target.value)}
                        />
                    </span>
                </div>
                <PlayerList
                    players={players}
                    current={following && pickedLive ? pickedLive.serverIndex : null}
                    onPeek={peek}
                    onPick={pickListed}
                />
            </Panel>
        ) : end === "layers" ? (
            <Panel title="Layers" onClose={() => setEnd(null)} control="layers-panel">
                {layersBody}
            </Panel>
        ) : null;
    const sheetPanel = narrow ? (worldsPanel ?? startPanel ?? endPanel) : null;
    const startOpen = !narrow && startPanel != null;
    const endOpen = !narrow && endPanel != null;
    // How far the start and end columns' panels stop above the map's bottom: past the top of each thing of the bottom
    // bar under them, and a margin.
    useEffect(() => {
        const ov = bottomBar?.closest<HTMLElement>(".ov");
        if (!bottomBar || !ov) return;
        const regions = (["start", "end"] as const).map((side) => ({
            side,
            el: ov.querySelector<HTMLElement>(`:scope > [data-region="${side}"]`),
        }));
        // Every box is read before either value is written, and a value is written only when it changes: a write
        // restyles the whole overlay, and a read after it would wait for that.
        const update = () => {
            const bottom = bottomBar.getBoundingClientRect().bottom;
            const items = [...bottomBar.children]
                .map((c) => c.getBoundingClientRect())
                .filter((r) => r.width > 0 && r.height > 0);
            const reserves = regions.map(({side, el}) => {
                const region = el?.getBoundingClientRect();
                let reserve = 0;
                for (const r of region ? items : []) {
                    if (region && r.left < region.right && r.right > region.left) {
                        reserve = Math.max(reserve, bottom - r.top + BOTTOM_MARGIN);
                    }
                }
                return {name: `--ov-${side}-reserve`, value: `${Math.ceil(reserve)}px`};
            });
            for (const {name, value} of reserves) {
                if (ov.style.getPropertyValue(name) !== value) ov.style.setProperty(name, value);
            }
        };
        const seen = new ResizeObserver(update);
        seen.observe(bottomBar);
        for (const c of bottomBar.children) seen.observe(c);
        for (const {el} of regions) if (el) seen.observe(el);
        window.addEventListener("resize", update);
        // The values stay between runs: the next run's first update corrects them, and a removal would restyle the
        // whole overlay twice over on every panel opened or closed.
        return () => {
            seen.disconnect();
            window.removeEventListener("resize", update);
        };
    }, [bottomBar, startOpen, endOpen, chatShown, watching, layout]);
    // A sheet flicked shut closes what it shows: the start panel (the results leave the pick's inspector), else the end.
    const closeSheet = () => {
        if (worldsPanel) setStart(null);
        else if (startShows === "inspector") setSelection(null);
        else if (startPanel) setStart(null);
        else setEnd(null);
    };

    return (
        <div
            className={"world-app" + (embedded ? " embedded" : "")}
            ref={rootRef}
            tabIndex={embedded ? -1 : undefined}
            data-follow={
                embedded
                    ? followsNamed
                        ? namedLive != null && followedIndex === namedLive.serverIndex
                            ? "live"
                            : "ghost"
                        : "none"
                    : undefined
            }
        >
            <div id="stage" ref={stageRef}>
                {cameraReady && (
                    <RealmViews
                        on3dFailed={() => setFailed3d(true)}
                        interlace={interlaced}
                        interlaceFog={interlaceFog}
                        key={realm.root}
                        realm={realm}
                        view={shownView}
                        floor={floor}
                        floorCtl={floorCtl}
                        layers={shownLayers}
                        viewOptions={viewOptions}
                        onViewOptions={setViewOptions}
                        world={markedWorld}
                        seeded={seeded}
                        epoch={epoch}
                        glide={glide}
                        isStaff={isStaff}
                        fogShown={fogShown}
                        ownAt={ownAt}
                        warm3d={hover}
                        sharedView={sharedViewRef}
                        w3dRef={w3dRef}
                        onMap={setLeaflet}
                        follow={followGoing ? followKey : null}
                        followAt={followGoing ? followHeld : null}
                        ghosts={ghosts}
                        tileMenu={playGranted ? undefined : tileMenu}
                        onFollowBreak={() => setFollowFor(null)}
                        onPick={viewPick}
                        onHoverText={setHoverText}
                        onLoading={onLoading}
                        compassHost={compassHost}
                        onCompassDoubleClick={resetCamera}
                        overlays3d={overlays3d}
                        teleportBubbles={teleportBubbles}
                        projectiles={projectiles}
                        marks={shownMarks}
                        selectedKey={selectedKey}
                        selectedFoot={selectedFoot}
                        spawnIndex={spawnIndex}
                        transports={transports.layer2d}
                        onHoverPick={onHoverPick}
                        onPressPick={onPressPick}
                        staticPickAt={transports.staticPickAt}
                        walkRoutes={walkRoutes}
                    />
                )}
            </div>
            {embedded && embedTile && (
                <div className="ov embed-ctl embed-tile">
                    <span className="chip surface mono" data-control="tile">
                        {gameTileText(gameTile(embedTile))}
                    </span>
                </div>
            )}
            {recenter && (
                <div className="ov embed-ctl">
                    <Recenter onClick={recenterTo} />
                </div>
            )}
            {/* Embedded, the view alone: none of the page's chrome is made, nor kept up behind it. */}
            {!embedded && (
                <>
                    <div className="ov ov-grid map-card-layer" data-layout={layout}>
                        {transports.card}
                    </div>
                    <div className="ov ov-grid" data-layout={layout} data-interlace={interlaced ? "" : undefined}>
                        <header className="r-top topbar surface" data-region="top">
                            <SiteBrand inApp={false} />
                            <SiteNav tab="map" inApp={false} />
                            <button
                                ref={worldButtonRef}
                                type="button"
                                className={"btn world-btn" + (start === "worlds" ? " open" : "")}
                                aria-haspopup="dialog"
                                aria-expanded={start === "worlds"}
                                data-control="world-button"
                                onClick={() => openStart(start === "worlds" ? null : "worlds")}
                            >
                                <span className={dotClass} aria-hidden="true" />
                                <b>{watching != null ? `World ${watching}` : "World"}</b>
                                {!narrow && watchedRow && <span className="realm">{watchedRow.realm.name}</span>}
                                {/* The count's place is kept while it is to come, and as it changes. */}
                                {!narrow && (
                                    <span className="count">
                                        {watchedRow?.info?.live ? (watchedFull ? FULL : watchedRow.info.players) : ""}
                                    </span>
                                )}
                                <Icon name="chev" />
                            </button>
                            {/* The character played from this page; a click follows it again. */}
                            {play.playing && (
                                <button
                                    type="button"
                                    className="btn"
                                    data-control="playing"
                                    data-state={play.playing.state.state}
                                    onClick={followPlayed}
                                >
                                    <Icon name="follow" />
                                    <b>{play.playing.name}</b>
                                </button>
                            )}
                            <div className="field search" data-control="search-field">
                                <Icon name="search" />
                                <SearchBox
                                    key={realm.root}
                                    spawns={spawns}
                                    extra={playerHits}
                                    keep={isStaff ? undefined : outsideDrawnEntry}
                                    npcDetail={isStaff ? undefined : npcLevel}
                                    onGo={onSearchGo}
                                    onMarks={setMarks}
                                    resultsHost={startShows === "search" ? resultsHost : null}
                                    onQueryChange={onSearchQuery}
                                    onTextSettled={unfoldResults}
                                    onFocus={() => {
                                        if (searchHasQuery) openStart("search");
                                    }}
                                    placeholder="Search"
                                    inputRef={searchInputRef}
                                    selectedKey={selectedKey?.replace(/^pl:/, "player:") ?? null}
                                    onEscape={() => {
                                        if (!picked) return false;
                                        setSelection(null);
                                        return true;
                                    }}
                                />
                                {hover && !narrow && <span className="kbd">/</span>}
                            </div>
                            <span className="spacer" />
                            {!narrow && viewToggle(false)}
                            {/* The site's user, a link to their account page, as the map's session has it; while signed out its Log in, the
                        site's sign-in (loginHref). */}
                            {staff ? (
                                <UserLink
                                    name={staff.username ?? "?"}
                                    on={false}
                                    inApp={false}
                                    control="account"
                                    tag={isStaff ? <span className="pill">Staff</span> : undefined}
                                />
                            ) : site ? (
                                <a className="btn hm-login" href={loginHref(site)} data-control="login">
                                    <PageIcon name="discord" />
                                    Log in
                                </a>
                            ) : (
                                <Sk className="sk-btn hm-user-wait" />
                            )}
                            {holding && (
                                <div className="topbar-progress" role="progressbar" aria-valuenow={percent}>
                                    {/* A new load's bar is a new element: it starts where it starts, never easing back. */}
                                    <i key={bar.n} style={{width: `${percent}%`}} />
                                </div>
                            )}
                        </header>
                        {!narrow && startPanel && (
                            <div className="r-start" data-region="start">
                                {startPanel}
                            </div>
                        )}
                        {!narrow && worldsPanel && worldsAt && (
                            <div
                                className="r-worlds"
                                style={
                                    {
                                        "--worlds-left": `${worldsAt.left}px`,
                                        "--worlds-top": `${worldsAt.top}px`,
                                    } as CSSProperties
                                }
                            >
                                {worldsPanel}
                            </div>
                        )}
                        <div className="r-center" data-region="center">
                            {showLoader && (
                                <div className="loader surface" role="status" data-control="loader">
                                    <h2>Loading</h2>
                                    <div className="bar">
                                        <i key={bar.n} style={{width: `${percent}%`}} />
                                    </div>
                                </div>
                            )}
                            {walkStatus && (
                                <WalkToBar status={walkStatus} onCancel={play.cancelWalk} onDismiss={play.dropWalk} />
                            )}
                            <Toasts toasts={toasts} onDismiss={dismiss} />
                        </div>
                        {/*
                  The chat box at the map's bottom left, under the start column too, and the tick graph at its bottom
                  right, under the end column too: the columns' panels stop above whichever is under them.
                */}
                        <div className="r-bottom" data-region="bottom" ref={setBottomBar}>
                            {chatShown && <WorldChat feed={chat} onPanToPlayer={panToPlayer} localToggle={isStaff} />}
                            {fogTuneShown && <FogTuner onClose={() => setFogTuneClosed(true)} />}
                            {watching != null && (
                                <div className="r-tick" data-region="tick">
                                    <TickGraph times={tickTimes} compact={layout !== "wide"} world={watchedRow?.info} />
                                </div>
                            )}
                        </div>
                        {!narrow && endPanel && (
                            <div className="r-end" data-region="end">
                                {endPanel}
                            </div>
                        )}
                        {playedSubject ? (
                            <StockGuiFor
                                key={playedSubject.id}
                                subject={playedSubject}
                                camera={shownView === "world" ? sharedViewRef : NORTH_UP}
                                flags={realmOf(realms, watching).client}
                                scale={stockScale}
                                play={play.gui}
                                playing={play.granted}
                                onCamera={onPlayCamera}
                                onScale={onPlayScale}
                                npcName={npcName}
                                scenery={playScenery}
                            />
                        ) : (
                            stockSubject && (
                                <StockGuiFor
                                    subject={stockSubject}
                                    camera={shownView === "world" ? sharedViewRef : NORTH_UP}
                                    flags={realmOf(realms, watching).client}
                                    scale={stockScale}
                                />
                            )
                        )}
                        <CameraRail
                            view={shownView}
                            compassHost={setCompassHost}
                            top={narrow && viewToggle(true)}
                            layersOpen={end === "layers"}
                            onLayers={() => openEnd(end === "layers" ? null : "layers")}
                            buttons={
                                isStaff && (
                                    <button
                                        type="button"
                                        className={"btn" + (end === "players" ? " on" : "")}
                                        aria-pressed={end === "players"}
                                        aria-label="Players"
                                        data-control="players"
                                        onClick={() => openEnd(end === "players" ? null : "players")}
                                    >
                                        <Icon name="users" />
                                    </button>
                                )
                            }
                            floor={floor}
                            onFloor={floorCtl.setterFor("chrome")}
                            onZoom={hover ? zoomBy : undefined}
                        />
                        {!footless && (
                            <footer className="r-foot foot" data-region="foot">
                                <span className="spacer" />
                                {hover && <HoverReadout store={hoverText} />}
                                {shownView === "map" && leaflet && <ScaleBar map={leaflet} />}
                            </footer>
                        )}
                        {sheetPanel && (
                            <BottomSheet
                                key={(worldsPanel ? "worlds" : startShows) ?? end ?? "sheet"}
                                onClose={closeSheet}
                            >
                                {sheetPanel}
                            </BottomSheet>
                        )}
                    </div>
                    {narrow && (
                        <div className="ov site-tabs">
                            <SiteTabBar tab="map" inApp={false} />
                        </div>
                    )}
                </>
            )}
        </div>
    );
}

/**
 * The NPC definitions as the 2D floors' spawn features carry them, for a service that serves no definitions of its
 * own; null when none load. The features carry no max hit, which is -1 here.
 */
async function defsFromSpawnFeatures(isStaff: boolean): Promise<NpcDefInfo[] | null> {
    // A public viewer is served only the public set's features.
    const set = !isStaff && (await fetchFloors()).imageSets?.includes("public") ? "public" : undefined;
    const floors = await Promise.all([0, 1, 2, 3].map((f) => fetchFloorGeoJson(f, set).catch(() => null)));
    const byId = new Map<number, NpcDefInfo>();
    for (const fc of floors) {
        for (const f of fc?.features ?? []) {
            const p = f.properties as Partial<NpcSpawnProperties> | null;
            if (p?.kind !== "npcSpawn" || p.id == null || byId.has(p.id)) continue;
            byId.set(p.id, {
                id: p.id,
                name: p.name ?? null,
                description: p.description ?? null,
                combatLevel: p.combatLevel ?? 0,
                hits: p.hits ?? 0,
                attack: p.attack ?? 0,
                strength: p.strength ?? 0,
                defense: p.defense ?? 0,
                maxHit: -1,
                attackable: p.attackable ?? false,
                aggressive: p.aggressive ?? false,
                ranged: p.ranged ?? false,
                members: p.members ?? false,
                // The features give it in ticks of 640 ms.
                respawnSeconds: Math.round((p.respawnTime ?? 0) * 0.64),
            });
        }
    }
    return byId.size > 0 ? [...byId.values()] : null;
}

/** The 2D map's scale: a 64px bar and the tiles it spans at the zoom shown. */
function ScaleBar({map}: {map: L.Map}) {
    const [zoom, setZoom] = useState(() => map.getZoom());
    useEffect(() => {
        const on = () => setZoom(map.getZoom());
        map.on("zoom", on);
        return () => {
            map.off("zoom", on);
        };
    }, [map]);
    const tiles = 64 / Math.pow(2, zoom);
    return (
        <span className="chip surface scale" data-control="scale">
            <i aria-hidden="true" />
            <span className="mono">{tiles >= 10 ? Math.round(tiles) : tiles.toFixed(1)} tiles</span>
        </span>
    );
}

/** Whether the page has painted since the component mounted. Stays true. */
function useFirstPaint(): boolean {
    const [painted, setPainted] = useState(false);
    useEffect(() => {
        let timer: ReturnType<typeof setTimeout> | undefined;
        // A frame's callbacks run before its paint; a task queued from one runs after it.
        const raf = requestAnimationFrame(() => {
            timer = setTimeout(() => setPainted(true), 0);
        });
        return () => {
            cancelAnimationFrame(raf);
            clearTimeout(timer);
        };
    }, []);
    return painted;
}

/**
 * One realm's 2D and 3D views, each mounted when first shown and kept once mounted, the one not shown hidden: never
 * built behind the other, which only doubles what the page holds. Remounted for another realm, so nothing of the
 * realm before stays, in memory or on the GPU.
 */
function RealmViews({
    on3dFailed,
    interlace,
    interlaceFog,
    realm,
    view,
    floor,
    floorCtl,
    layers,
    viewOptions,
    onViewOptions,
    world,
    seeded,
    epoch,
    glide,
    isStaff,
    fogShown,
    ownAt,
    warm3d,
    sharedView,
    w3dRef,
    onMap,
    follow,
    followAt,
    ghosts,
    tileMenu,
    onFollowBreak,
    onPick,
    onHoverText,
    onLoading,
    compassHost,
    onCompassDoubleClick,
    overlays3d,
    teleportBubbles,
    projectiles,
    marks,
    selectedKey,
    selectedFoot,
    spawnIndex,
    transports,
    onHoverPick,
    onPressPick,
    staticPickAt,
    walkRoutes,
}: {
    /** F1's interlace while the page plays, and the client's fog with it. */
    interlace: boolean;
    interlaceFog: boolean;
    /** The played character's Walk to: the route still to walk and the planner's. */
    walkRoutes: WalkToRoutes;
    /** Told once the 3D view has failed and left the page. */
    on3dFailed: () => void;
    realm: Realm;
    view: View;
    floor: number;
    floorCtl: ReturnType<typeof useFloorController>;
    layers: Layers;
    viewOptions: ViewOptions;
    onViewOptions: (v: ViewOptions) => void;
    world: WorldPools;
    seeded: boolean;
    epoch: number;
    glide: Glide;
    isStaff: boolean;
    /** Whether the 2D map draws the fog of war: for any but staff, and for staff while they tune it. */
    fogShown: boolean;
    /** Where the session's own characters stand, absolute tiles. */
    ownAt: readonly {x: number; z: number}[];
    /** Whether the 3D view, once it has been shown, keeps building behind the 2D map, so a switch back shows at once. */
    warm3d: boolean;
    sharedView: {current: SharedCamera | null};
    w3dRef: RefObject<World3DHandle | null>;
    onMap: (map: L.Map | null) => void;
    /** What the camera follows: an entity's key (`npc:<index>`, `pl:<id>`) or, for staff, a player's name. */
    follow: string | null;
    /** The tile, z absolute, the camera holds at while what it follows is out of the world. */
    followAt: {x: number; z: number} | null;
    /** Offline players the 3D view draws as ghosts. */
    ghosts: Observer[];
    /** The page's entries for a ground tile's menu in the 3D view. */
    tileMenu: TileMenu | undefined;
    onFollowBreak: () => void;
    onPick: (pick: PickedEntity | null) => void;
    onHoverText: (text: string) => void;
    onLoading: (p: ViewLoading | null) => void;
    compassHost: HTMLDivElement | null;
    onCompassDoubleClick: () => void;
    overlays3d: ReturnType<typeof overlay>[];
    /** The teleport bubbles both views draw; the 3D view's through `overlays3d`. */
    teleportBubbles: TeleportBubbles;
    /** The projectiles both views fly. */
    projectiles: WorldProjectiles;
    marks: SearchMarks;
    /** What both views draw selected: `npc:<index>` or `pl:<index>`. */
    selectedKey: string | null;
    /** The selected scenery object's tiles, z absolute. */
    selectedFoot: Footprint | null;
    /** The spawns the selected NPC's focus resolves against. */
    spawnIndex: ReadonlyMap<number, NpcSpawnInfo>;
    /** The transports' 2D layer, on whichever floor. */
    transports: TransportLayer2D;
    /** Told of what a click would pick under the pointer, with its page point, as it changes. */
    onHoverPick: (
        pick: PickedEntity | null,
        at: {x: number; y: number} | null,
        tile: {x: number; z: number} | null,
    ) => void;
    /** Told what a press would pick as it lands, ahead of the click it may end as. */
    onPressPick: (pick: PickedEntity | null) => void;
    /** What stands on a 2D tile (z absolute) with ways on that the live world does not carry. */
    staticPickAt: (x: number, z: number) => PickedEntity | null;
}) {
    // The page draws the transports itself, in both views, from the bake's public file.
    const viewLayers = useMemo(
        () => ({...layers, transports: false, bots: ghosts.length > 0}),
        [layers, ghosts.length],
    );
    const [floors, setFloors] = useState<FloorsResponse | null>(null);
    const [floorsError, setFloorsError] = useState<string | null>(null);
    useEffect(() => {
        fetchFloors().then(setFloors, (e: unknown) => setFloorsError(errorMessage(e)));
    }, []);
    const objectDefs = useObjectDefs();
    const w3dToggles = useMemo(
        () => ({...viewOptions, sight: true, clusters: false, components: false}),
        [viewOptions],
    );
    // Where the public set of floor images carries the blank, the map draws only its label over them.
    const publicImages = !isStaff && floors?.imageSets?.includes("public") === true;
    const hover2d = useCallback(
        (at: L.LatLng | null) => {
            if (!at || !floors) {
                onHoverText("");
                return;
            }
            const x = Math.floor(floors.width - at.lng);
            const z = Math.floor(at.lat);
            onHoverText(`x ${x} z ${floor * floors.floorHeight + z} · ${FLOOR_NAME[floor]}`);
        },
        [floors, floor, onHoverText],
    );
    // The 3D view reports its loading only while it is the view shown.
    useEffect(() => {
        if (view !== "world") onLoading(null);
    }, [view, onLoading]);
    useEffect(() => () => onLoading(null), [onLoading]);
    const [mapWanted, setMapWanted] = useState(view === "map" || !realm.baked);
    if (view === "map" && !mapWanted) setMapWanted(true);
    // The 3D view mounts after the page's first paint: its set-up, the WebGL context first, would hold it back.
    const firstPainted = useFirstPaint();
    const [mount3d, setMount3d] = useState(false);
    if (!mount3d && realm.baked && firstPainted && view === "world") setMount3d(true);

    return (
        <>
            {floorsError && (view === "map" || !realm.baked) && (
                <div className="stage-error" role="alert">
                    The map can&apos;t load: {floorsError}
                </div>
            )}
            {floors && mapWanted && (
                <div id="map" className={view === "map" ? "view-shown" : "view-hidden"}>
                    <WorldMap
                        floors={floors}
                        floor={floor}
                        layers={viewLayers}
                        world={world}
                        active={view === "map"}
                        sharedView={sharedView}
                        writeUrl={false}
                        zoomControl={false}
                        onMap={onMap}
                        imageSet={publicImages ? "public" : undefined}
                        hiddenBox={isStaff ? null : (floors.hidden ?? EVERY_TILE)}
                        plainLabels={!isStaff}
                        bots={ghosts}
                        objectDefs={objectDefs}
                        selectedBot={null}
                        onSelectBot={(name) =>
                            onPick({kind: "bot", name, npcId: null, serverIndex: null, inCombat: false})
                        }
                        followBot={false}
                        followAt={followAt ?? null}
                        followKey={follow}
                        onFollowBreak={onFollowBreak}
                        focusBot={0}
                        panTarget={null}
                        onFloorChange={floorCtl.setterFor("map")}
                        onHover={hover2d}
                        onPickTile={onPick}
                        onHoverPick={onHoverPick}
                        onPressPick={onPressPick}
                        staticPickAt={staticPickAt}
                        glide={glide}
                        overlays={(ctx) => (
                            <>
                                {fogShown && floors.hidden && (
                                    <WildernessFog
                                        width={ctx.width}
                                        tiles={floors.hidden}
                                        floor={ctx.floor}
                                        sight={ownAt}
                                    />
                                )}
                                <WildernessLevels width={ctx.width} />
                                <SightLines width={ctx.width} floor={ctx.floor} at={ownAt} />
                                {!isStaff && floors.hidden && (
                                    <WildernessLabel width={ctx.width} tiles={floors.hidden} />
                                )}
                                <Transports2D
                                    {...transports}
                                    floor={ctx.floor}
                                    width={ctx.width}
                                    floorHeight={ctx.floorHeight}
                                />
                                <SearchMarks2D
                                    marks={marks}
                                    width={ctx.width}
                                    floorHeight={ctx.floorHeight}
                                    floor={ctx.floor}
                                />
                                <WalkToRoute2D
                                    routes={walkRoutes}
                                    width={ctx.width}
                                    floorHeight={ctx.floorHeight}
                                    floor={ctx.floor}
                                />
                                <ActionBubbles2D
                                    players={ctx.players}
                                    width={ctx.width}
                                    floorHeight={ctx.floorHeight}
                                    floor={ctx.floor}
                                    radius={playerRadiusPx}
                                    glide={glide}
                                    worldTick={world.tick ?? null}
                                />
                                <TeleportBubbles2D
                                    store={teleportBubbles}
                                    width={ctx.width}
                                    floorHeight={ctx.floorHeight}
                                    floor={ctx.floor}
                                />
                                <Projectiles2D
                                    store={projectiles}
                                    players={ctx.players}
                                    npcs={ctx.npcs}
                                    width={ctx.width}
                                    floorHeight={ctx.floorHeight}
                                    floor={ctx.floor}
                                    glide={glide}
                                />
                                <SelectionRing2D
                                    selectedKey={selectedKey}
                                    foot={selectedFoot}
                                    npcs={ctx.npcs}
                                    players={ctx.players}
                                    spawnIndex={spawnIndex}
                                    width={ctx.width}
                                    floorHeight={ctx.floorHeight}
                                    floor={ctx.floor}
                                />
                            </>
                        )}
                    />
                </div>
            )}
            {mount3d && (
                <div id="world3d-view" className={view === "world" ? "view-shown" : "view-hidden"}>
                    <ViewBoundary onError={on3dFailed}>
                        <World3DView
                            ref={w3dRef}
                            interlace={interlace}
                            interlaceFog={interlaceFog}
                            visible={view === "world"}
                            toolbar={false}
                            writeUrl={false}
                            sharedView={sharedView}
                            observers={ghosts}
                            tileMenu={tileMenu}
                            world={world}
                            worldReady={seeded}
                            floorIndex={floor}
                            onFloorIndexChange={floorCtl.setterFor("world")}
                            toggles={w3dToggles}
                            onTogglesChange={({roofs, tags, below}) =>
                                onViewOptions({...viewOptions, roofs, tags, below})
                            }
                            follow={follow}
                            followTile={followAt}
                            onFollowBreak={onFollowBreak}
                            onPickEntity={onPick}
                            layers={viewLayers}
                            tickMs={glide.tickMs}
                            stepTiles={glide.stepTiles}
                            entitiesEpoch={epoch}
                            overlays={overlays3d}
                            route={walkRoutes.route}
                            plan={walkRoutes.plan}
                            projectiles={projectiles}
                            onLoading={onLoading}
                            onHoverText={onHoverText}
                            onHoverPick={onHoverPick}
                            onPressPick={onPressPick}
                            compassHost={compassHost}
                            onCompassDoubleClick={onCompassDoubleClick}
                            spawnsHiddenIn={isStaff ? null : (floors?.hidden ?? EVERY_TILE)}
                            selectedKey={selectedKey}
                            plainLabels={!isStaff}
                            barsAfterHits
                            warm={warm3d}
                        />
                    </ViewBoundary>
                </div>
            )}
        </>
    );
}

/** A string held outside React's state, read by the components that show it. */
interface TextStore {
    get: () => string;
    set: (text: string) => void;
    subscribe: (changed: () => void) => () => void;
}

function textStore(): TextStore {
    let text = "";
    const listeners = new Set<() => void>();
    return {
        get: () => text,
        set: (next) => {
            if (next === text) return;
            text = next;
            for (const l of listeners) l();
        },
        subscribe: (changed) => {
            listeners.add(changed);
            return () => {
                listeners.delete(changed);
            };
        },
    };
}

/** The tile under the pointer, as the shown view reports it. */
function HoverReadout({store}: {store: TextStore}) {
    const text = useSyncExternalStore(store.subscribe, store.get);
    return text ? (
        <span className="chip surface mono" data-control="coords">
            {text}
        </span>
    ) : null;
}

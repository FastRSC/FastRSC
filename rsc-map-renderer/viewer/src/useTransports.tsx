import {type ReactNode, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState} from "react";
import type {NpcSpawnInfo} from "./api";
import {type CardBox} from "./cardPlace";
import {footprint} from "./footprint";
import {liveWallsKey, withLiveWalls} from "./liveDoors";
import {selectionOf} from "./npcFocus";
import type {PickedEntity} from "./picked";
import {RouteCard} from "./RouteRows";
import {boxMoved, cardAround, nearestSide, tilesBox} from "./transportCard";
import {
    type BoundaryAt,
    dotsToDraw,
    npcOwnerTiles,
    type OwnedRoute,
    ownerKeyOf,
    ownerPick,
    ownerTiles,
    type TransportDot,
    type TransportOwners,
    transportOwners,
} from "./transportOwners";
import {fetchTransports, type LitRoute, type TransportPlace, type TransportRoute} from "./transportPlaces";
import {useObjectDefs} from "./useObjectDefs";
import {fetchDoorData} from "./World3DDoors";
import {overlay} from "./World3DOverlays";
import {transportsOverlay} from "./World3DTransports";

const FLOOR_TILES = 944;
const NO_PLACES: TransportPlace[] = [];
const NO_WALLS: readonly BoundaryAt[] = [];

/** The boundaries transports may be set in, and every boundary's name. */
export interface TransportDoors {
    /** The boundaries a player can work, doors and gates, z absolute: a bare wall holds no transport. */
    walls: readonly BoundaryAt[];
    names: ReadonlyMap<number, string>;
}

/**
 * The bake's doors and gates; null while they load, and for good when they cannot. `root` names the assets in use: a
 * new one drops the old root's doors and fetches its own.
 */
export function useTransportDoors(root: string): TransportDoors | null {
    const [doorsOf, setDoorsOf] = useState<{root: string; doors: TransportDoors} | null>(null);
    useEffect(() => {
        let alive = true;
        void fetchDoorData().then((d) => {
            if (!alive || !d) return;
            const walls = d.boundaries
                .filter((b) => d.defs.get(b.id)?.cmd1 != null)
                .map((b) => ({id: b.id, x: b.x, z: b.z + b.floor * FLOOR_TILES, dir: b.dir}));
            setDoorsOf({root, doors: {walls, names: new Map([...d.defs.values()].map((def) => [def.id, def.name]))}});
        });
        return () => {
            alive = false;
        };
    }, [root]);
    return doorsOf?.root === root ? doorsOf.doors : null;
}

/** What a 2D map's transport layer draws and whom it tells, apart from the map's floor and size. */
export interface TransportLayer2D {
    dots: readonly TransportDot[];
    /** The dots ringed, by owner key (all its dots) or a dot's id (that one): the hovered and the selected. */
    emphasised: readonly string[];
    lit: LitRoute | null;
    onPick: (dot: TransportDot) => void;
    onHover: (dot: TransportDot | null) => void;
    /** Told how to find where a point (tiles, z absolute) is on the map, in its container's pixels. */
    onProject?: (f: ((x: number, z: number) => {x: number; y: number} | null) | null) => void;
}

/** A way on picked from a thing's rows: which, where it lands, and what selecting its owner takes. */
export interface PickedRoute {
    lit: LitRoute;
    landing: TransportRoute;
    /** The pick of the route's owner, to be selected with the route; null when that owner is the one selected. */
    select: PickedEntity | null;
}

/** What {@link useTransports} is shown and told. */
export interface TransportsOptions {
    /** The assets in use: a new root drops the old one's transports and fetches its own. */
    root: string;
    /** The view shown: the 2D map or the 3D view, whose projection places the card. */
    view: "2d" | "3d";
    /** The shown view's element, whose top left corner the view's projection counts from; null while there is none. */
    viewElement: () => Element | null;
    /** Whether every transport is drawn, as with their layer on, rather than those hovered or selected alone. */
    overview: boolean;
    /** The NPC spawns shown, by server index: an NPC's places are its spawn's. */
    spawns: ReadonlyMap<number, NpcSpawnInfo>;
    /** The NPCs in the world now, z absolute. */
    npcs: Iterable<{serverIndex: number; x: number; z: number}>;
    doors: TransportDoors | null;
    /**
     * The live boundaries (`WorldPools.wallObjects`, z absolute): a door's owner of transports is the boundary standing
     * there now, an opened door its open one.
     */
    liveWalls?: readonly {id: number; x: number; z: number; dir?: number | null}[];
    /** Whether the pointer can hover: without, no card opens, and a click picks only what it lands on. */
    canHover: boolean;
    /**
     * The owner key ({@link ownerKeyOf}) of what is selected; null for nothing, or a thing that owns none. A card stays
     * open only while it names the card's owner.
     */
    selectedOwner: string | null;
    /** The way on the selection carries, drawn lit while no row is hovered. */
    selectedRoute: LitRoute | null;
    /**
     * Selects what a click picked, or nothing for null. The card a click opens closes again unless what it picked
     * becomes `selectedOwner`. A new one redraws the marks: keep it stable while the selection is.
     */
    pick: (p: PickedEntity | null) => void;
    /** A new one redraws the marks: keep it stable while the selection is. */
    onPickRoute: (picked: PickedRoute) => void;
    /** Told once when the transports cannot load for a root; the latest one given is called. */
    onLoadError?: () => void;
}

/** What {@link useTransports} hands its host to draw and to wire into its views, its inspector and its page. */
export interface Transports {
    places: readonly TransportPlace[];
    owners: TransportOwners;
    /** The 2D map's transport layer, but the map's floor and size. */
    layer2d: TransportLayer2D;
    /** The 3D view's overlay entry, `transports`, for its overlays. */
    overlay3d: ReturnType<typeof overlay>;
    /** Both views' `onHoverPick`: what the pointer is over lights its owner's dots, and the side of a door it is on. */
    onHoverPick: (
        p: PickedEntity | null,
        at: {x: number; y: number} | null,
        tile: {x: number; z: number} | null,
    ) => void;
    /** The 2D map's `staticPickAt`: what stands on a tile (z absolute) with ways on that the live world does not carry. */
    staticPickAt: (x: number, z: number) => PickedEntity | null;
    /** Both views' `onPick`: selects what was clicked, or what the pointer lit there, and opens its card. */
    onPickInView: (p: PickedEntity | null) => void;
    /** The selection's ways on, for its inspector. */
    routes: readonly OwnedRoute[];
    /** The way on drawn lit: the row hovered, else the selection's. */
    lit: LitRoute | null;
    onHoverRoute: (route: LitRoute | null) => void;
    /** Picks a way on from a row: tells `onPickRoute` and lets go of the row's light. */
    pickRoute: (lit: LitRoute) => void;
    /** The card of ways on beside what was last clicked, null while none is open; it goes in a layer over the views. */
    card: ReactNode;
}

/** What the pointer is over that has ways on, by owner key. */
interface Hovered {
    owner: string;
    /** The one dot of the owner's the pointer is on, which alone is lit: a side of a door. */
    dot?: string;
}

/** Where a view draws a point (tiles, z absolute), in its own pixels. */
type Projector = (x: number, z: number) => {x: number; y: number} | null;

const ownedRoutes = (owners: TransportOwners, key: string | null): OwnedRoute[] =>
    (key != null ? (owners.placesOf.get(key) ?? []) : []).flatMap((place) =>
        place.routes.map((route, index) => ({place, index, route})),
    );

/**
 * The bake's transports as one piece: the places, what each is a property of, the dots both views draw and ring, the
 * route lit, and a card of an owner's ways on that a click opens beside it. The card closes on Escape, on a press
 * anywhere but on it, when another owner is selected, and when its owner moves on the page (the camera moved).
 */
export function useTransports(o: TransportsOptions): Transports {
    const {root, view, viewElement, overview, spawns, npcs, doors, canHover, selectedOwner, selectedRoute} = o;
    const {pick, onPickRoute, onLoadError} = o;
    const loadErrorRef = useRef(onLoadError);
    useEffect(() => {
        loadErrorRef.current = onLoadError;
    }, [onLoadError]);
    const [placesOf, setPlacesOf] = useState<{root: string; places: TransportPlace[]} | null>(null);
    useEffect(() => {
        let alive = true;
        fetchTransports().then(
            (places) => alive && setPlacesOf({root, places}),
            () => alive && loadErrorRef.current?.(),
        );
        return () => {
            alive = false;
        };
    }, [root]);
    const places = placesOf?.root === root ? placesOf.places : NO_PLACES;
    const objectDefs = useObjectDefs();
    const footOf = useCallback(
        (id: number, x: number, z: number, dir: number) => {
            const def = objectDefs.get(id);
            return footprint(x, z, dir, def?.w ?? 1, def?.h ?? 1);
        },
        [objectDefs],
    );
    const liveWalls = o.liveWalls ?? NO_WALLS;
    const liveKey = liveWallsKey(doors?.walls ?? NO_WALLS, liveWalls);
    const walls = useMemo(
        () => withLiveWalls(doors?.walls ?? NO_WALLS, liveWalls),
        // eslint-disable-next-line react-hooks/exhaustive-deps -- keyed on what the live rows change, not on their array, which a host makes anew at each update
        [doors, liveKey],
    );
    const owners = useMemo(
        () => transportOwners(places, spawns.values(), walls, footOf),
        [places, spawns, walls, footOf],
    );
    // The pick of the thing a transport place is a property of: its object, NPC, boundary, or the place alone.
    const ownerPickOf = useCallback(
        (t: TransportPlace): PickedEntity | null => {
            const owner = owners.ownerOf.get(t.key);
            return owner
                ? ownerPick(
                      owner,
                      (kind, id) => (kind === "object" ? objectDefs.get(id)?.name : doors?.names.get(id)) ?? t.title,
                      footOf,
                  )
                : null;
        },
        [owners, objectDefs, doors, footOf],
    );
    const pickPlace = useCallback(
        (t: TransportPlace) => {
            const p = ownerPickOf(t);
            if (p) pick(p);
        },
        [ownerPickOf, pick],
    );
    // The things with ways on that the 2D map's live world does not carry (scenery, boundaries, bare places), by tile:
    // a click or hover there is on them, as in 3D.
    const staticOwners = useMemo(() => ownerTiles(owners, footOf), [owners, footOf]);
    const npcOwners = useMemo(() => npcOwnerTiles(owners, npcs), [owners, npcs]);
    const staticPickAt = useCallback(
        (x: number, z: number) => {
            const p = staticOwners.get(`${x},${z}`);
            return p ? ownerPickOf(p) : null;
        },
        [staticOwners, ownerPickOf],
    );
    // What the pointer is over that has ways on, as each source says: the view's pick under it, and a transport dot.
    // A dot over its thing wins; either holds the owner while the other has nothing to say.
    const [pickHover, setPickHover] = useState<Hovered | null>(null);
    const [dotHover, setDotHover] = useState<Hovered | null>(null);
    const hovered = dotHover ?? pickHover;
    const hoverOwner = hovered?.owner ?? null;
    const [hoverRoute, setHoverRoute] = useState<LitRoute | null>(null);
    const owned = useCallback((key: string | null) => (key != null && owners.placesOf.has(key) ? key : null), [owners]);
    // What the pointer rests on: the thing a click would pick, when it has ways on, else whatever with ways on covers
    // the tile under it (an NPC's tile, an object's whole footprint, both tiles of a door, a bare place's tile), as
    // its dot's own hover would. Over a two-sided crossing, the side the pointer is on or nearer alone, as that side's
    // dot's own hover lights it.
    const onHoverPick = useCallback(
        (p: PickedEntity | null, _at: {x: number; y: number} | null, tile: {x: number; z: number} | null) => {
            const sel = p ? selectionOf(p, spawns) : null;
            const t = tile ? `${tile.x},${tile.z}` : null;
            const onTile = t != null ? staticOwners.get(t) : undefined;
            const key =
                owned(ownerKeyOf(sel)) ??
                (t != null ? npcOwners.get(t) : undefined) ??
                (onTile ? owners.ownerOf.get(onTile.key)?.key : undefined) ??
                null;
            const side = key != null && tile ? nearestSide(owners.dotsOf.get(key) ?? [], tile) : null;
            setPickHover(key == null ? null : side ? {owner: key, dot: side.id} : {owner: key});
        },
        [spawns, owned, staticOwners, npcOwners, owners],
    );
    const onHoverDot = useCallback(
        (d: TransportDot | null) => {
            const key = owned(d?.key ?? null);
            setDotHover(key != null && d ? {owner: key, dot: d.id} : null);
        },
        [owned],
    );
    // Where each view draws a point, as its transports layer tells.
    const [project2d, setProject2d] = useState<Projector | null>(null);
    const [project3d, setProject3d] = useState<Projector | null>(null);
    const onProject2d = useCallback((f: Projector | null) => setProject2d(() => f), []);
    const onProject3d = useCallback((f: Projector | null) => setProject3d(() => f), []);
    // The box on the page that an owner's tiles (an NPC's where it stands, else its dots' and its footprint's) take in
    // the shown view; null for none.
    const ownerBox = useCallback(
        (key: string): CardBox | null => {
            const project = view === "3d" ? project3d : project2d;
            const place = owners.placesOf.get(key)?.[0];
            const el = viewElement();
            if (!project || !place || !el) return null;
            const standing = [...npcOwners].filter(([, k]) => k === key).map(([t]) => t.split(",").map(Number));
            const tiles: {x: number; z: number}[] =
                standing.length > 0 ? standing.map(([x, z]) => ({x, z})) : [...(owners.dotsOf.get(key) ?? [])];
            const foot = ownerPickOf(place)?.foot;
            if (foot) tiles.push({x: foot.x0, z: foot.z0}, {x: foot.x1, z: foot.z1});
            return tilesBox(tiles, project, el.getBoundingClientRect());
        },
        [view, viewElement, project2d, project3d, owners, npcOwners, ownerPickOf],
    );
    // The card of the owner last clicked, beside it and where it was clicked, and its box then.
    const [card, setCard] = useState<{owner: string; at: CardBox | null; box: CardBox | null} | null>(null);
    const pressRef = useRef<{x: number; y: number} | null>(null);
    useEffect(() => {
        const down = (e: PointerEvent) => {
            pressRef.current = {x: e.clientX, y: e.clientY};
            if (!(e.target instanceof Element && e.target.closest("[data-control=route-card]"))) setCard(null);
        };
        const key = (e: KeyboardEvent) => {
            if (e.key === "Escape") setCard(null);
        };
        window.addEventListener("pointerdown", down, true);
        window.addEventListener("keydown", key);
        return () => {
            window.removeEventListener("pointerdown", down, true);
            window.removeEventListener("keydown", key);
        };
    }, []);
    // A card shows beside the pointer: a touch's selection has the inspector alone. Where is found before it is painted.
    const openCard = useCallback(
        (key: string | null) => {
            if (canHover && key != null && owners.placesOf.has(key)) setCard({owner: key, at: null, box: null});
        },
        [canHover, owners],
    );
    useLayoutEffect(() => {
        const press = pressRef.current;
        if (!card || card.at || !press) return;
        const box = ownerBox(card.owner);
        setCard({owner: card.owner, box, at: cardAround(box, press)});
    }, [card, ownerBox]);
    // A route lit from the card's rows lets go as the card goes, whatever took it away.
    const [cardWas, setCardWas] = useState(card);
    if (cardWas !== card) {
        setCardWas(card);
        if (cardWas?.at && !card) setHoverRoute(null);
    }
    const ownerBoxRef = useRef(ownerBox);
    useEffect(() => {
        ownerBoxRef.current = ownerBox;
    }, [ownerBox]);
    useEffect(() => {
        const was = card?.box;
        if (!card || !was) return;
        let frame = 0;
        const check = () => {
            if (boxMoved(was, ownerBoxRef.current(card.owner))) setCard(null);
            else frame = requestAnimationFrame(check);
        };
        frame = requestAnimationFrame(check);
        return () => cancelAnimationFrame(frame);
    }, [card]);
    const pickDot = useCallback(
        (d: TransportDot) => {
            pickPlace(d.places[0]);
            openCard(d.key);
        },
        [pickPlace, openCard],
    );
    // A click in a view that picks nothing, where the pointer lights a thing with ways on (the ground by a door in
    // 3D), picks that thing, so what a hover lights a click opens. A touch leaves no hover behind to be trusted.
    const onPickInView = useCallback(
        (p: PickedEntity | null) => {
            const place = p == null && canHover && pickHover ? owners.placesOf.get(pickHover.owner)?.[0] : undefined;
            const picked = place ? ownerPickOf(place) : p;
            pick(picked);
            openCard(ownerKeyOf(picked ? selectionOf(picked, spawns) : null));
        },
        [pick, canHover, pickHover, owners, ownerPickOf, openCard, spawns],
    );
    // A lit row taken away with the selection's owner lets go of its light.
    const [ownerWas, setOwnerWas] = useState(selectedOwner);
    if (ownerWas !== selectedOwner) {
        setOwnerWas(selectedOwner);
        setHoverRoute(null);
    }
    if (card && card.owner !== selectedOwner) setCard(null);
    const routes = useMemo(() => ownedRoutes(owners, selectedOwner), [owners, selectedOwner]);
    // The dots ringed: what the pointer has settled on, and what is selected; one ring style for both.
    // A dot under the pointer is lit alone; a thing under it, all its dots.
    const hoverDot = hovered?.dot ?? null;
    const emphasised = useMemo(
        () => [hoverDot ?? hoverOwner, selectedOwner].filter((k): k is string => k != null),
        [hoverDot, hoverOwner, selectedOwner],
    );
    const lit = hoverRoute ?? selectedRoute ?? null;
    const pickRoute = useCallback(
        (l: LitRoute) => {
            const place = places.find((p) => p.key === l.place);
            const landing = place?.routes.at(l.route);
            if (!place || !landing) return;
            const selected = owners.ownerOf.get(place.key)?.key === selectedOwner;
            onPickRoute({lit: l, landing, select: selected ? null : ownerPickOf(place)});
            setHoverRoute(null);
        },
        [places, owners, selectedOwner, ownerPickOf, onPickRoute],
    );
    // Every dot with the layer on, else those of what is hovered (the side alone of a crossing's side hovered) or
    // selected.
    const dots = useMemo(
        () => dotsToDraw(owners, overview, [hoverDot ?? hoverOwner, selectedOwner]),
        [overview, hoverDot, hoverOwner, selectedOwner, owners],
    );
    const layer2d = useMemo(
        (): TransportLayer2D => ({dots, emphasised, lit, onPick: pickDot, onHover: onHoverDot, onProject: onProject2d}),
        [dots, emphasised, lit, pickDot, onHoverDot, onProject2d],
    );
    const transports3d = useMemo(() => transportsOverlay(), []);
    const overlay3d = useMemo(
        () =>
            overlay("transports", transports3d, {
                dots,
                emphasised,
                lit,
                onPick: pickDot,
                onHover: onHoverDot,
                onProject: onProject3d,
            }),
        [transports3d, dots, emphasised, lit, pickDot, onHoverDot, onProject3d],
    );
    const cardRoutes = useMemo(() => (card ? ownedRoutes(owners, card.owner) : []), [card, owners]);
    const cardNode = card?.at ? (
        <RouteCard
            routes={cardRoutes}
            at={card.at}
            lit={lit}
            onHoverRoute={setHoverRoute}
            onPickRoute={(l) => {
                setCard(null);
                pickRoute(l);
            }}
        />
    ) : null;
    return {
        places,
        owners,
        layer2d,
        overlay3d,
        onHoverPick,
        staticPickAt,
        onPickInView,
        routes,
        lit,
        onHoverRoute: setHoverRoute,
        pickRoute,
        card: cardNode,
    };
}

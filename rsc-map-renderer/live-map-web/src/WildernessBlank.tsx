import {useEffect, useMemo, useRef, useState} from "react";
import L from "leaflet";
import {Marker, Pane, Polyline, useMap} from "react-leaflet";
import {
    fetchSpriteSheet,
    type HiddenTiles,
    sightOutlines,
    spriteCss,
    WILDERNESS_LINE_X,
    wildernessLevelEdges,
    wildernessStrideFor,
} from "@rsc-map-renderer/world3d";
import {useFogLook} from "./Clouds2D";

// The word under the client's PK skull, once the sprite sheet gives it; the word alone until then.
function labelIcon(skullCss: string | null): L.DivIcon {
    const skull = skullCss ? `<i class="wilderness-skull" style="${skullCss}"></i>` : "";
    return L.divIcon({className: "wilderness-label", html: `<span>${skull}<b>Wilderness</b></span>`, iconSize: [0, 0]});
}

/** The label's type size as a share of the blank's height on screen, and its bounds in pixels. */
const LABEL_SHARE = 0.055;
const LABEL_MIN_PX = 11;
const LABEL_MAX_PX = 56;
function blankBounds(width: number, tiles: HiddenTiles): L.LatLngBounds {
    const {x0, x1, z0, z1} = tiles;
    // A tile x spans [width - x - 1, width - x] east to west, a floor-local z [z, z + 1].
    return L.latLngBounds([z0, width - x1 - 1], [z1 + 1, width - x0]);
}

const LEVEL_LINE: L.PolylineOptions = {color: "#d94a4a", weight: 1, interactive: false};

/** How far in from the map's left edge a level's label stands, in pixels. */
const LEVEL_INSET_PX = 16;

/**
 * A line along each wilderness level's southern edge, every `wildernessStrideFor` levels at the map's zoom, with its
 * level by the map's left edge (or the line's end, past it), as the 3D view draws them; on every floor alike, as the
 * server's rule is.
 */
export function WildernessLevels({width}: {width: number}) {
    const map = useMap();
    const look = useFogLook();
    const [view, setView] = useState(() => ({zoom: map.getZoom(), west: map.getBounds().getWest()}));
    useEffect(() => {
        let frame = 0;
        const on = () => {
            cancelAnimationFrame(frame);
            frame = requestAnimationFrame(() => setView({zoom: map.getZoom(), west: map.getBounds().getWest()}));
        };
        map.on("move zoom resize viewreset", on);
        // The map may have moved between the first render and this subscription.
        on();
        return () => {
            cancelAnimationFrame(frame);
            map.off("move zoom resize viewreset", on);
        };
    }, [map]);
    const edges = useMemo(() => wildernessLevelEdges(wildernessStrideFor(Math.pow(2, view.zoom))), [view.zoom]);
    const east = width - WILDERNESS_LINE_X.east - 0.5;
    const west = width - WILDERNESS_LINE_X.west - 0.5;
    const labelLng = Math.min(east, Math.max(west, view.west + LEVEL_INSET_PX / Math.pow(2, view.zoom)));
    return (
        <Pane name="wildernessLevelsPane" style={{zIndex: 310, pointerEvents: "none"}}>
            {edges.map((e) => (
                <Polyline
                    key={e.level}
                    positions={[
                        [e.z + 0.5, west],
                        [e.z + 0.5, east],
                    ]}
                    pathOptions={{...LEVEL_LINE, opacity: look.lineOpacity}}
                    pane="wildernessLevelsPane"
                />
            ))}
            {edges.map((e) => (
                <Marker
                    key={`l${e.level}`}
                    position={[e.z + 0.5, labelLng]}
                    icon={levelIcon(e.level)}
                    interactive={false}
                    keyboard={false}
                    pane="wildernessLevelsPane"
                />
            ))}
        </Pane>
    );
}

const LEVEL_ICONS = new Map<number, L.DivIcon>();
function levelIcon(level: number): L.DivIcon {
    let icon = LEVEL_ICONS.get(level);
    if (!icon) {
        icon = L.divIcon({className: "wild-level", html: `<span>${level}</span>`, iconSize: [0, 0]});
        LEVEL_ICONS.set(level, icon);
    }
    return icon;
}

const MOB_SIGHT: L.PolylineOptions = {color: "#9fd8ff", weight: 2, opacity: 0.75, interactive: false};
const GROUND_SIGHT: L.PolylineOptions = {color: "#9fd8ff", weight: 1.5, opacity: 0.35, interactive: false};

/**
 * Round each character of `at` on the floor shown (absolute tiles), its view as the server streams it, as the 3D view
 * draws a bot's: the circle within which it sees players and NPCs, and the fainter box within which it sees ground
 * items and scenery, each the union of the characters'.
 */
export function SightLines({width, floor, at}: {width: number; floor: number; at: readonly {x: number; z: number}[]}) {
    const key = at.map((p) => `${p.x},${p.z}`).join(";");
    const lines = useMemo(() => {
        const here = at.filter((p) => Math.floor(p.z / 944) === floor).map((p) => ({x: p.x, z: p.z % 944}));
        const o = sightOutlines(here);
        const ll = (c: {pts: {x: number; z: number}[]; closed: boolean}): L.LatLngTuple[] => {
            const pts = c.pts.map((p): L.LatLngTuple => [p.z + 0.5, width - p.x - 0.5]);
            return c.closed && pts.length > 0 ? [...pts, pts[0]] : pts;
        };
        return {mob: o.mob.map(ll), ground: o.ground.map(ll)};
        // The key stands for the tiles.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [key, floor, width]);
    return (
        <Pane name="sightPane" style={{zIndex: 320, pointerEvents: "none"}}>
            {lines.ground.map((p, i) => (
                <Polyline key={`g${i}`} positions={p} pathOptions={GROUND_SIGHT} pane="sightPane" />
            ))}
            {lines.mob.map((p, i) => (
                <Polyline key={`m${i}`} positions={p} pathOptions={MOB_SIGHT} pane="sightPane" />
            ))}
        </Pane>
    );
}

/**
 * The blank's label, in a pane above everything the map draws, whether the blank is drawn by {@link WildernessBlank}
 * or baked into the floor images: the word under the client's PK skull, pinned to the blank's middle, so it moves with the map like any feature of it. Its
 * type grows and shrinks with the zoom, within bounds.
 */
export function WildernessLabel({width, tiles}: {width: number; tiles: HiddenTiles}) {
    const map = useMap();
    const middle = useMemo(() => blankBounds(width, tiles).getCenter(), [width, tiles]);
    const markerRef = useRef<L.Marker>(null);
    const [skull, setSkull] = useState<string | null>(null);
    useEffect(() => {
        let alive = true;
        fetchSpriteSheet().then(
            (sheet) => alive && setSkull(spriteCss(sheet, "skull", 1.6)),
            () => undefined,
        );
        return () => {
            alive = false;
        };
    }, []);
    const icon = useMemo(() => labelIcon(skull), [skull]);
    const size = useMemo(() => {
        const blankRows = tiles.z1 - tiles.z0 + 1;
        return () => {
            const el = markerRef.current?.getElement();
            if (!el) return;
            // One tile is 2^zoom pixels in the map's simple CRS.
            const px = blankRows * Math.pow(2, map.getZoom()) * LABEL_SHARE;
            el.style.setProperty(
                "--wild-label-px",
                `${Math.max(LABEL_MIN_PX, Math.min(LABEL_MAX_PX, px)).toFixed(1)}px`,
            );
        };
    }, [map, tiles]);
    // A new icon is a new element, without the size the last one was given.
    useEffect(() => size(), [icon, size]);
    useEffect(() => {
        size();
        map.on("zoom zoomend", size);
        return () => {
            map.off("zoom zoomend", size);
        };
    }, [map, size]);
    return (
        <Pane name="wildernessLabelPane" style={{zIndex: 660, pointerEvents: "none"}}>
            <Marker
                ref={markerRef}
                position={middle}
                icon={icon}
                interactive={false}
                keyboard={false}
                pane="wildernessLabelPane"
                eventHandlers={{add: size}}
            />
        </Pane>
    );
}

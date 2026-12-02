import "leaflet/dist/leaflet.css";
import {useEffect, useMemo, useRef, useState} from "react";
import {MapContainer, Pane, useMap} from "react-leaflet";
import type {MapEntity} from "@livemap/api";
import {NORTH_UP_SIMPLE_CRS, tileCenter} from "@livemap/coords";
import {FloorImageLayer} from "@livemap/FloorImageLayer";
import {type DotStyle, type Glide, GlidingDots} from "@livemap/GlidingDots";
import {floorImage, floorWalls, floorWallsFill, type Floors, type RealmShot} from "./api";
import {nextShots, shotFaded, type Shots, type ShotView} from "./logic";
import {floorsOf} from "./realmWarm";
import {SkFill} from "./Skeleton";

/**
 * The 2D map's player dot, as its players layer draws one (live-map-web WorldMap.tsx:280, :312, PLAYER_DOT and
 * PLAYER_PIXEL_RADIUS, private to it): the same layer ({@link GlidingDots}) draws them here.
 */
const PLAYER_DOT: DotStyle = {stroke: "#0d1117", weight: 1, fill: "#ff9e64", fillOpacity: 0.9};
const PLAYER_RADIUS_PX = 5;
/**
 * A shot of a busy place: about 100 tiles across a card, its players' dots apart (below the map's tile-size dots). The
 * website's boxes are as big as the widest view at this zoom (RealmShot.java).
 */
const SPOT_ZOOM = 2.2;
/** The longest the next shot is given to load before it fades in over the shown one: it fades once its images have. */
const LOAD_MS = 900;
/** Moves are placed, never glided: the dots are the realm's players in no order, with nothing to pair one with the last. */
const NO_GLIDE: Glide = {tickMs: 640, stepTiles: 0, epoch: 0};

/** The decorative motions of the map follow the reader's setting (live-map-web Clouds2D.tsx:38). */
const reducedMotion = (): boolean =>
    typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

interface Shot {
    lat: number;
    lng: number;
    zoom: number;
}

function View({shot}: {shot: Shot}) {
    const map = useMap();
    useEffect(() => {
        map.setView([shot.lat, shot.lng], shot.zoom, {animate: false});
    }, [map, shot]);
    return null;
}

/** The players' dots, `[x, z, …]`, of which the map shows those in its view. */
function Dots({floors, floor, players}: {floors: Floors; floor: number; players: readonly number[]}) {
    const entities = useMemo<MapEntity[]>(() => {
        const out: MapEntity[] = [];
        for (let i = 0; i + 1 < players.length; i += 2) {
            out.push({serverIndex: i / 2, id: 0, name: null, x: players[i], z: players[i + 1], inCombat: false});
        }
        return out;
    }, [players]);
    return (
        <GlidingDots
            entities={entities}
            width={floors.width}
            floorHeight={floors.floorHeight}
            floor={floor}
            pane="playersPane"
            radius={() => PLAYER_RADIUS_PX}
            style={PLAYER_DOT}
            combatFill={null}
            glide={NO_GLIDE}
        />
    );
}

/**
 * One shot of the realm's map: the 2D map's floor images of the box's floor (the ground or the underground) and its
 * players' dots, centred on the shot's box.
 */
function ShotMap({root, floors, view}: {root: string; floors: Floors; view: ShotView}) {
    const bounds = useMemo<[[number, number], [number, number]]>(
        () => [
            [0, 0],
            [floors.floorHeight, floors.width],
        ],
        [floors],
    );
    const [x0, z0, x1, z1] = view.box;
    const floor = Math.floor(z0 / floors.floorHeight);
    const shot = useMemo<Shot>(() => {
        const at = tileCenter((x0 + x1) / 2, (z0 + z1) / 2 - floor * floors.floorHeight, floors.width);
        return {lat: at.lat, lng: at.lng, zoom: SPOT_ZOOM};
    }, [x0, z0, x1, z1, floor, floors]);
    return (
        <MapContainer
            crs={NORTH_UP_SIMPLE_CRS}
            center={[shot.lat, shot.lng]}
            zoom={shot.zoom}
            zoomSnap={0}
            minZoom={-4}
            maxZoom={10}
            dragging={false}
            scrollWheelZoom={false}
            doubleClickZoom={false}
            touchZoom={false}
            boxZoom={false}
            keyboard={false}
            zoomControl={false}
            attributionControl={false}
            fadeAnimation={false}
            className="rv-map"
        >
            <View shot={shot} />
            <Pane name="terrainPane" style={{zIndex: 200}} />
            <Pane name="wallsPane" style={{zIndex: 250}} />
            <Pane name="wallLinesPane" style={{zIndex: 265}} />
            <Pane name="playersPane" style={{zIndex: 390}} />
            <FloorImageLayer
                url={floorImage(root, floor)}
                part="terrain"
                tiles={floors.tiles}
                bounds={bounds}
                pane="terrainPane"
            />
            <FloorImageLayer
                url={floorWallsFill(root, floor)}
                part="walls-fill"
                tiles={floors.tiles}
                bounds={bounds}
                pane="wallsPane"
            />
            <FloorImageLayer
                url={floorWalls(root, floor)}
                part="walls-lines"
                tiles={floors.tiles}
                bounds={bounds}
                pane="wallLinesPane"
            />
            <Dots floors={floors} floor={floor} players={view.players} />
        </MapContainer>
    );
}

const NO_SHOTS: Shots = {slots: [null, null], front: 0, fading: false};

/**
 * Calls `ready` once every image in `el` has loaded (or failed) and been decoded, as each comes in; returns what stops
 * it. The map's floor images: its shot fades in with none still to come, and none decoded as it shows.
 */
function whenImagesIn(el: HTMLElement, ready: () => void): () => void {
    let decoding = false;
    const check = () => {
        if (decoding) return;
        const images = [...el.querySelectorAll("img")];
        if (!images.every((i) => i.complete)) return;
        decoding = true;
        void Promise.all(images.map((i) => i.decode().catch(() => undefined))).then(ready);
    };
    el.addEventListener("load", check, true);
    el.addEventListener("error", check, true);
    check();
    return () => {
        el.removeEventListener("load", check, true);
        el.removeEventListener("error", check, true);
    };
}

/**
 * A realm's ground floor as the 2D map draws it, in the website's shots (`shot`, the card's poll): one of the realm's
 * busiest places, the next every few seconds, the same for every viewer, or the realm's own view while no one is
 * about. Two maps stand one over the other: a shot of the same box refreshes the shown one's dots; one of another
 * moves the hidden one to it, with its players, which fades in over the shown one. Under reduced motion the first box
 * is held.
 */
export default function RealmView({root, shot}: {root: string; shot: RealmShot | null}) {
    const [floors, setFloors] = useState<Floors | null>(null);
    const [failed, setFailed] = useState(false);
    const [shots, setShots] = useState<Shots>(() => (shot ? nextShots(NO_SHOTS, shot, false) : NO_SHOTS));
    const [seen, setSeen] = useState(shot);
    // The first shot shows once its images are in, as each next one does, the backdrop still to come until then.
    const [firstIn, setFirstIn] = useState(false);
    const slotsRef = useRef<[HTMLDivElement | null, HTMLDivElement | null]>([null, null]);
    if (shot !== seen) {
        setSeen(shot);
        if (shot) setShots(nextShots(shots, shot, reducedMotion()));
    }

    useEffect(() => {
        let alive = true;
        floorsOf(root).then(
            (f) => alive && setFloors(f),
            () => alive && setFailed(true),
        );
        return () => {
            alive = false;
        };
    }, [root]);

    // The hidden map has been moved to the next shot by now: its own effects, a child's, ran first.
    useEffect(() => {
        if (!shots.fading) return;
        let done = false;
        const fade = () => {
            if (done) return;
            done = true;
            setShots(shotFaded);
        };
        const t = setTimeout(fade, LOAD_MS);
        const hidden = slotsRef.current[shots.front === 0 ? 1 : 0];
        const stop = hidden ? whenImagesIn(hidden, fade) : () => undefined;
        return () => {
            done = true;
            clearTimeout(t);
            stop();
        };
    }, [shots.fading, shots.front]);

    const shown = shots.slots[shots.front];
    const drawn = floors != null && shown != null;
    useEffect(() => {
        if (firstIn || !drawn) return;
        let done = false;
        const show = () => {
            if (done) return;
            done = true;
            setFirstIn(true);
        };
        const t = setTimeout(show, LOAD_MS);
        const front = slotsRef.current[shots.front];
        const stop = front ? whenImagesIn(front, show) : () => undefined;
        return () => {
            done = true;
            clearTimeout(t);
            stop();
        };
    }, [firstIn, drawn, shots.front]);

    if (!floors || !shown) {
        return (
            <div className="rv" aria-hidden>
                {!failed && <SkFill />}
            </div>
        );
    }
    return (
        <div className="rv" aria-hidden data-box={shown.box.join(",")}>
            {!firstIn && <SkFill />}
            {([0, 1] as const).map((i) => (
                <div
                    key={i}
                    ref={(el) => {
                        slotsRef.current[i] = el;
                    }}
                    className={"rv-shot" + (shots.front === i && firstIn ? " on" : "")}
                >
                    <ShotMap root={root} floors={floors} view={shots.slots[i] ?? shown} />
                </div>
            ))}
        </div>
    );
}

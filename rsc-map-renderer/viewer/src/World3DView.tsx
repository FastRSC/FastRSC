import {useEffect, useImperativeHandle, useLayoutEffect, useRef, useState, type ReactNode, type Ref} from "react";
import {panLetsGo} from "./followPan";
import {focusOfKey} from "./npcFocus";
import {createPortal} from "react-dom";
import * as THREE from "three";
import {freezeTransform} from "./staticTransform";
import {groundItemHover, groundItemName} from "./groundItemText";
import {footprint, type Footprint} from "./footprint";
import {FLOOR_TILES} from "./search/worldSearch";
import type {Observer, NpcRespawn, ObjectRespawn, NpcSpawnInfo, RoutePoint, TrailPoint, WorldEntities} from "./api";
import {fetchNpcSpawns, sendInteract, sendWalk} from "./api";
import {VirtualClock, pickCaptureDir, canvasPng, writeFrame} from "./capture";

import {Entity3D, EntityLayer, type EntityKind} from "./World3DEntities";
import {ObjectLibrary, ResolvedPlacement, assembleCell, centreTileOf, sceneryHub} from "./World3DScenery";
import {BoundaryPlacement, DoorDefLite, assembleDoors, fetchDoorData} from "./World3DDoors";
import {NpcSpriteLayer, NpcSpriteState, fetchFullNpcAtlas, fetchNpcAtlas} from "./World3DNpcSprites";
import {FIGURE_STENCIL, spriteViewProj} from "./spriteDepth";
import {type InView, inPerspectiveViewOf, inViewOf} from "./viewCull";
import {PlayerSpriteLayer, PlayerSpriteState} from "./World3DPlayerSprites";
import {GroundItemLayer, GroundItem3D, fetchItemAtlas} from "./World3DGroundItems";
import {loadGameFont} from "./World3DChatFont";
import {Ribbon, SightLayer, WatchedSightLayer} from "./World3DSight";
import {TagPool, resolveTagClick, type ViewSize} from "./World3DTags";
import {OverlayHost, boxEdges, boxPerimeter, overlay, type OverlayEntry, type OverlayPoint} from "./World3DOverlays";
import {planOverlay, routeOverlay, trailOverlay} from "./World3DPaths";
import {clusterOverlay, manifestClusters} from "./World3DClusters";
import {dangerOverlay} from "./World3DDanger";
import {componentsOverlay} from "./World3DComponents";
import {WildernessLayer, wildernessStrideFor} from "./World3DWilderness";
import {fogLook} from "./fog";
import {
    CLIENT_EYE_UNITS,
    INTERLACE_DRAW_DISTANCE,
    INTERLACE_FOG_START,
    clientDepth,
    clientLookAlong,
    withinDrawDistance,
} from "./interlace";
import {ProjectileLayer, ProjectileFlight, PROJECTILE_FLIGHT_MS} from "./World3DProjectiles";
import {type WorldProjectiles} from "./worldProjectiles";
import {CompassGizmo, dragPad, pointerLockTrusted} from "./World3DCompass";
import type {SceneryPlacement, UsedItem} from "./api";
import {
    fetchScenery,
    fetchSceneryAtlasIndex,
    fetchWorldMeshManifest,
    WorldMeshBundle,
    WorldMeshCell,
    WorldMeshManifest,
    worldMeshBundleUrl,
    worldMeshTexturesUrl,
} from "./api";
import {BundleLoader, CELL_KINDS} from "./bundleLoader";
import type {ParsedCell} from "./cellParse";
import {CellBatches} from "./cellBatches";
import {ANIM_STEP_MS, SceneryInstances} from "./sceneryInstances";
import type {PickedEntity, PickedItem} from "./picked";
import {need} from "./need";
import {GroundSurface, tileTriangles, type TileCorners} from "./tileSurface";
import {TwoFingerGesture} from "./twoFingerGesture";
import {DataTips, Tooltip} from "./ui/Tooltip";
import {BottomSheet} from "./ui/BottomSheet";
import {CameraRail, FreeCameraButton} from "./ui/CameraRail";
import {Panel} from "./ui/Panel";
import {ViewSwitches, type World3DToggles} from "./ui/ViewSwitches";
import {useLayoutClass} from "./ui/useLayoutClass";
import {groundAim, HOME_PITCH, HOME_YAW} from "./camera";
import {botMenu, menuWanted as menuWantedBy, type TileMenu, tileMenuEntries} from "./tileMenu";
import {landCamera} from "./landCamera";
import {differingEdges, differingObjects, edgeOverrides, objectOverrides} from "./sceneryOverlay";
import type {LiveSceneryRow, SceneryOverride} from "./sceneryOverlay";
import "./world3dView.css";
import "./ui/tokens.css";
import "./ui/overlay.css";

/** How far, in tiles, a followed entity may move between frames before the camera cuts to it instead. */
const FOLLOW_CUT_TILES = 40;
/** The most device pixels per CSS pixel the scene is drawn at on a touch screen; a desktop draws at its own. */
const TOUCH_MAX_PIXEL_RATIO = 2;
// The kinds each sprite layer draws, as the entity layer's snapshots name them.
const NPC_KINDS: readonly EntityKind[] = ["npc"];
const PEOPLE_KINDS: readonly EntityKind[] = ["bot", "player"];
/** The terrain's highest and lowest point, in engine units, between which a ray is marched for the tile under the cursor. */
const TERRAIN_TOP = 2048;
/** How long the compass's eases of the camera take, in ms. */
const CAMERA_EASE_MS = 350;
/** Two clicks on the compass this close together, in ms, are a double click. */
const COMPASS_DOUBLE_MS = 400;
/** Radians the camera orbits per pixel of an orbit drag: yaw for each across, pitch for each down. */
const ORBIT_RAD_PER_PX = 0.008;
const TERRAIN_BOTTOM = -256;
/** The free camera's vertical field of view, in degrees. */
const FREE_FOV_DEG = 60;
/**
 * The free camera's near and far planes, in engine units: a wall a hand away is drawn, and the mainland from anywhere
 * on it. 24-bit depth still tells apart surfaces about 16 units apart at the far plane.
 */
const FREE_NEAR = 16;
const FREE_FAR = 512 * 128;
/** How far the free camera starts from the view's centre at most, in engine units, as it takes over the camera. */
const FREE_START_MAX = 40 * 128;
/**
 * How far ahead of the free camera, in engine units, entities and ground items are drawn: about where a sprite is
 * a few pixels tall.
 */
const FREE_SPRITE_REACH = 64 * 128;
/** How fast the free camera flies, in engine units a second, and how many times that with Shift held. */
const FREE_SPEED = 6 * 128;
const FREE_FAST = 4;
/**
 * Engine units the free camera flies toward the cursor for a zoom in by a factor of e, from the wheel, a pinch or the
 * zoom buttons: a notch of the wheel flies about a tile.
 */
const FREE_ZOOM_UNITS = 1000;
/** How close, in engine units, the free camera comes to the ground under it. */
const FREE_GROUND_CLEARANCE = 32;
/** The free camera looks up and down to just short of straight. */
const FREE_PITCH_LIMIT = 1.55;
/**
 * The view height, in engine units, what scales with the view's zoom takes while the free camera flies: about what
 * the free camera shows of something 10 tiles off, so detail, nameplates and sprites are drawn as close in.
 */
const FREE_DETAIL_UNITS = 2 * Math.tan(((FREE_FOV_DEG / 2) * Math.PI) / 180) * 10 * 128;
/** Keys the free camera flies by, to the direction each moves it: forward, right, up. */
const FREE_KEYS: Readonly<Record<string, readonly [number, number, number]>> = {
    KeyW: [1, 0, 0],
    ArrowUp: [1, 0, 0],
    KeyS: [-1, 0, 0],
    ArrowDown: [-1, 0, 0],
    KeyD: [0, 1, 0],
    ArrowRight: [0, 1, 0],
    KeyA: [0, -1, 0],
    ArrowLeft: [0, -1, 0],
    KeyE: [0, 0, 1],
    Space: [0, 0, 1],
    KeyQ: [0, 0, -1],
    KeyC: [0, 0, -1],
};

/** Moves an absolutely placed element back inside its parent where it would spill past the right or bottom. */
const keepInsideParent = (el: HTMLElement | null) => {
    const parent = el?.parentElement;
    if (!el || !parent) return;
    const overX = el.offsetLeft + el.offsetWidth - parent.clientWidth;
    if (overX > 0) el.style.left = `${Math.max(0, el.offsetLeft - overX)}px`;
    const overY = el.offsetTop + el.offsetHeight - parent.clientHeight;
    if (overY > 0) el.style.top = `${Math.max(0, el.offsetTop - overY)}px`;
};

const sceneDevicePixelRatio = () => {
    const dpr = window.devicePixelRatio || 1;
    return matchMedia("(pointer: coarse)").matches ? Math.min(dpr, TOUCH_MAX_PIXEL_RATIO) : dpr;
};

// The stock menu: grey D0 at alpha 160 of 256, a cyan title, white entries turning yellow under the cursor.
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/graphics/gui/Menu.java#L304
const MENU_STYLE = {
    background: "rgba(208,208,208,0.63)",
    padding: "2px 6px 4px 4px",
    font: "bold 12px sans-serif",
    whiteSpace: "nowrap",
    userSelect: "none",
} as const;
const MENU_TEXT_SHADOW = "1px 0 #000, 0 1px #000";

/** One line of a right-click menu: a white verb, then its target in `tcolor`, ` x count` after it past 1. */
export interface MenuLine {
    verb: string;
    target?: string;
    tcolor?: string;
    count?: number;
}

/** Floor keys by the game's floor index: 0 ground, 1 and 2 upper, 3 underground. */
const FLOOR_KEYS_BY_INDEX = ["ground", "floor1", "floor2", "underground"] as const;
type FloorKey = (typeof FLOOR_KEYS_BY_INDEX)[number];
const floorKeyForIndex = (i: number): FloorKey => FLOOR_KEYS_BY_INDEX[Math.max(0, Math.min(3, Math.trunc(i)))];
/** The floor index of a key, as `?floor=` carries it; ground for anything unknown. */
export const floorIndexForKey = (k: string | null | undefined): number => {
    const i = FLOOR_KEYS_BY_INDEX.indexOf(k as FloorKey);
    return i < 0 ? 0 : i;
};

// What the roofs toggle hides: as in the client under a roof, the plane's roofs and every upper
// storey's walls and roofs.
const ROOF_KINDS = new Set(["roofs", "roofs1", "roofs2", "walls1", "walls2"]);

// Upper floors are baked flat while the ground keeps its elevation. Shown beneath floor 1 or 2, the
// ground gives up its elevation in the shader (FLATTEN) and each floor beneath drops a storey: 192
// units, the height of nearly every wall.
const STOREY_UNITS = 192;
// The kinds whose faces the client draws from above only; the free camera also sees them from below.
const ROOF_FACE_KINDS = new Set(["roofs", "roofs1", "roofs2"]);
// How dark a face seen from below is drawn, the undersides the client never shows.
const UNDERSIDE_SHADE = 0.55;
// Above the highest ground the engine raises a tile to: a height byte times 3.
const GROUND_MAX_UNITS = 768;
// Which storey a ground-session kind draws: the copies a lower plane replaces when stacked.
const STOREY_OF_KIND: Partial<Record<string, number>> = {walls1: 1, roofs1: 1, walls2: 2, roofs2: 2};

const WINDMILL_ID = 74;
// The layer of what the view draws but the GPU pick must not see, below the scene's top level where noPick hides it.
const UNPICKED_LAYER = 1;
// Ceilings, drawn in a pass of their own after the scene, around the figures standing under them.
const CEILING_LAYER = 2;
// Windmill sails turn continuously in the client; one revolution per this long, whatever the frame rate.
const WINDMILL_PERIOD_MS = 4000;
// Tiles the pick point must cross past a tile edge before the hovered tile switches.
const HOVER_TILE_HYST = 0.18;

// The cell plane and kinds a floor shows. Scenery is not a baked kind: it is assembled here, so live
// state can override it.
function kindsFor(floor: FloorKey): {plane: number; kinds: string[]} {
    switch (floor) {
        case "ground":
            return {plane: 0, kinds: ["terrain", "walls", "walls1", "walls2", "roofs", "roofs1", "roofs2"]};
        case "floor1":
            return {plane: 1, kinds: ["terrain", "walls", "roofs"]};
        case "floor2":
            return {plane: 2, kinds: ["terrain", "walls", "roofs"]};
        case "underground":
            return {plane: 3, kinds: ["terrain", "walls"]};
    }
}

interface FlyPoint {
    x: number;
    z: number;
    yaw: number;
    pitch: number;
    zoom: number;
    sec?: number;
}

// The flyby, a closed loop run at constant speed, so one period records seamlessly. `sec` is the
// leg arriving at a point; the first point's is the return leg.
const FLYBY: FlyPoint[] = [
    {x: 120, z: 640, yaw: 45, pitch: 89, zoom: 500, sec: 10},
    {x: 120, z: 640, yaw: 45, pitch: 40, zoom: 40, sec: 4},
    {x: 122, z: 640, yaw: 225, pitch: 35, zoom: 35, sec: 8},
    {x: 215, z: 630, yaw: 270, pitch: 45, zoom: 60, sec: 8},
    {x: 310, z: 570, yaw: 315, pitch: 50, zoom: 80, sec: 8},
    {x: 300, z: 560, yaw: 405, pitch: 89, zoom: 700, sec: 8},
];

// The `?capture=<fps>` recording frame rate; 0 when not recording.
function readCaptureFps(): number {
    const v = parseFloat(new URLSearchParams(location.search).get("capture") ?? "");
    return Number.isFinite(v) && v > 0 ? Math.round(v) : 0;
}

// A "WxH" recording size; null for blank, an error for anything malformed.
function parseCaptureSize(s: string): {w: number; h: number} | null {
    if (!s.trim()) return null;
    const m = /^\s*(\d+)\s*[x×X]\s*(\d+)\s*$/.exec(s);
    const w = m ? parseInt(m[1], 10) : 0;
    const h = m ? parseInt(m[2], 10) : 0;
    if (!w || !h) throw new Error(`bad resolution "${s}" — use e.g. 1920x1080`);
    return {w, h};
}

// Cubic Hermite from p0 to p1 with endpoint velocities per unit time over a leg of `dt`, so the
// flyby stays smooth across legs of different lengths.
function hermite(p0: number, m0: number, p1: number, m1: number, dt: number, s: number): number {
    const s2 = s * s;
    const s3 = s2 * s;
    return (2 * s3 - 3 * s2 + 1) * p0 + (s3 - 2 * s2 + s) * dt * m0 + (-2 * s3 + 3 * s2) * p1 + (s3 - s2) * dt * m1;
}

const VERT = `
in vec3 position;
#ifdef INSTANCED
// A placement (sceneryInstances): its model's origin in three space, its direction 0..7 in w; and the model's shade
// per vertex for each direction, 0..3 then 4..7.
in vec4 instPos;
in vec4 shadeLo;
in vec4 shadeHi;
// The cosine and sine of each direction's turn, an eighth of a circle apiece.
const vec2 TURN[8] = vec2[8](vec2(1.0, 0.0), vec2(0.70710678, 0.70710678), vec2(0.0, 1.0),
    vec2(-0.70710678, 0.70710678), vec2(-1.0, 0.0), vec2(-0.70710678, -0.70710678), vec2(0.0, -1.0),
    vec2(0.70710678, -0.70710678));
#else
in float shade;
#endif
in vec3 base;
// In 512ths of the texture.
in vec2 uv;
// Packed GPU-pick id per vertex (see the id-pick); unused in normal shading,
// emitted as colour when pickMode is on. Absent on terrain geometry → the GL
// default (0,0,0,1) → decoded as "not an object".
in vec4 pickId;
// The texture's layer of the texture array; absent (0) on untextured geometry, which samples none.
in float layer;
uniform mat4 modelViewMatrix;
uniform mat4 projectionMatrix;
// FLATTEN: the ground drawn beneath an upper floor, in THAT floor's frame. Upper floors are baked
// flat — their sessions carry no elevation — while the ground rolls (387 units up at Lumbridge
// castle), so no rigid move puts it under every building at once. The ground gives up its own
// height instead: terrain, walls, roofs and doors vertex by vertex (their vertices sit on tile
// corners, where that is exact, and a tile the engine levels for water sinks under its bridge),
// and a scenery object all at once, by the ground under its anchor tile — vertex by vertex a
// tree on a slope leans. The storey drop is the group's transform. The pick pass runs this same
// shader, so hover and clicks agree with the eye.
#if defined(FLATTEN) || defined(RAISE)
// One texel a tile corner: the ground's height there, plus a half when the tile at that corner
// is split along the other diagonal (heights are whole numbers, so the two unpack exactly).
uniform highp sampler2D groundHeights;
uniform float worldWidth;              // units; x is mirrored: corner cx = (worldWidth - x) / 128
float groundTexel(ivec2 i) {
    return texelFetch(groundHeights,
        clamp(i, ivec2(0), textureSize(groundHeights, 0) - 1), 0).r;
}
// The engine's ground under a point given in corner coordinates: a tile is two triangles, never
// a bilinear patch — GroundSurface.standAt, which this mirrors term for term.
float groundAt(vec2 c) {
    ivec2 i = ivec2(floor(c));
    vec2 f = c - floor(c);
    float t00 = groundTexel(i);
    float h00 = floor(t00);
    float h10 = floor(groundTexel(i + ivec2(1, 0)));
    float h01 = floor(groundTexel(i + ivec2(0, 1)));
    float h11 = floor(groundTexel(i + ivec2(1, 1)));
    if (t00 - h00 > 0.25) {
        return f.x >= f.y
            ? h00 + (h10 - h00) * f.x + (h11 - h10) * f.y
            : h00 + (h01 - h00) * f.y + (h11 - h01) * f.x;
    }
    if (f.x <= 1.0 - f.y) return h00 + (h10 - h00) * f.x + (h01 - h00) * f.y;
    f = 1.0 - f;
    return h11 + (h01 - h11) * f.x + (h10 - h11) * f.y;
}
#endif
#ifdef CLIENT_FOG
// The camera's depth less this is the game client's: its camera stands nearer than the view's.
uniform float clientDepthOffset;
// Above 0 across a triangle with a vertex nearer than the draw distance: the client draws a face whole if any vertex is.
// https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/graphics/three/Scene.java#L2610-L2616
out float vDrawn;
#endif
out float vShade;
out vec3 vBase;
out vec2 vUv;
out vec4 vPickId;
flat out float vLayer;
void main() {
    vLayer = layer;
    vBase = base;
    vUv = uv / 512.0;
    vPickId = pickId;
#ifdef INSTANCED
    int dir = int(instPos.w);
    vec2 turn = TURN[dir];
    vShade = dir < 4 ? shadeLo[dir] : shadeHi[dir - 4];
    vec3 p = instPos.xyz + vec3(position.x * turn.x - position.z * turn.y, position.y,
        position.z * turn.x + position.x * turn.y);
#else
    vShade = shade;
    vec3 p = position;
#endif
#ifdef FLATTEN
    // The packed id's top byte (see packSceneryId): 8..11 is a scenery object, whose low 24
    // bits are its anchor tile — x in bits 12-23, z in bits 0-11. Anything else (a door, or the
    // 255 of geometry that carries no id) is flattened where each vertex stands.
    ivec4 idBytes = ivec4(pickId * 255.0 + 0.5);
    vec2 corner = vec2((worldWidth - p.x) / 128.0, p.z / 128.0);
    if (idBytes.a >= 8 && idBytes.a <= 11) {
        int id = idBytes.r | (idBytes.g << 8) | (idBytes.b << 16);
        corner = vec2(float((id >> 12) & 4095), float(id & 4095)) + 0.5;
    }
    p.y -= groundAt(corner);
#endif
#ifdef RAISE
    // An upper floor, baked flat, drawn over the ground floor: it rises with the ground beneath.
    p.y += groundAt(vec2((worldWidth - p.x) / 128.0, p.z / 128.0));
#endif
    gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0);
#ifdef CLIENT_FOG
    float clientDepth = -(modelViewMatrix * vec4(p, 1.0)).z - clientDepthOffset;
    vShade += max(0.0, clientDepth - ${INTERLACE_FOG_START}.0);
    vDrawn = clientDepth < ${INTERLACE_DRAW_DISTANCE}.0 ? 1.0 : 0.0;
#endif
}`;

// The water texture, which scrolls.
const WATER_TEX = 17;

/** Writes into `out` the colour an untextured model's faces show, averaged over their area. */
function meanColour(geometry: THREE.BufferGeometry, out: THREE.Vector3): THREE.Vector3 {
    const pos = geometry.getAttribute("position");
    const base = geometry.getAttribute("base");
    const shade = geometry.getAttribute("shade");
    const idx = geometry.getIndex();
    const n = idx ? idx.count : pos.count;
    const a = new THREE.Vector3();
    const b = new THREE.Vector3();
    const c = new THREE.Vector3();
    const sum = new THREE.Vector3();
    let area = 0;
    for (let i = 0; i + 2 < n; i += 3) {
        const v = [0, 1, 2].map((k) => (idx ? idx.getX(i + k) : i + k));
        a.fromBufferAttribute(pos, v[0]);
        b.fromBufferAttribute(pos, v[1]).sub(a);
        c.fromBufferAttribute(pos, v[2]).sub(a);
        const w = b.cross(c).length() / 2;
        for (const j of v) {
            // As the fragment shader shades an untextured face.
            const r = 255 - Math.min(255, Math.max(0, shade.getX(j)));
            const f = (r * r) / 65536 / 3;
            sum.x += w * base.getX(j) * f;
            sum.y += w * base.getY(j) * f;
            sum.z += w * base.getZ(j) * f;
        }
        area += w;
    }
    return area > 0 ? out.copy(sum).divideScalar(area) : out;
}

// Cells across the grid sweptDisc measures cover on.
const SWEEP_GRID = 64;

/**
 * The disc a model turning about `axis` through its origin sweeps: its `radius` in engine units, and `cover`, the share
 * of the disc the model covers seen along the axis, faces drawn twice or overlapping counted once.
 */
function sweptDisc(geometry: THREE.BufferGeometry, axis: THREE.Vector3): {radius: number; cover: number} {
    const pos = geometry.getAttribute("position");
    const idx = geometry.getIndex();
    const u = new THREE.Vector3(0, 1, 0).cross(axis);
    if (u.lengthSq() < 1e-6) u.set(1, 0, 0).cross(axis);
    u.normalize();
    const v = axis.clone().cross(u).normalize();
    const p = new THREE.Vector3();
    const flat = new Float32Array(pos.count * 2);
    let radius = 0;
    for (let i = 0; i < pos.count; i++) {
        p.fromBufferAttribute(pos, i);
        flat[i * 2] = p.dot(u);
        flat[i * 2 + 1] = p.dot(v);
        radius = Math.max(radius, Math.hypot(flat[i * 2], flat[i * 2 + 1]));
    }
    if (radius <= 0) return {radius: 0, cover: 0};
    const covered = new Uint8Array(SWEEP_GRID * SWEEP_GRID);
    const cell = (2 * radius) / SWEEP_GRID;
    const n = idx ? idx.count : pos.count;
    for (let t = 0; t + 2 < n; t += 3) {
        const [a, b, c] = [0, 1, 2].map((k) => (idx ? idx.getX(t + k) : t + k));
        const ax = flat[a * 2],
            ay = flat[a * 2 + 1];
        const bx = flat[b * 2],
            by = flat[b * 2 + 1];
        const cx = flat[c * 2],
            cy = flat[c * 2 + 1];
        const area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
        if (area === 0) continue;
        const i0 = Math.max(0, Math.floor((Math.min(ax, bx, cx) + radius) / cell));
        const i1 = Math.min(SWEEP_GRID - 1, Math.floor((Math.max(ax, bx, cx) + radius) / cell));
        const j0 = Math.max(0, Math.floor((Math.min(ay, by, cy) + radius) / cell));
        const j1 = Math.min(SWEEP_GRID - 1, Math.floor((Math.max(ay, by, cy) + radius) / cell));
        for (let j = j0; j <= j1; j++) {
            const y = -radius + (j + 0.5) * cell;
            for (let i = i0; i <= i1; i++) {
                const x = -radius + (i + 0.5) * cell;
                const w0 = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
                const w1 = (cx - bx) * (y - by) - (cy - by) * (x - bx);
                const w2 = (ax - cx) * (y - cy) - (ay - cy) * (x - cx);
                if (area > 0 ? w0 >= 0 && w1 >= 0 && w2 >= 0 : w0 <= 0 && w1 <= 0 && w2 <= 0) {
                    covered[j * SWEEP_GRID + i] = 1;
                }
            }
        }
    }
    let inside = 0;
    let hit = 0;
    for (let j = 0; j < SWEEP_GRID; j++) {
        for (let i = 0; i < SWEEP_GRID; i++) {
            if (Math.hypot(i + 0.5 - SWEEP_GRID / 2, j + 0.5 - SWEEP_GRID / 2) > SWEEP_GRID / 2) continue;
            inside++;
            hit += covered[j * SWEEP_GRID + i];
        }
    }
    return {radius, cover: inside > 0 ? hit / inside : 0};
}

/**
 * Gives `geometry` of texture `tex` the layer attribute the texture array is sampled by, the same for every vertex;
 * untextured geometry (`tex` -1) needs none.
 */
function layered(geometry: THREE.BufferGeometry, tex: number): THREE.BufferGeometry {
    if (tex >= 0 && !geometry.hasAttribute("layer")) {
        const n = geometry.getAttribute("position").count;
        geometry.setAttribute("layer", new THREE.BufferAttribute(new Uint8Array(n).fill(tex), 1));
    }
    return geometry;
}

/** Every texture of `tex.png`, a column of squares, as one texture array: square `i` is layer `i`. */
async function loadTextureArray(url: string): Promise<THREE.DataArrayTexture> {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`${url} → ${res.status}`);
    const bitmap = await createImageBitmap(await res.blob(), {
        premultiplyAlpha: "none",
        colorSpaceConversion: "none",
    });
    const side = bitmap.width;
    const layers = Math.floor(bitmap.height / side);
    const canvas: OffscreenCanvas | HTMLCanvasElement =
        typeof OffscreenCanvas === "undefined"
            ? Object.assign(document.createElement("canvas"), {width: side, height: side * layers})
            : new OffscreenCanvas(side, side * layers);
    const ctx: OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D = need(
        canvas.getContext("2d", {willReadFrequently: true}),
        "a 2D context",
    );
    ctx.drawImage(bitmap, 0, 0);
    bitmap.close();
    const pixels = ctx.getImageData(0, 0, side, side * layers).data;
    const tex = new THREE.DataArrayTexture(new Uint8Array(pixels.buffer), side, side, layers);
    tex.format = THREE.RGBAFormat;
    tex.type = THREE.UnsignedByteType;
    tex.magFilter = THREE.NearestFilter;
    tex.minFilter = THREE.NearestFilter;
    tex.wrapS = THREE.RepeatWrapping;
    tex.wrapT = THREE.RepeatWrapping;
    tex.generateMipmaps = false;
    tex.needsUpdate = true;
    return tex;
}

const FRAG = `
precision highp float;
precision highp sampler2DArray;
// Every texture, one layer each.
uniform sampler2DArray map;
uniform bool textured;
// Water scroll (client scene_scroll_texture: texture 17 shifts 1px/20ms frame): layer scrollLayer's
// per-frame v offset; no other layer scrolls.
uniform float vScroll;
uniform float scrollLayer;
flat in float vLayer;
// Pick pass: 0 = normal shading, 1 = emit the packed placement id (attachment
// 0) AND the packed window-space depth (attachment 1) in one go. Both happen
// AFTER the alpha discard, so a transparent hole in a doorframe (or any
// textured cut-out) passes the pick through to whatever is visible behind it —
// the id AND the depth agree with the eye, so the object/entity tiebreak,
// rotate pivot and tile-under-cursor all see through holes too.
uniform int pickMode;
#ifdef SAIL
// Windmill sails: their colour averaged over the whole model, and how far they are faded toward it and out. Seen from
// far off their bars are thinner than a pixel, and the turning sails would flash their colours pixel by pixel.
uniform vec3 sailMean;
uniform float sailBlend;
#endif
in float vShade;
in vec3 vBase;
in vec2 vUv;
in vec4 vPickId;
#ifdef CLIENT_FOG
in float vDrawn;
#endif
// Two outputs, so one pick pass writes both the id and the depth: the same rasterisation through the
// same 1px sub-frustum, to two attachments of an MRT target. Attachment 1 has no counterpart on the
// default framebuffer, so during the on-screen pass its draw buffer is NONE and GLES 3.0 discards the write.
layout(location = 0) out vec4 outColor;
layout(location = 1) out vec4 outDepth;
// Self-contained 24-bit pack of window depth (base-255 so each byte round-trips
// an 8-bit UNORM target exactly); surfacePoint unpacks it in JS.
vec4 packDepth() {
    float zc = clamp(gl_FragCoord.z, 0.0, 1.0);
    float r8 = floor(zc * 255.0);
    float rem1 = zc * 255.0 - r8;
    float g8 = floor(rem1 * 255.0);
    float b8 = floor((rem1 * 255.0 - g8) * 255.0);
    return vec4(r8 / 255.0, g8 / 255.0, b8 / 255.0, 1.0);
}
void main() {
#ifdef CLIENT_FOG
    if (vDrawn <= 0.0) discard;
#endif
    float s = clamp(vShade, 0.0, 255.0);
    if (textured) {
        float scroll = abs(vLayer - scrollLayer) < 0.5 ? vScroll : 0.0;
        vec4 t = texture(map, vec3(vUv.x, vUv.y + scroll, vLayer));
        if (t.a < 0.5) discard;
        if (pickMode == 1) { outColor = vPickId; outDepth = packDepth(); return; }
        float bankIdx = mod(floor(s / 16.0), 4.0);
        float bank = bankIdx < 0.5 ? 1.0 : bankIdx < 1.5 ? 0.875 : bankIdx < 2.5 ? 0.75 : 0.625;
        float f = bank / pow(2.0, floor(s / 64.0));
        outColor = vec4(t.rgb * f, 1.0);
    } else {
        if (pickMode == 1) { outColor = vPickId; outDepth = packDepth(); return; }
        float r = 255.0 - s;
        outColor = vec4(vBase * (r * r / 65536.0), 1.0);
#ifdef SAIL
        outColor = vec4(mix(outColor.rgb, sailMean, sailBlend), 1.0 - sailBlend);
        if (outColor.a < 0.01) discard;
#endif
    }
    // UNDER 1: every face is an underside (a floor above seen from below); 2: the faces turned away.
#if defined(UNDER) && UNDER == 1
    outColor.rgb *= ${UNDERSIDE_SHADE};
#elif defined(UNDER)
    if (!gl_FrontFacing) outColor.rgb *= ${UNDERSIDE_SHADE};
#endif
}`;

// The GPU pick's packed id, under 2^28 so it round-trips an RGBA8 target: z in bits 0-11, x in
// 12-23, a door's edge in 24-25, bit 26 for a door, and this marker, which lands the alpha byte in
// 8..15, apart from terrain's 255 and the sky's 0.
const ID_MARK = 1 << 27;
const packSceneryId = (x: number, z: number): number =>
    x >= 0 && x < 4096 && z >= 0 && z < 4096 ? ID_MARK | (x << 12) | z : 0;
const packDoorId = (x: number, z: number, dir: number): number =>
    x >= 0 && x < 4096 && z >= 0 && z < 4096 ? ID_MARK | (1 << 26) | ((dir & 3) << 24) | (x << 12) | z : 0;

// The entity `follow` names: by its key (`npc:<index>`, `pl:<id>`), or by name, case-insensitively as the server's
// names compare, a bot winning over a player of the same name.
function followedEntity<T extends {kind: string; key: string; name?: string | null}>(
    cards: T[],
    follow: string | null | undefined,
): T | null {
    if (!follow) return null;
    if (FOLLOW_KEY.test(follow)) return cards.find((c) => c.key === follow) ?? null;
    const lc = follow.toLowerCase();
    let player: T | null = null;
    for (const c of cards) {
        if (c.name?.toLowerCase() !== lc) continue;
        if (c.kind === "bot") return c;
        if (c.kind === "player" && player == null) player = c;
    }
    return player;
}

const FOLLOW_KEY = /^(npc|pl):\d+$/;

/** One-shot commands to a {@link World3DView}, through its ref. */
export interface World3DHandle {
    /**
     * Swings the camera to a tile, z absolute. Another floor is requested through
     * `onFloorIndexChange`, which the host may refuse.
     */
    panTo(at: {x: number; z: number; floor: number}): void;
    /**
     * Marks the next entity update as a jump in time, so it is placed rather than glided: entering,
     * seeking or leaving a replay. Latched until an update arrives.
     */
    snapNext(): void;
    /** Starts or stops the flyby; `onFlyingChange` reports the result. */
    toggleFly(): void;
    /** Turns the free camera on or off; `onFreeCameraChange` reports the result. */
    toggleFreeCamera(): void;
    /** Zooms about the view's centre: a factor over 1 shows more of the world. */
    zoomBy(factor: number): void;
    /** Eases back to north up at the home pitch, as the compass does. */
    home(): void;
    /** Eases the camera to `cam`, as the compass eases it north up; settles when it is there, or is taken off it. */
    easeTo(cam: SharedCamera): Promise<void>;
    /** Takes the shared camera (`sharedView`) at once, as a reveal does. */
    adoptShared(): void;
}

/**
 * A camera both views keep in step: its centre in tiles (x as the server counts it, z floor-local), its height in
 * tiles, and the 3D view's yaw and pitch in degrees, which a 2D view leaves as they are.
 */
export interface SharedCamera {
    x: number;
    z: number;
    zoom: number;
    yaw?: number;
    pitch?: number;
}

/**
 * How far the view is from showing a full frame: its parts and the cells in view, done of total. `holding` while it
 * keeps showing a floor until the one asked for is in, rather than building its first frame unseen.
 */
export interface ViewLoading {
    done: number;
    total: number;
    holding: boolean;
    /** The floor this load builds: another floor's is another load, whose progress starts again. */
    floor?: string;
}

/** Everything a {@link World3DView} is told. Tiles are absolute, the floor folded into z, unless noted. */
export interface World3DViewProps {
    focus?: {x: number; z: number} | null;
    /** One entry per vantage point, merged into one world and glided between ticks. */
    observers?: Observer[];
    /** Dead NPCs, drawn as ghosts at their spawns with a countdown. */
    npcRespawns?: NpcRespawn[];
    /**
     * Which spawns are drawn as ghosts: each one whose NPC nobody sees (`unseen`, the default), or only those of
     * `npcRespawns`, whose NPCs wait to respawn (`respawning`), for a host that knows every NPC's state.
     */
    spawnGhosts?: "unseen" | "respawning";
    /** Depleted scenery, each with a countdown tag. */
    objectRespawns?: ObjectRespawn[];
    selectedBot?: string | null;
    onSelectBot?: (username: string | null) => void;
    /** The floor shown, when the host controls it; unset, the view keeps its own, seeded from `?floor=`. */
    floorIndex?: number;
    onFloorIndexChange?: (floor: number) => void;
    /** The bake's manifest, once the view has read it. */
    onManifest?: (manifest: WorldMeshManifest) => void;
    /**
     * The toolbar toggles, when the host controls them; unset ones stay the view's own. `below` draws
     * the floors beneath floor 1 or 2 as well.
     */
    toggles?: {
        roofs: boolean;
        sight: boolean;
        tags: boolean;
        clusters?: boolean;
        components?: boolean;
        below?: boolean;
    };
    onTogglesChange?: (o: {
        roofs: boolean;
        sight: boolean;
        tags: boolean;
        clusters: boolean;
        components: boolean;
        below: boolean;
    }) => void;
    /**
     * What the camera follows: an entity's key (`npc:<index>`, `pl:<id>`), or a name, matched against live entities
     * every frame. Nothing in view answering to it holds the camera where it is until it is seen.
     */
    follow?: string | null;
    /** Set, the camera holds this tile and its floor instead of following `follow`, framed alike. */
    followTile?: {x: number; z: number} | null;
    /**
     * Set, a stock right-click menu stands open on this tile as if clicked there, `scale` times its size.
     * It shows these lines under its title and takes no clicks.
     */
    menuAt?: {x: number; z: number; lines: readonly MenuLine[]; scale: number} | null;
    /** The player whose view circle is drawn in red, beside the bots' own, while in view. */
    watchedSight?: string | null;
    /**
     * With `follow`, the names the camera also keeps in view. It eases to fit them around the followed
     * entity, zooming between `minTiles` and `maxTiles` of view height; the shot's centre goes `toward`
     * (0 to 1, default 0.5) of the way from the followed entity to the group's middle. A name nobody in
     * view answers to, or further than `reachTiles` from the followed entity, is left out. Given `easeS`,
     * the pan and the zoom both ease with that time constant in seconds, so they move together. `rate`
     * (default 1) is how many seconds the page's clock runs per second shown, as when it is rendered off
     * a faster clock: the eases are seconds shown either way.
     */
    framing?: {
        also: readonly string[];
        minTiles: number;
        maxTiles: number;
        toward?: number;
        easeS?: number;
        reachTiles?: number;
        rate?: number;
    } | null;
    /**
     * Labels without keys, ids or indices: a nameplate and the hover readout give an NPC's name and a player's name,
     * or "Player" for one without; a dead NPC's ghost's plate its respawn countdown too.
     */
    plainLabels?: boolean;
    /** Hits bars only as the client draws them, for a while after each hit ({@link EntityLayer.barsAfterHits}). */
    barsAfterHits?: boolean;
    /**
     * The game client's interlace mode, which F1 toggles: every other row of the canvas's own pixels drawn in the
     * background's colour, the top row kept, as the client keeps the even rows of its canvas. Nothing else changes, as
     * in the client with its fog option off. Default false.
     *
     * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/PC_Client/src/orsc/ORSCApplet.java#L792 F1
     * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/graphics/three/Scene.java#L1914-L1928 every other scanline
     * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L5177-L5179 the screen cleared first
     */
    interlace?: boolean;
    /**
     * The interlaced client's fog and draw distance, as with its fog option on: the world fogged from
     * {@link INTERLACE_FOG_START} and cut off at {@link INTERLACE_DRAW_DISTANCE}, sprites, projectiles and windmill
     * sails with it, measured from a camera standing where the client's would, {@link CLIENT_EYE_UNITS} short of the
     * point it looks at ({@link clientLookAlong}). Turning it on or off recompiles the world's shaders. Default false.
     */
    interlaceFog?: boolean;
    /**
     * The entity drawn selected, by key (`npc:<index>`, which is the live NPC while it is in the world and its spawn's
     * ghost while not, or `pl:<index>`): the host's selection, which a click on an entity or on empty ground reports
     * through `onPickEntity`. Omitted, the view keeps a selection of its own, set by clicks.
     */
    selectedKey?: string | null;
    /** Tiles, floor-local and inclusive, in which no spawn is drawn on any floor; omitted or null, none. */
    spawnsHiddenIn?: {x0: number; x1: number; z0: number; z1: number} | null;
    /** Which entities get a nameplate while tags are on; omitted, every one. */
    nameplates?: (e: {kind: string; name?: string | null}) => boolean;
    /** Given, a pan lets go of the followed entity and calls this; without it a drag only rotates. */
    onFollowBreak?: () => void;
    route?: RoutePoint[] | null;
    /** The planner's own route, drawn dotted beside `route`. */
    plan?: RoutePoint[] | null;
    /** How long one tick is drawn over, in ms; 640 unless the host plays faster. */
    tickMs?: number;
    /** Walking components to show; while set, the components layer shows and draws only these. */
    reachableComponents?: ReadonlySet<number> | null;
    trail?: TrailPoint[] | null;
    /** True while `observers` carry a reconstructed past instant: entities are placed, not glided. */
    scrubbing?: boolean;
    /**
     * A change drops every entity's state (its glide, facing, stride, hits, chat and bubbles) at the next entity
     * update, which places each as new: another world, or a full snapshot of one.
     */
    entitiesEpoch?: number;
    /** Set, an entity moving further than this many tiles along either axis in one update is placed, not glided. */
    stepTiles?: number;
    ref?: Ref<World3DHandle>;
    /** Armed, a left drag sweeps a ground rectangle instead of panning. */
    areaTool?: boolean;
    /**
     * The committed rectangle, floor-local and inclusive, controlled: only a null clears it. A sweep in
     * progress is the view's own until release, when this prop takes over again.
     */
    areaRect?: {x0: number; z0: number; x1: number; z1: number} | null;
    /** A new rectangle: at the end of a sweep, and at every tile a resize handle crosses. */
    onAreaRectChange?: (box: {x0: number; z0: number; x1: number; z1: number}) => void;
    /**
     * Every click on a player, NPC, scenery or boundary object; null for a click on nothing. The view draws no card.
     */
    onPickEntity: (pick: PickedEntity | null) => void;
    /** Decoration from the host: stable implementations with this render's data, keyed by id. */
    overlays?: readonly OverlayEntry[];
    /** Projectiles the host was sent, flown between the players and NPCs of {@link world} as the observers' are. */
    projectiles?: WorldProjectiles;
    /** Everything the observers see, deduplicated; omitted, only the observers and the spawn ghosts show. */
    world?: WorldEntities;
    /**
     * Which classes of thing are drawn; all on by default but danger zones. An off class of entity
     * is not even assembled. Wilderness levels show only on a world that has a wilderness.
     */
    layers?: {
        bots?: boolean;
        npcs?: boolean;
        players?: boolean;
        npcSpawns?: boolean;
        transports?: boolean;
        shops?: boolean;
        wilderness?: boolean;
        dangerZones?: boolean;
    };
    /**
     * The floor's transports, floor-local. The anchor object, or the wall it crosses, is outlined;
     * hovering it lights the entry tiles and raises a label of where each goes (`dx`, `dz` floor-local
     * on `dfloor`). `label` is what a map prints, falling back to `name`; `perEntry` lands each entry on
     * its own tile; a boundary's `dir` is -1 when unknown. Null while the host loads them: a floor
     * switch waits for them, up to 1.5 s.
     */
    transports?:
        | {
              name: string;
              label?: string | null;
              req?: string | null;
              perEntry?: boolean;
              anchor: {x: number; z: number} | null;
              boundary?: {x: number; z: number; dir: number} | null;
              entries: {x: number; z: number}[];
              dx: number;
              dz: number;
              dfloor: number;
          }[]
        | null;
    /** Shops by keeper NPC: a keeper's nameplate gets a glyph whose click reports the shop's id. */
    shops?: {id: string; name: string; x: number; z: number; npcIds: number[]}[];
    onSelectShop?: (id: string) => void;
    /** Whether a click marks an entity of this kind selected in the view; default every kind. */
    selectOnClick?: (kind: string) => boolean;
    /**
     * Clicks command the selected bot: a left click runs the top menu entry by the client's priority,
     * a right click opens the menu of every action under the cursor.
     */
    walkTool?: boolean;
    /** A right click opens the menu of every action under the cursor for the selected bot, as `walkTool` does. */
    menu?: boolean;
    /**
     * The host's own entries for the ground tile under a right click or a held finger (z absolute), in the stock menu
     * after the selected bot's actions where `menu`, `walkTool` or `useItem` offer them, and before Cancel; with none,
     * and no bot's, no menu opens.
     */
    tileMenu?: TileMenu;
    /** A left click on the ground reports its tile through `onTilePick`; entity and label clicks keep their meaning. */
    pickTool?: boolean;
    onTilePick?: (tile: {x: number; z: number; floor: number}) => void;
    /** The tile a `pickTool` or `walkTool` click would land on, each time the cursor enters a new one. */
    onTileHover?: (tile: {x: number; z: number; floor: number}) => void;
    /** Given, the walk tool's "Walk here" reports the tile instead of walking the selected bot. */
    onWalkHere?: (tile: {x: number; z: number; floor: number}) => void;
    /** An armed "Use item with": the next world click uses it on what it lands on. */
    useItem?: UsedItem | null;
    /** The use was sent, or a walk cancelled it. */
    onUseItemDone?: () => void;
    onFlyingChange?: (flying: boolean) => void;
    /**
     * Whether the free camera is on: a perspective eye that flies anywhere, turned by a drag and moved by the keys
     * (W, A, S, D or the arrows; E or Space up, Q or C down; Shift faster) and the wheel.
     */
    onFreeCameraChange?: (on: boolean) => void;
    /** The cells still to fetch or build, whenever that count changes; 0 once everything queued is in. */
    onStreamPending?: (cells: number) => void;
    /** False while hidden: the view stays mounted, keeping its GPU state, but stops rendering. Default true. */
    visible?: boolean;
    /**
     * A camera shared with another view: written on every move, read when the view mounts (over the URL's) and when
     * it is revealed.
     */
    sharedView?: {current: SharedCamera | null};
    /** Whether the view keeps the URL's camera and toggles in step itself; default true. */
    writeUrl?: boolean;
    /**
     * False while the host has yet to hand the view its first world state: nothing is shown until it has, as nothing
     * is until every part of the view's first frame is built. Default true.
     */
    worldReady?: boolean;
    /**
     * Given, the view draws no loading indicator of its own but reports its progress: null once it shows its world,
     * which it does in one frame with everything in view built.
     */
    onLoading?: (loading: ViewLoading | null) => void;
    /** Given, the view draws no hover readout of its own and reports the readout's text, empty for none. */
    onHoverText?: (text: string) => void;
    /**
     * Told what a click would pick where the pointer is and the tile under it (z absolute), when either changes, with
     * the pointer's point in the page; nulls off the world.
     */
    onHoverPick?: (
        pick: PickedEntity | null,
        at: {x: number; y: number} | null,
        tile: {x: number; z: number} | null,
    ) => void;
    /** Told what a primary press would pick, as it lands: what `onPickEntity` is told if it ends as a click. */
    onPressPick?: (pick: PickedEntity | null) => void;
    /**
     * Where the compass is drawn: a host's own rail, null until its slot is laid out (no compass until then). Unset, the
     * view draws a {@link CameraRail} of its own over its right edge, holding the compass, or with `rail` false the
     * compass alone in its top right.
     */
    compassHost?: HTMLElement | null;
    /** Whether the view draws its own rail when no `compassHost` is set; default true. */
    rail?: boolean;
    /** The host's buttons in the view's own rail, in a group under the compass. */
    railButtons?: ReactNode;
    /**
     * The camera a double click or double tap on the compass eases to, on the ground floor; null or unset for
     * {@link landCamera}'s, under the bars of the region grid the compass is hosted in.
     */
    homeCamera?: () => SharedCamera | null | Promise<SharedCamera | null>;
    /** A double click or double tap on the compass, in place of the ease to {@link homeCamera}. */
    onCompassDoubleClick?: () => void;
    /**
     * While hidden, keeps loading and building what the shared camera would show, so revealing the view shows it at
     * once; default false.
     */
    warm?: boolean;
    /**
     * Shows a Layers button in the view's own rail, whose panel holds the view's own switches and then
     * `layerSwitches`; default true.
     */
    toolbar?: boolean;
    /** The host's switches in the view's own Layers panel, under the view's. */
    layerSwitches?: ReactNode;
    /** Leaves the sight outline's switch out of the view's own Layers panel. */
    hideSight?: boolean;
}

/**
 * The 3D world: baked mesh cells around the camera, shaded as the client's software rasterizer
 * shades them, with scenery and doors assembled live, entities, overlays and a toolbar. Map
 * orientation: east is +x, north -z, y up, one unit an engine unit.
 */
export function World3DView(props: World3DViewProps) {
    // A lost WebGL context is the view's failure, as one never had is: thrown to whatever holds the view. It is not
    // restored, since the regions keep no copy of what they uploaded.
    const [contextLost, setContextLost] = useState(false);
    if (contextLost) throw new Error("the 3D view's WebGL context was lost");
    const hostRef = useRef<HTMLDivElement | null>(null);
    const [tipRoot, setTipRoot] = useState<HTMLDivElement | null>(null);
    const [localFloorIndex, setLocalFloorIndex] = useState<number>(() =>
        floorIndexForKey(new URLSearchParams(location.search).get("floor")),
    );
    const [layersOpen, setLayersOpen] = useState(false);
    // Standalone the view keeps its own floor, seeded from `?floor=`; embedded, the host owns it.
    const floorIndex = props.floorIndex ?? localFloorIndex;
    const floor: FloorKey = floorKeyForIndex(floorIndex);
    // The floor drawn, which trails the one asked for until its cells in view are in, so the switch is one frame.
    const [shownFloorIndex, setShownFloorIndex] = useState(floorIndex);
    const shownFloor: FloorKey = floorKeyForIndex(shownFloorIndex);
    // Embedded this is a request the host may refuse: read floorIndex on the next render.
    const setFloorIndex = (i: number) => {
        const next = Math.max(0, Math.min(3, Math.trunc(i)));
        if (props.onFloorIndexChange) props.onFloorIndexChange(next);
        else setLocalFloorIndex(next);
    };
    const [roofsState, setRoofsState] = useState(() => new URLSearchParams(location.search).get("roofs") === "1");
    const [sightState, setSightState] = useState(() => new URLSearchParams(location.search).get("sight") !== "0");
    const [tagsState, setTagsState] = useState(() => new URLSearchParams(location.search).get("tags") === "1");
    const [clustersState, setClustersState] = useState(
        () => new URLSearchParams(location.search).get("clusters") === "1",
    );
    const [componentsState, setComponentsState] = useState(
        () => new URLSearchParams(location.search).get("components") === "1",
    );
    const [belowState, setBelowState] = useState(() => new URLSearchParams(location.search).get("below") === "1");
    const roofs = props.toggles?.roofs ?? roofsState;
    const sight = props.toggles?.sight ?? sightState;
    const tags = props.toggles?.tags ?? tagsState;
    const clusters = props.toggles?.clusters ?? clustersState;
    const components = props.toggles?.components ?? componentsState;
    const below = props.toggles?.below ?? belowState;
    const all = {roofs, sight, tags, clusters, components, below};
    const setRoofs = (v: boolean) =>
        props.onTogglesChange ? props.onTogglesChange({...all, roofs: v}) : setRoofsState(v);
    const setSight = (v: boolean) =>
        props.onTogglesChange ? props.onTogglesChange({...all, sight: v}) : setSightState(v);
    const setTags = (v: boolean) =>
        props.onTogglesChange ? props.onTogglesChange({...all, tags: v}) : setTagsState(v);
    const setClusters = (v: boolean) =>
        props.onTogglesChange && props.toggles?.clusters !== undefined
            ? props.onTogglesChange({...all, clusters: v})
            : setClustersState(v);
    const setComponents = (v: boolean) =>
        props.onTogglesChange && props.toggles?.components !== undefined
            ? props.onTogglesChange({...all, components: v})
            : setComponentsState(v);
    const setBelow = (v: boolean) =>
        props.onTogglesChange && props.toggles?.below !== undefined
            ? props.onTogglesChange({...all, below: v})
            : setBelowState(v);
    const [status, setStatus] = useState("loading manifest…");
    const [hover, setHover] = useState<string>("");
    // The static spawn table, fetched until it loads: every spawn nobody sees is drawn as a ghost.
    const [npcSpawns, setNpcSpawns] = useState<NpcSpawnInfo[]>([]);
    useEffect(() => {
        let stop = false;
        let retry: ReturnType<typeof setTimeout> | undefined;
        const load = () =>
            fetchNpcSpawns()
                .then((s) => {
                    if (!stop) setNpcSpawns(s);
                })
                .catch(() => {
                    if (!stop) retry = setTimeout(() => void load(), 5000);
                });
        void load();
        return () => {
            stop = true;
            clearTimeout(retry);
        };
    }, []);
    const [flying, setFlying] = useState(false);
    const flightRef = useRef<{start: number} | null>(null);
    // Turns the free camera on or off, once the view is up.
    const freeCameraRef = useRef<((on: boolean) => void) | null>(null);
    // Set by snapNext, cleared by the first entity update after it.
    const snapNextRef = useRef(false);
    const captureFps = readCaptureFps();
    // Recording needs a user gesture for its folder picker, so the Record button starts it through this.
    const startCaptureRef = useRef<((size: {w: number; h: number} | null) => Promise<void>) | null>(null);
    // The recording size, from `?size=WxH`; blank records at the canvas size.
    const [captureRes, setCaptureRes] = useState(() => new URLSearchParams(location.search).get("size") ?? "");
    // Per observer, the last server tick whose projectiles were launched: an observer stays in the list
    // until a newer one replaces it, and must not launch its shots again on every render.
    const projTickRef = useRef(new Map<string, number>());
    const assembledFromRef = useRef<unknown[] | null>(null);
    const projSeqRef = useRef(0);
    const projFlightsRef = useRef<ProjectileFlight[]>([]);
    // The walk tool's option menu: each entry's verb, its target in the client's colour, and what it runs.
    const [ctxMenu, setCtxMenu] = useState<{
        x: number;
        y: number;
        entries: {
            verb: string;
            target?: string;
            tcolor?: string;
            count?: number;
            suffix?: string;
            scolor?: string;
            prio: number;
            run?: () => void;
        }[];
    } | null>(null);
    const ctxMenuOpenRef = useRef(false);
    ctxMenuOpenRef.current = ctxMenu != null;
    // An open menu closes on Escape and on a press anywhere off the view, as a press on the view closes it.
    const menuOpen = ctxMenu != null;
    useEffect(() => {
        if (!menuOpen) return;
        const keys = (e: KeyboardEvent) => {
            if (e.key === "Escape") setCtxMenu(null);
        };
        const press = (e: PointerEvent) => {
            if (!(e.target instanceof Node && tipRoot?.contains(e.target))) setCtxMenu(null);
        };
        document.addEventListener("keydown", keys);
        document.addEventListener("pointerdown", press, true);
        return () => {
            document.removeEventListener("keydown", keys);
            document.removeEventListener("pointerdown", press, true);
        };
    }, [menuOpen, tipRoot]);
    const adoptUrlRef = useRef<(() => void) | null>(null);
    useEffect(() => {
        props.onFlyingChange?.(flying);
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [flying]);
    const [freeCamera, setFreeCamera] = useState(false);
    useEffect(() => {
        props.onFreeCameraChange?.(freeCamera);
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [freeCamera]);
    const toggleFly = () => {
        if (flightRef.current) {
            flightRef.current = null;
            setFlying(false);
        } else {
            freeCameraRef.current?.(false);
            flightRef.current = {start: performance.now()};
            setFlying(true);
        }
    };
    useEffect(() => {
        // Keeps the floor on the followed entity's, read from the raw props: assembly drops everything off the
        // shown floor, including the entity that would say to switch.
        if (props.followTile) {
            const f = Math.floor(props.followTile.z / 944);
            if (f !== floorIndex) setFloorIndex(f);
            return;
        }
        const name = props.follow;
        if (!name) return;
        const lc = name.toLowerCase();
        const key = /^(npc|pl):(\d+)$/.exec(name);
        let f = key ? undefined : (props.observers ?? []).find((x) => x.username.toLowerCase() === lc)?.position?.floor;
        if (key) {
            const rows = key[1] === "npc" ? props.world?.npcs : props.world?.players;
            const e = (rows ?? []).find((n) => n.serverIndex === Number(key[2]));
            if (e) f = Math.floor(e.z / 944);
        } else if (f == null) {
            const pl = (props.world?.players ?? []).find((p) => p.name?.toLowerCase() === lc);
            if (pl) f = Math.floor(pl.z / 944);
        }
        if (f != null && f !== floorIndex) setFloorIndex(f);
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [props.follow, props.followTile, props.observers, props.world]);
    // No dependency list: the commands close over this render's floor and setters.
    useImperativeHandle(props.ref, () => ({
        panTo(at) {
            const f = Math.max(0, Math.min(3, at.floor));
            if (f !== floorIndex) setFloorIndex(f);
            panToRef.current?.(at.x, at.z - f * 944);
        },
        snapNext() {
            snapNextRef.current = true;
        },
        toggleFly,
        toggleFreeCamera() {
            freeCameraRef.current?.(!freeCamera);
        },
        zoomBy(factor) {
            zoomByRef.current?.(factor);
        },
        home() {
            homeViewRef.current?.();
        },
        easeTo(cam) {
            return easeToRef.current?.(cam) ?? Promise.resolve();
        },
        adoptShared() {
            adoptUrlRef.current?.();
        },
    }));
    // A reveal adopts the shared camera and draws a frame before the browser paints, so the view never shows a frame
    // of where it was, and its entities are placed where they are now rather than glided there.
    useLayoutEffect(() => {
        if (props.visible === false) return;
        revealRef.current?.();
    }, [props.visible]);
    const stateRef = useRef<{
        manifest: WorldMeshManifest | null;
        floor: FloorKey;
        wantFloor: FloorKey;
        roofs: boolean;
        sight: boolean;
        tags: boolean;
        clusters: boolean;
        components: boolean;
        below: boolean;
        focusBot: {x: number; z: number};
        entities: Entity3D[];
        entitiesRev: number;
        groundItems: GroundItem3D[];
        observed: LiveSceneryRow[];
        observedDoors: LiveSceneryRow[];
        observedRev: number;
        respawnGhosts: {plane: number; x: number; z: number; id: number; t: number}[];
        route: RoutePoint[] | null;
        plan: RoutePoint[] | null;
        reachable: ReadonlySet<number> | null;
        trail: TrailPoint[] | null;
    }>({
        manifest: null,
        floor: "ground",
        wantFloor: "ground",
        roofs: false,
        sight: true,
        tags: true,
        clusters: false,
        components: false,
        below: false,
        focusBot: props.focus ?? {x: 120, z: 640},
        entities: [],
        entitiesRev: 0,
        groundItems: [],
        observed: [],
        observedDoors: [],
        observedRev: 0,
        respawnGhosts: [],
        route: null,
        plan: null,
        reachable: null,
        trail: null,
    });

    // The scene effect runs once, so it reads props, the floor setter and the toggles through refs.
    const propsRef = useRef(props);
    propsRef.current = props;
    const panToRef = useRef<((x: number, zLocal: number) => void) | null>(null);
    const zoomByRef = useRef<((factor: number) => void) | null>(null);
    const revealRef = useRef<(() => void) | null>(null);
    const [loading, setLoading] = useState<ViewLoading | null>({done: 0, total: 1, holding: false});
    const compassRef = useRef<HTMLDivElement | null>(null);
    const compassCanvasRef = useRef<HTMLCanvasElement | null>(null);
    // The compass's canvas follows its box wherever the box is mounted, as when the host moves it.
    const holdCompass = (el: HTMLDivElement | null) => {
        compassRef.current = el;
        // Moving the canvas would end a press on it: its pointer capture goes with a move.
        const canvas = compassCanvasRef.current;
        if (el && canvas && canvas.parentElement !== el) el.appendChild(canvas);
    };
    const homeViewRef = useRef<(() => void) | null>(null);
    const easeToRef = useRef<((cam: SharedCamera) => Promise<void>) | null>(null);
    const [ownCompassHost, setOwnCompassHost] = useState<HTMLDivElement | null>(null);
    // A host's rail holds the compass once its slot is laid out; else the view's own rail does, unless it has none.
    const hostRail = props.compassHost !== undefined;
    const ownRail = !hostRail && (props.rail ?? true);
    const compassSlot = hostRail ? props.compassHost : ownRail ? ownCompassHost : null;
    // Zoom buttons for a mouse; a finger pinches.
    const {layout, hover: canHover} = useLayoutClass();
    // When the compass was last clicked, so a second click soon after reads as a double click, mouse or touch.
    const compassClickAtRef = useRef(0);
    const clickCompass = () => {
        const now = performance.now();
        const double = now - compassClickAtRef.current < COMPASS_DOUBLE_MS;
        compassClickAtRef.current = double ? 0 : now;
        if (!double) homeViewRef.current?.();
        else if (props.onCompassDoubleClick) props.onCompassDoubleClick();
        else {
            setFloorIndex(0);
            void Promise.resolve()
                .then(() => props.homeCamera?.() ?? null)
                .catch(() => null)
                .then(
                    (cam) =>
                        cam ??
                        landCamera(
                            "world",
                            hostRef.current,
                            compassSlot?.closest(".ov-grid")?.parentNode ?? null,
                            stateRef.current.manifest?.botXTiles,
                        ),
                )
                .then((home) => easeToRef.current?.(home));
        }
    };
    const setFloorIndexRef = useRef(setFloorIndex);
    setFloorIndexRef.current = setFloorIndex;
    stateRef.current.floor = shownFloor;
    stateRef.current.wantFloor = floor;
    stateRef.current.roofs = roofs;
    stateRef.current.sight = sight;
    stateRef.current.tags = tags;
    stateRef.current.clusters = clusters;
    stateRef.current.components = components;
    stateRef.current.below = below;
    stateRef.current.route = props.route ?? null;
    stateRef.current.plan = props.plan ?? null;
    stateRef.current.reachable = props.reachableComponents ?? null;
    stateRef.current.trail = props.trail ?? null;
    if (props.focus) stateRef.current.focusBot = props.focus;

    // The entity set for the shown floor, assembled only while visible and only when an input changed:
    // the view re-renders for every hover and label its host hands it.
    const assemblyInputs = [
        shownFloor,
        props.layers?.bots,
        props.layers?.npcs,
        props.layers?.players,
        props.layers?.npcSpawns,
        props.layers?.shops,
        props.world,
        props.shops,
        props.observers,
        props.selectedBot,
        props.npcRespawns,
        props.objectRespawns,
        props.spawnsHiddenIn,
        props.spawnGhosts,
        npcSpawns,
    ];
    const assembledFrom = assembledFromRef.current;
    const assemblyChanged = assembledFrom === null || assemblyInputs.some((v, i) => !Object.is(v, assembledFrom[i]));
    if (props.visible !== false && assemblyChanged) {
        assembledFromRef.current = assemblyInputs;
        const plane = kindsFor(shownFloor).plane;
        const out: Entity3D[] = [];
        const seenNpc = new Set<number>();
        const showBots = props.layers?.bots !== false;
        const showNpcs = props.layers?.npcs !== false;
        const showPlayers = props.layers?.players !== false;
        const showSpawns = props.layers?.npcSpawns !== false;
        const pooled = props.world;
        const shopByNpc = new Map<number, string>();
        if (props.layers?.shops !== false) {
            for (const sh of props.shops ?? []) {
                for (const nid of sh.npcIds) shopByNpc.set(nid, sh.id);
            }
        }
        const ownIndexes = new Set<number>();
        for (const b of props.observers ?? []) {
            const offline = b.offline === true;
            // Observers are in the pooled players too and must not draw twice; an offline observer's old index
            // may belong to someone else by now.
            if (!offline && b.serverIndex != null) ownIndexes.add(b.serverIndex);
            const pos = b.position;
            if (showBots && pos?.floor === plane) {
                out.push({
                    key: `bot:${b.username}`,
                    kind: "bot",
                    x: pos.x,
                    z: pos.z - pos.floor * 944,
                    name: b.username,
                    selected: b.username === props.selectedBot,
                    inCombat: b.inCombat ?? false,
                    appearance: b.appearance,
                    skulled: b.skulled,
                    offline,
                    dir: b.dir,
                    hp: b.hits,
                    maxHp: b.maxHits,
                    dmg: b.dmg,
                    dmgTick: b.dmg != null ? b.serverTick : null,
                    msg: b.msg,
                    msgTick: b.msgTick,
                    bubble: b.bubble,
                    bubbleTick: b.bubbleTick,
                    sleeping: b.sleeping,
                    snapSeq: b.snapSeq,
                    ringColor: b.ringColor,
                    ringColorFirst: b.ringColorFirst,
                });
            }
        }
        if (pooled) {
            // An NPC is its spawn's at its index only while it is the spawn's kind: another kind there is another NPC,
            // keyed apart, and the spawn's ghost still stands.
            const spawnKind = new Map(npcSpawns.map((s) => [s.serverIndex, s.id]));
            for (const n of showNpcs ? pooled.npcs : []) {
                if (Math.floor(n.z / 944) !== plane) continue;
                const kind = spawnKind.get(n.serverIndex);
                const own = kind == null || kind === n.id;
                if (own) seenNpc.add(n.serverIndex);
                out.push({
                    key: own ? `npc:${n.serverIndex}` : `npc:${n.serverIndex}:${n.id}`,
                    kind: "npc",
                    x: n.x,
                    z: n.z % 944,
                    name: n.name,
                    inCombat: n.inCombat,
                    npcId: n.id,
                    dir: n.dir,
                    hp: n.hp,
                    maxHp: n.maxHp,
                    dmg: n.dmg,
                    dmgTick: n.dmgTick,
                    msg: n.msg,
                    msgTick: n.msgTick,
                    shopId: shopByNpc.get(n.id),
                    ringColor: n.ringColor,
                    ringColorFirst: n.ringColorFirst,
                    tagColor: n.tagColor,
                    tagAlways: n.tagAlways,
                    tagOutline: n.tagOutline,
                    tagStrong: n.tagStrong,
                });
            }
            for (const pl of showPlayers ? pooled.players : []) {
                if (Math.floor(pl.z / 944) !== plane || ownIndexes.has(pl.serverIndex)) continue;
                out.push({
                    key: `pl:${pl.serverIndex}`,
                    kind: "player",
                    x: pl.x,
                    z: pl.z % 944,
                    name: pl.name,
                    inCombat: pl.inCombat,
                    appearance: pl.appearance,
                    dir: pl.dir,
                    combatLvl: pl.combatLvl,
                    skulled: pl.skulled,
                    hp: pl.hp,
                    maxHp: pl.maxHp,
                    dmg: pl.dmg,
                    dmgTick: pl.dmgTick,
                    msg: pl.msg,
                    msgTick: pl.msgTick,
                    bubble: pl.bubble,
                    bubbleTick: pl.bubbleTick,
                    ringColor: pl.ringColor,
                    ringColorFirst: pl.ringColorFirst,
                    tagColor: pl.tagColor,
                    tagAlways: pl.tagAlways,
                    tagOutline: pl.tagOutline,
                    tagStrong: pl.tagStrong,
                    sees: pl.sees,
                });
            }
        }
        const pendingByIdx = new Map<number, NpcRespawn>();
        for (const g of showSpawns ? (props.npcRespawns ?? []) : []) {
            pendingByIdx.set(g.serverIndex, g);
        }
        // A spawn whose NPC nobody sees is a ghost, with its respawn window where one is known.
        const hidden = props.spawnsHiddenIn;
        const respawningOnly = props.spawnGhosts === "respawning";
        for (const s of showSpawns ? npcSpawns : []) {
            if (Math.floor(s.z / 944) !== plane || seenNpc.has(s.serverIndex)) continue;
            if (respawningOnly && !pendingByIdx.has(s.serverIndex)) continue;
            const lz = s.z % 944;
            if (hidden && s.x >= hidden.x0 && s.x <= hidden.x1 && lz >= hidden.z0 && lz <= hidden.z1) continue;
            const pend = pendingByIdx.get(s.serverIndex);
            out.push({
                key: `npc:${s.serverIndex}`,
                kind: "npc",
                x: s.x,
                z: s.z % 944,
                name: s.name,
                inCombat: false,
                npcId: s.id,
                ghost: true,
                shopId: shopByNpc.get(s.id),
                respawnTicks: pend?.t ?? null,
                respawnTicksMin: pend?.tMin ?? null,
                respawnAssumed: pend?.assumed ?? null,
                respawnCheckedAgo: pend?.checkedAgo ?? null,
            });
        }
        stateRef.current.entities = out;
        stateRef.current.entitiesRev++;

        const ground: GroundItem3D[] = [];
        for (const g of pooled?.groundItems ?? []) {
            if (Math.floor(g.z / 944) !== plane) continue;
            ground.push({
                id: g.id,
                x: g.x,
                z: g.z % 944,
                name: g.name,
                amount: g.amount,
                noted: g.noted,
                privateItem: g.privateItem,
            });
        }
        stateRef.current.groundItems = ground;

        stateRef.current.observed = pooled?.objects ?? [];
        stateRef.current.observedDoors = pooled?.wallObjects ?? [];
        stateRef.current.observedRev++;

        const rGhosts: {plane: number; x: number; z: number; id: number; t: number}[] = [];
        const seenRg = new Set<string>();
        for (const o of props.objectRespawns ?? []) {
            const op = Math.floor(o.z / 944);
            const k = `${op}:${o.x},${o.z % 944}`;
            if (seenRg.has(k)) continue;
            seenRg.add(k);
            rGhosts.push({plane: op, x: o.x, z: o.z % 944, id: o.id, t: o.t});
        }
        stateRef.current.respawnGhosts = rGhosts;

        {
            const ownIdx = new Map<number, string>();
            for (const b of props.observers ?? []) {
                if (b.serverIndex != null) ownIdx.set(b.serverIndex, b.username);
            }
            const byKey = new Map<string, Entity3D>();
            for (const e of out) byKey.set(e.key, e);
            const now = performance.now();
            // One flight per shot, however many observers saw it.
            const fired = new Set<string>();
            for (const b of props.observers ?? []) {
                if (b.serverTick == null) continue;
                if (projTickRef.current.get(b.username) === b.serverTick) continue;
                projTickRef.current.set(b.username, b.serverTick);
                for (const p of b.projectiles ?? []) {
                    const k = `${p.sprite}:${p.fromNpc ? "n" : "p"}${p.from}:` + `${p.toPlayer ? "p" : "n"}${p.to}`;
                    if (fired.has(k)) continue;
                    fired.add(k);
                    const fromKey = p.fromNpc
                        ? `npc:${p.from}`
                        : ownIdx.has(p.from)
                          ? `bot:${ownIdx.get(p.from)}`
                          : `pl:${p.from}`;
                    const toKey = !p.toPlayer
                        ? `npc:${p.to}`
                        : ownIdx.has(p.to)
                          ? `bot:${ownIdx.get(p.to)}`
                          : `pl:${p.to}`;
                    const fe = byKey.get(fromKey);
                    const te = byKey.get(toKey);
                    if (!fe || !te) continue;
                    projFlightsRef.current.push({
                        key: `f${projSeqRef.current++}`,
                        sprite: p.sprite,
                        fromKey,
                        toKey,
                        start: now,
                        fx: fe.x,
                        fz: fe.z,
                        tx: te.x,
                        tz: te.z,
                    });
                }
            }
            projFlightsRef.current = projFlightsRef.current.filter((f) => now - f.start < PROJECTILE_FLIGHT_MS + 200);
        }
    }

    useEffect(() => {
        const host = hostRef.current;
        if (!host) return;
        // Every listener this effect adds is removed with it; the host outlives the effect.
        const listening = new AbortController();

        let capturing = false;
        let captureSize: {w: number; h: number} | null = null;

        const renderer = new THREE.WebGLRenderer({
            // A touch screen's pixels are fine enough without it, and its multisampled buffers are memory a phone's
            // tab lacks.
            antialias: !matchMedia("(pointer: coarse)").matches,
            // Frame grabs read the drawing buffer after the draw; only paid for while recording.
            preserveDrawingBuffer: captureFps > 0,
            // Figures mark their pixels, which the ceilings drawn after them leave uncovered.
            stencil: true,
        });
        renderer.setPixelRatio(sceneDevicePixelRatio());
        renderer.domElement.addEventListener("webglcontextlost", () => setContextLost(true), {
            signal: listening.signal,
        });
        host.appendChild(renderer.domElement);
        const scene = new THREE.Scene();
        // Drawn after the scene, over it: what must lie over everything the scene draws, against its depth.
        const postScene = new THREE.Scene();
        // Interlaced, drawn over everything: the background's colour on every other row of the drawing buffer's pixels,
        // the top row left as the scene drew it.
        const interlaceScene = new THREE.Scene();
        const interlaceUniforms = {
            height: {value: 1},
            color: {value: new THREE.Vector3()},
        };
        const interlaceMask = new THREE.Mesh(
            new THREE.PlaneGeometry(2, 2),
            new THREE.ShaderMaterial({
                uniforms: interlaceUniforms,
                vertexShader: "void main() { gl_Position = vec4(position.xy, 0.0, 1.0); }",
                fragmentShader: `uniform float height;
uniform vec3 color;
void main() {
    if (mod(floor(height - gl_FragCoord.y), 2.0) < 1.0) discard;
    gl_FragColor = vec4(color, 1.0);
}`,
                depthTest: false,
                depthWrite: false,
            }),
        );
        interlaceMask.frustumCulled = false;
        interlaceScene.add(interlaceMask);
        const interlaceRgb = {r: 0, g: 0, b: 0};
        // Where the frame drew its entities.
        let spritesDrawnAt: InView = () => true;
        // Whether a ceiling group is drawn this frame, for the pass after the scene.
        let ceilingsDrawn = false;
        const drawFrame = () => {
            renderer.render(scene, camera);
            const interlaced = propsRef.current.interlace === true;
            if (postScene.children.length === 0 && !interlaced && !ceilingsDrawn) return;
            const auto = renderer.autoClear;
            renderer.autoClear = false;
            if (ceilingsDrawn) {
                const mask = camera.layers.mask;
                const background = scene.background;
                // A colour background clears the frame on every render, even without autoClear.
                scene.background = null;
                camera.layers.set(CEILING_LAYER);
                renderer.render(scene, camera);
                camera.layers.mask = mask;
                scene.background = background;
            }
            if (postScene.children.length > 0) renderer.render(postScene, camera);
            if (interlaced) {
                interlaceUniforms.height.value = renderer.getContext().drawingBufferHeight;
                // The canvas takes the scene's shaders' colours as they are, sRGB.
                (scene.background as THREE.Color).getRGB(interlaceRgb, THREE.SRGBColorSpace);
                interlaceUniforms.color.value.set(interlaceRgb.r, interlaceRgb.g, interlaceRgb.b);
                renderer.render(interlaceScene, camera);
            }
            renderer.autoClear = auto;
        };
        scene.background = new THREE.Color(0x10101a);
        // The loop updates world matrices once a frame itself, rather than three renders walking the whole
        // scene; the root sits at identity, so it never needs recomposing either.
        scene.matrixWorldAutoUpdate = false;
        scene.matrixAutoUpdate = false;

        const ortho = new THREE.OrthographicCamera(-1, 1, 1, -1, -400000, 400000);
        ortho.layers.enable(UNPICKED_LAYER);
        // The free camera: an eye anywhere, looking along yaw and pitch, which may look up as well as down.
        const persp = new THREE.PerspectiveCamera(FREE_FOV_DEG, 1, FREE_NEAR, FREE_FAR);
        persp.layers.enable(UNPICKED_LAYER);
        let camera: THREE.OrthographicCamera | THREE.PerspectiveCamera = ortho;
        const eye = new THREE.Vector3();
        // The orthographic view's height while the free camera flies, which it comes back to.
        let orthoZoom = 0;
        const compass = new CompassGizmo();
        compassCanvasRef.current = compass.canvas;
        compassRef.current?.appendChild(compass.canvas);

        const target = new THREE.Vector3();
        const q0 = new URLSearchParams(location.search);
        const num = (v: string | null): number | null => {
            if (v == null) return null;
            const n = parseFloat(v);
            return Number.isFinite(n) ? n : null;
        };
        const shared0 = props.sharedView?.current ?? null;
        let yaw = ((shared0?.yaw ?? num(q0.get("yaw")) ?? HOME_YAW) * Math.PI) / 180;
        let pitch = ((shared0?.pitch ?? num(q0.get("pitch")) ?? HOME_PITCH) * Math.PI) / 180;
        const PITCH_MIN = 0.02;
        const PITCH_MAX = 1.5533;
        pitch = Math.max(PITCH_MIN, Math.min(PITCH_MAX, pitch));
        const DIST = 200000;

        let worldMaxUnits = 1024 * 128;
        // The camera's eases in flight (the compass's, the zoom buttons'), each stepped at the top of the frame, before
        // anything reads the camera: one stepped in a callback of its own would move it after the frame had placed what
        // depends on it, the clouds' depth pass included. Each takes the time now and is dropped once it returns false.
        const cameraEases = new Set<(now: number) => boolean>();
        // Until the manifest has placed the camera, its moves are not the shared camera's.
        let cameraPlaced = false;
        // The URL follows the camera only once it has been still a moment, and never the same URL twice:
        // in some browsers every replaceState costs a history query on the main thread.
        const URL_SETTLE_MS = 500;
        let urlTimer: ReturnType<typeof setTimeout> | null = null;
        let cameraMovedAt = 0;
        // What makes a frame due besides input and the camera, set where it happens: when the soonest overlay asks to
        // be drawn again; a count of the cells built, which arrive between frames; whether animated scenery is drawn.
        let overlayDueAt = Infinity;
        let sceneRev = 0;
        let sceneryAnimating = false;
        let urlWritten = `${location.pathname}${location.search}`;
        const syncUrl = () => {
            if (urlTimer || propsRef.current.writeUrl === false) return;
            urlTimer = setTimeout(function write() {
                const still = performance.now() - cameraMovedAt;
                if (still < URL_SETTLE_MS) {
                    urlTimer = setTimeout(write, URL_SETTLE_MS - still);
                    return;
                }
                urlTimer = null;
                const manifest = stateRef.current.manifest;
                if (!manifest) return;
                const worldWidthUnits = manifest.botXTiles * 128;
                const p = new URLSearchParams(location.search);
                p.set("floor", stateRef.current.floor);
                p.set("roofs", stateRef.current.roofs ? "1" : "0");
                p.set("sight", stateRef.current.sight ? "1" : "0");
                p.set("tags", stateRef.current.tags ? "1" : "0");
                if (stateRef.current.clusters) p.set("clusters", "1");
                else p.delete("clusters");
                if (stateRef.current.components) p.set("components", "1");
                else p.delete("components");
                if (stateRef.current.below) p.set("below", "1");
                else p.delete("below");
                p.set("x", ((worldWidthUnits - target.x) / 128).toFixed(1));
                p.set("z", (target.z / 128).toFixed(1));
                p.set("zoom", ((camera === persp ? orthoZoom : viewHeightUnits) / 128).toFixed(1));
                // The free camera's height over y 0, in tiles; its x and z are the eye's.
                if (camera === persp) p.set("eye", (eye.y / 128).toFixed(2));
                else p.delete("eye");
                p.set("yaw", ((yaw * 180) / Math.PI).toFixed(1));
                p.set("pitch", ((pitch * 180) / Math.PI).toFixed(1));
                const url = `${location.pathname}?${p}`;
                if (url === urlWritten) return;
                urlWritten = url;
                history.replaceState(null, "", url);
            }, URL_SETTLE_MS);
        };

        const applyCamera = () => {
            cameraMovedAt = performance.now();
            const MARGIN = 40 * 128;
            const cp = Math.cos(pitch);
            if (camera === persp) {
                eye.x = Math.max(-MARGIN, Math.min(worldMaxUnits + MARGIN, eye.x));
                eye.y = Math.max(-3000, Math.min(MARGIN, eye.y));
                eye.z = Math.max(-MARGIN, Math.min(worldMaxUnits + MARGIN, eye.z));
                // The point under the eye stands in for the view's centre: what streams first, and what is shared.
                target.set(eye.x, 0, eye.z);
                persp.position.copy(eye);
                persp.up.set(0, 1, 0);
                persp.lookAt(eye.x - cp * Math.sin(yaw), eye.y - Math.sin(pitch), eye.z - cp * Math.cos(yaw));
            } else {
                target.x = Math.max(-MARGIN, Math.min(worldMaxUnits + MARGIN, target.x));
                target.y = Math.max(-3000, Math.min(3000, target.y));
                target.z = Math.max(-MARGIN, Math.min(worldMaxUnits + MARGIN, target.z));
                ortho.position.set(
                    target.x + DIST * cp * Math.sin(yaw),
                    target.y + DIST * Math.sin(pitch),
                    target.z + DIST * cp * Math.cos(yaw),
                );
                ortho.up.set(0, 1, 0);
                ortho.lookAt(target);
            }
            compass.setView(yaw, pitch);
            const sv = propsRef.current.sharedView;
            const mf = stateRef.current.manifest;
            if (sv && mf && cameraPlaced) {
                sv.current = {
                    x: (mf.botXTiles * 128 - target.x) / 128,
                    z: target.z / 128,
                    zoom: (camera === persp ? orthoZoom : viewHeightUnits) / 128,
                    yaw: (yaw * 180) / Math.PI,
                    pitch: (Math.max(PITCH_MIN, Math.min(PITCH_MAX, pitch)) * 180) / Math.PI,
                };
            }
            syncUrl();
            window.__w3d = {
                target: {x: target.x, y: target.y, z: target.z},
                yaw,
                pitch,
                viewHeightUnits,
            };
        };

        // The camera's right and screen-up vectors in world space; panning and zooming along them is exact
        // in an orthographic view at any pitch.
        const screenBasis = () => {
            const sy = Math.sin(yaw);
            const cy = Math.cos(yaw);
            const sp = Math.sin(pitch);
            const cp = Math.cos(pitch);
            return {
                right: new THREE.Vector3(cy, 0, -sy),
                up: new THREE.Vector3(-sp * sy, cp, -sp * cy),
            };
        };

        // Slides the target along the view axis back to y 0, invisible in an orthographic view, so the
        // target's vertical clamp never eats a pan. Skipped at grazing pitch, where it would shove the
        // target far off.
        const regroundTarget = () => {
            const sp = Math.sin(pitch);
            if (sp < 0.15 || target.y === 0) return;
            const t = target.y / sp;
            const cp = Math.cos(pitch);
            target.x -= cp * Math.sin(yaw) * t;
            target.z -= cp * Math.cos(yaw) * t;
            target.y = 0;
        };

        // The GPU pick: one render of a 1 px frustum at the cursor gives both the packed id of what is drawn
        // there (attachment 0) and its depth (attachment 1), each after alpha discard, so cut-outs pass
        // through. The readback stalls the pipeline, so hovers render at the end of a frame and read at the
        // start of the next.
        const pickRT = new THREE.WebGLRenderTarget(1, 1, {count: 2});
        const idBuf = new Uint8Array(4);
        const pickBuf = new Uint8Array(4);
        const pickCam = new THREE.OrthographicCamera();
        const pickPersp = new THREE.PerspectiveCamera();
        // Where a pick was taken: the cursor, its offset from the view's centre in engine units (orthographic) and in NDC.
        interface PickAt {
            x: number;
            y: number;
            vx: number;
            vy: number;
            ndcX: number;
            ndcY: number;
        }
        let pickReady: PickAt | null = null;
        let pickInFlight: PickAt | null = null;

        const renderPickAt = (clientX: number, clientY: number): boolean => {
            const r = canvasRect;
            if (!r.width || !r.height) return false;
            const ndcX = ((clientX - r.left) / r.width) * 2 - 1;
            const ndcY = -(((clientY - r.top) / r.height) * 2 - 1);
            const vx = ndcX * ortho.right;
            const vy = ndcY * ortho.top;
            let pc: THREE.Camera;
            if (camera === persp) {
                // The two pixels about the cursor, as the orthographic pick's frustum spans.
                const pp = pickPersp.copy(persp);
                pp.setViewOffset(r.width, r.height, clientX - r.left - 1, clientY - r.top - 1, 2, 2);
                pc = pp;
            } else {
                const eps = (2 * ortho.right) / r.width;
                const po = pickCam.copy(ortho);
                po.left = vx - eps;
                po.right = vx + eps;
                po.bottom = vy - eps;
                po.top = vy + eps;
                po.updateProjectionMatrix();
                pc = po;
            }
            pc.layers.disable(UNPICKED_LAYER);
            pc.layers.enable(CEILING_LAYER);
            const prevTarget = renderer.getRenderTarget();
            const prevClear = renderer.getClearColor(new THREE.Color());
            const prevAlpha = renderer.getClearAlpha();
            const prevBackground = scene.background;
            // The white clear reads as a miss both ways: depth past 1, and id alpha 255, as terrain's.
            scene.background = null;
            for (const m of materials.values()) {
                m.uniforms.pickMode.value = 1;
                m.blending = THREE.NoBlending;
                m.depthWrite = true;
            }
            const hidden: THREE.Object3D[] = [];
            // Rings, sprites and overlays stay out, or they would block objects and skew ground points.
            for (const child of scene.children) {
                if (child.userData.noPick && child.visible) {
                    child.visible = false;
                    hidden.push(child);
                }
            }
            renderer.setRenderTarget(pickRT);
            renderer.setClearColor(0xffffff, 1);
            renderer.clear();
            renderer.render(scene, pc);
            for (const child of hidden) child.visible = true;
            renderer.setRenderTarget(prevTarget);
            renderer.setClearColor(prevClear, prevAlpha);
            scene.background = prevBackground;
            for (const m of materials.values()) {
                m.uniforms.pickMode.value = 0;
                m.blending = m.userData.blending as THREE.Blending;
                m.depthWrite = m.userData.depthWrite as boolean;
            }
            pickInFlight = {x: clientX, y: clientY, vx, vy, ndcX, ndcY};
            return true;
        };

        const consumePick = () => {
            if (!pickInFlight) return;
            renderer.readRenderTargetPixels(pickRT, 0, 0, 1, 1, idBuf, undefined, 0);
            renderer.readRenderTargetPixels(pickRT, 0, 0, 1, 1, pickBuf, undefined, 1);
            pickReady = pickInFlight;
            pickInFlight = null;
        };

        // A hover resolves at the point the loop already rendered; a click renders and reads inline.
        const ensurePickAt = (clientX: number, clientY: number): PickAt | null => {
            if (pickReady?.x === clientX && pickReady.y === clientY) return pickReady;
            if (!renderPickAt(clientX, clientY)) return null;
            consumePick();
            return pickReady;
        };

        const surfacePoint = (clientX: number, clientY: number): THREE.Vector3 | null => {
            const ready = ensurePickAt(clientX, clientY);
            if (!ready) return null;
            const {vx, vy} = ready;
            const d = pickBuf[0] / 255 + pickBuf[1] / (255 * 255) + pickBuf[2] / (255 * 255 * 255);
            if (camera === persp) {
                // The clear packs to more than 1; a perspective depth crowds toward 1 with distance.
                if (d >= 1) return null;
                return new THREE.Vector3(ready.ndcX, ready.ndcY, d * 2 - 1).unproject(persp);
            }
            window.__pickDebug = {
                buf: [pickBuf[0], pickBuf[1], pickBuf[2], pickBuf[3]],
                d,
                vx,
                vy,
                near: camera.near,
                far: camera.far,
            };
            if (d >= 0.9999) return null;
            const distForward = camera.near + d * (camera.far - camera.near);
            const {right, up} = screenBasis();
            const viewDir = new THREE.Vector3(
                -Math.cos(pitch) * Math.sin(yaw),
                -Math.sin(pitch),
                -Math.cos(pitch) * Math.cos(yaw),
            );
            return camera.position
                .clone()
                .addScaledVector(right, vx)
                .addScaledVector(up, vy)
                .addScaledVector(viewDir, distForward);
        };

        const raycaster = new THREE.Raycaster();
        // The cursor on the y 0 plane, kept near the view: at shallow pitch the horizon maps absurdly far away.
        const groundPoint = (clientX: number, clientY: number): THREE.Vector3 | null => {
            const r = renderer.domElement.getBoundingClientRect();
            if (r.width === 0 || r.height === 0) return null;
            const ndc = new THREE.Vector2(
                ((clientX - r.left) / r.width) * 2 - 1,
                -((clientY - r.top) / r.height) * 2 + 1,
            );
            raycaster.setFromCamera(ndc, camera);
            const t = -raycaster.ray.origin.y / raycaster.ray.direction.y;
            if (!isFinite(t) || t < 0) return null;
            const p = raycaster.ray.origin.clone().addScaledVector(raycaster.ray.direction, t);
            const maxR = camera === persp ? FREE_FAR : 2 * Math.hypot(ortho.right, ortho.top);
            const off = p.clone().sub(target);
            off.y = 0;
            if (off.length() > maxR) {
                p.sub(off).add(off.setLength(maxR));
            }
            return p;
        };
        const groundTile = (cx: number, cy: number): {x: number; z: number} | null => {
            const p = groundPoint(cx, cy);
            const mf = stateRef.current.manifest;
            if (!p || !mf) return null;
            return {
                x: Math.max(0, Math.floor((mf.botXTiles * 128 - p.x) / 128)),
                z: Math.max(0, Math.floor(p.z / 128)),
            };
        };
        let areaDrag = false;

        /**
         * The tile under the cursor on the terrain as drawn, from a ray marched against the floor's heights: no
         * scene pick, so the hovered tile follows the pointer in the frame after it moves. Null off the world.
         */
        const terrainTile = (cx: number, cy: number): {x: number; z: number} | null => {
            const mf = stateRef.current.manifest;
            const r = renderer.domElement.getBoundingClientRect();
            if (!mf || r.width === 0 || r.height === 0) return null;
            raycaster.setFromCamera(
                new THREE.Vector2(((cx - r.left) / r.width) * 2 - 1, -((cy - r.top) / r.height) * 2 + 1),
                camera,
            );
            const {origin: o, direction: d} = raycaster.ray;
            if (d.y > -1e-3) return null;
            const W = mf.botXTiles * 128;
            const ground = (t: number) => {
                const x = o.x + d.x * t,
                    z = o.z + d.z * t;
                return o.y + d.y * t - surfaceAt((W - x) / 128 - 0.5, z / 128 - 0.5);
            };
            // From where the ray is above any terrain down to below it, in steps of a quarter tile, and only while
            // it is over the floor: a ray near the horizon crosses the world, not the whole height band's length.
            let lo = Math.max(0, (o.y - TERRAIN_TOP) / -d.y);
            let end = (o.y - TERRAIN_BOTTOM) / -d.y;
            for (const [p, v, max] of [
                [o.x, d.x, W],
                [o.z, d.z, FLOOR_TILES * 128],
            ]) {
                if (Math.abs(v) < 1e-9) {
                    if (p < 0 || p > max) return null;
                    continue;
                }
                const t0 = (0 - p) / v,
                    t1 = (max - p) / v;
                lo = Math.max(lo, Math.min(t0, t1));
                end = Math.min(end, Math.max(t0, t1));
            }
            if (end <= lo) return null;
            const step = 32 / Math.max(0.05, Math.hypot(d.x, d.z) + Math.abs(d.y));
            let hi = lo;
            while (hi < end && ground(hi) > 0) {
                lo = hi;
                hi += step;
            }
            if (hi >= end) return null;
            for (let k = 0; k < 10; k++) {
                const mid = (lo + hi) / 2;
                if (ground(mid) > 0) lo = mid;
                else hi = mid;
            }
            const x = Math.floor((W - (o.x + d.x * hi)) / 128);
            const z = Math.floor((o.z + d.z * hi) / 128);
            return x >= 0 && z >= 0 && x < mf.botXTiles && z < FLOOR_TILES ? {x, z} : null;
        };
        // The tile the pointer is over by the terrain, the hover highlight's while no entity or object is hovered.
        let pointerTile: {x: number; z: number} | null = null;
        // Whether the last pick found an entity, object, wall or item, whose highlight the terrain's tile leaves be.
        let hoveringThing = false;

        // Rotates camera and target together about `pivot`, then re-anchors the target where the view axis
        // meets y 0, so the camera can never sink under the world.
        const rotateAboutPivot = (pivot: THREE.Vector3, dYaw: number, dPitch: number) => {
            // The free camera turns where it stands.
            if (camera === persp) {
                yaw += dYaw;
                pitch = Math.max(-FREE_PITCH_LIMIT, Math.min(FREE_PITCH_LIMIT, pitch + dPitch));
                applyCamera();
                return;
            }
            const dp = Math.max(PITCH_MIN, Math.min(PITCH_MAX, pitch + dPitch)) - pitch;
            const right = new THREE.Vector3(Math.cos(yaw), 0, -Math.sin(yaw));
            const q = new THREE.Quaternion()
                .setFromAxisAngle(new THREE.Vector3(0, 1, 0), dYaw)
                // Rotating by +a about `right` lowers the pitch, hence the negation.
                .multiply(new THREE.Quaternion().setFromAxisAngle(right, -dp));
            const newCam = ortho.position.clone().sub(pivot).applyQuaternion(q).add(pivot);
            const newTgt = target.clone().sub(pivot).applyQuaternion(q).add(pivot);
            const d = newCam.sub(newTgt);
            const len = d.length();
            pitch = Math.max(PITCH_MIN, Math.min(PITCH_MAX, Math.asin(Math.max(-1, Math.min(1, d.y / len)))));
            yaw = Math.atan2(d.x, d.z);
            const dirY = Math.sin(pitch);
            if (dirY >= 0.15) {
                const t0 = -newTgt.y / dirY;
                target.set(newTgt.x + (d.x / len) * t0, 0, newTgt.z + (d.z / len) * t0);
            } else {
                target.copy(newTgt);
                target.y = Math.max(-3000, Math.min(3000, target.y));
            }
            applyCamera();
        };

        let hostW = 800,
            hostH = 600;
        const canvasRect = {left: 0, top: 0, width: 0, height: 0};
        // Layout reads, taken at the top of a frame while last frame's layout is still clean; read mid-frame,
        // after the overlays have written their transforms, each would force a layout.
        const readLayout = () => {
            hostW = host.clientWidth || 800;
            hostH = host.clientHeight || 600;
            const r = renderer.domElement.getBoundingClientRect();
            canvasRect.left = r.left;
            canvasRect.top = r.top;
            canvasRect.width = r.width;
            canvasRect.height = r.height;
        };

        const q = new URLSearchParams(location.search);
        let viewHeightUnits = (shared0?.zoom ?? num(q.get("zoom")) ?? 60) * 128;
        let aspect = 1;
        // Which tiles' entities and items may show through the camera now, `viewProj` its view-projection.
        const viewTest = (viewProj: THREE.Matrix4, worldWidthUnits: number, extraShare = 0): InView =>
            camera === persp
                ? inPerspectiveViewOf(viewProj, worldWidthUnits, extraShare, FREE_SPRITE_REACH)
                : inViewOf(viewProj, worldWidthUnits, ortho.right - ortho.left, viewHeightUnits, extraShare);
        // A zoom alone: the drawing buffer keeps its size.
        const fitFrustum = () => {
            ortho.left = (-viewHeightUnits * aspect) / 2;
            ortho.right = (viewHeightUnits * aspect) / 2;
            ortho.top = viewHeightUnits / 2;
            ortho.bottom = -viewHeightUnits / 2;
            ortho.updateProjectionMatrix();
            if (persp.aspect !== aspect) {
                persp.aspect = aspect;
                persp.updateProjectionMatrix();
            }
        };
        const resize = () => {
            const w = captureSize ? captureSize.w : host.clientWidth || 800;
            const h = captureSize ? captureSize.h : host.clientHeight || 600;
            renderer.setPixelRatio(captureSize ? 1 : sceneDevicePixelRatio());
            // While recording, the backing store is exactly the capture size and the on-screen size is untouched.
            renderer.setSize(w, h, !captureSize);
            aspect = w / h;
            fitFrustum();
            readLayout();
            cameraMovedAt = performance.now();
            // Resizing clears the drawing buffer: draw again before it is painted, or a shown view flashes empty. The
            // whole frame, post scene and all, or what lies over the scene (the clouds) flashes out.
            if (presented && !capturing) drawFrame();
        };
        const ro = new ResizeObserver(resize);
        ro.observe(host);

        // Takes the shared camera when this view is revealed: its centre, zoom, and its yaw and pitch where it has them.
        const adoptShared = () => {
            const manifest = stateRef.current.manifest;
            if (!manifest) return;
            const sv = propsRef.current.sharedView?.current;
            if (!sv) return;
            setFree(false);
            const worldWidthUnits = manifest.botXTiles * 128;
            target.set(worldWidthUnits - sv.x * 128, 0, sv.z * 128);
            if (sv.yaw != null) yaw = (sv.yaw * Math.PI) / 180;
            if (sv.pitch != null) pitch = Math.max(PITCH_MIN, Math.min(PITCH_MAX, (sv.pitch * Math.PI) / 180));
            if (sv.zoom > 0) viewHeightUnits = sv.zoom * 128;
            resize();
            applyCamera();
        };
        adoptUrlRef.current = adoptShared;
        // Lands the camera on a floor-local tile, zooming in first when the view is too far out to read.
        panToRef.current = (x: number, zLocal: number) => {
            const mf = stateRef.current.manifest;
            if (!mf) return;
            setFree(false);
            target.x = mf.botXTiles * 128 - (x * 128 + 64);
            target.z = zLocal * 128 + 64;
            if (viewHeightUnits > 120 * 128) {
                viewHeightUnits = 60 * 128;
                resize();
            }
            applyCamera();
        };
        // Eases back to north-up at HOME_PITCH about the view centre, the short way round. Each frame
        // applies a delta, so a drag mid-turn composes with it.
        // Each camera ease takes a number, and a frame of an ease that is no longer the newest does nothing.
        let easeGen = 0;
        // Until when an ease to a whole camera (the compass's reset) runs, which a click on the compass leaves be.
        let easeToUntil = 0;
        homeViewRef.current = () => {
            if (flightRef.current || performance.now() < easeToUntil) return;
            const dYaw = Math.atan2(Math.sin(-yaw), Math.cos(-yaw));
            const dPitch = (HOME_PITCH * Math.PI) / 180 - pitch;
            if (Math.abs(dYaw) < 1e-4 && Math.abs(dPitch) < 1e-4) return;
            const gen = ++easeGen;
            const start = performance.now();
            let applied = 0;
            cameraEases.add((now) => {
                if (gen !== easeGen) return false;
                const s = Math.min(1, (now - start) / CAMERA_EASE_MS);
                const eased = s * s * (3 - 2 * s);
                const k = eased - applied;
                rotateAboutPivot(target.clone(), dYaw * k, dPitch * k);
                applied = eased;
                return s < 1;
            });
        };
        // Eases centre, zoom (in log, so it feels even), yaw the short way round, and pitch to `cam`'s.
        easeToRef.current = (cam: SharedCamera) =>
            new Promise<void>((done) => {
                const mf = stateRef.current.manifest;
                if (!mf || flightRef.current) {
                    done();
                    return;
                }
                setFree(false);
                const gen = ++easeGen;
                const W = mf.botXTiles * 128;
                const from = {x: target.x, z: target.z, h: Math.log(viewHeightUnits), yaw, pitch};
                const to = {
                    x: W - cam.x * 128,
                    z: cam.z * 128,
                    h: Math.log(Math.max(1, cam.zoom) * 128),
                    yaw: cam.yaw != null ? (cam.yaw * Math.PI) / 180 : yaw,
                    pitch:
                        cam.pitch != null
                            ? Math.max(PITCH_MIN, Math.min(PITCH_MAX, (cam.pitch * Math.PI) / 180))
                            : pitch,
                };
                const dYaw = Math.atan2(Math.sin(to.yaw - from.yaw), Math.cos(to.yaw - from.yaw));
                const there =
                    Math.abs(to.x - from.x) < 1 &&
                    Math.abs(to.z - from.z) < 1 &&
                    Math.abs(to.h - from.h) < 1e-4 &&
                    Math.abs(dYaw) < 1e-4 &&
                    Math.abs(to.pitch - from.pitch) < 1e-4;
                if (there) {
                    done();
                    return;
                }
                const start = performance.now();
                easeToUntil = start + CAMERA_EASE_MS;
                cameraEases.add((now) => {
                    if (gen !== easeGen) {
                        done();
                        return false;
                    }
                    const s = Math.min(1, (now - start) / CAMERA_EASE_MS);
                    const e = s * s * (3 - 2 * s);
                    target.set(from.x + (to.x - from.x) * e, 0, from.z + (to.z - from.z) * e);
                    viewHeightUnits = Math.exp(from.h + (to.h - from.h) * e);
                    yaw = from.yaw + dYaw * e;
                    pitch = from.pitch + (to.pitch - from.pitch) * e;
                    // A zoom alone: a resize would clear the canvas and draw it again without the post scene.
                    fitFrustum();
                    applyCamera();
                    if (s >= 1) done();
                    return s < 1;
                });
            });

        // The free camera takes over from where the view showed its centre, as far off as a perspective eye sees it
        // as tall; it hands back the view it took, centred under the eye and looking down at least as steeply as the
        // home pitch.
        const FREE_TAN = Math.tan(((FREE_FOV_DEG / 2) * Math.PI) / 180);
        const setFree = (on: boolean) => {
            if (on === (camera === persp)) return;
            if (on && !stateRef.current.manifest) return;
            // A newer generation ends every ease in flight on its next step, settling an easeTo's promise.
            easeGen++;
            easeToUntil = 0;
            if (on) {
                if (flightRef.current) {
                    flightRef.current = null;
                    setFlying(false);
                }
                const d = Math.min(FREE_START_MAX, viewHeightUnits / 2 / FREE_TAN);
                const cp = Math.cos(pitch);
                eye.set(
                    target.x + d * cp * Math.sin(yaw),
                    target.y + d * Math.sin(pitch),
                    target.z + d * cp * Math.cos(yaw),
                );
                orthoZoom = viewHeightUnits;
                viewHeightUnits = FREE_DETAIL_UNITS;
                camera = persp;
            } else {
                target.set(eye.x, 0, eye.z);
                viewHeightUnits = orthoZoom;
                pitch = Math.max((HOME_PITCH * Math.PI) / 180, Math.min(PITCH_MAX, pitch));
                camera = ortho;
                freeKeys.clear();
            }
            overlayHost.camera = camera;
            fitFrustum();
            applyCamera();
            setFreeCamera(on);
        };
        freeCameraRef.current = setFree;

        interface HoverObj {
            id: number;
            dir: number;
            name: string;
            ax: number;
            az: number;
        }
        // Scenery by every tile it covers, so an object larger than a tile matches on any of them.
        const sceneryByTile = new Map<string, HoverObj[]>();
        Promise.all([fetchScenery(), fetchSceneryAtlasIndex()])
            .then(([placements, atlas]) => {
                for (const pl of placements) {
                    const ck = cellKeyOf(pl.floor, pl.x, pl.z);
                    let arr = placementsByCell.get(ck);
                    if (!arr) placementsByCell.set(ck, (arr = []));
                    arr.push(pl);
                    staticByTile.set(tileKeyOf(pl.floor, pl.x, pl.z), pl);
                }
                instancedModels = null;
                for (const key of terrainReady) dirtyCells.add(key);
                const meta = new Map<string, {name: string; tw: number; th: number}>();
                for (const e of atlas.entries) {
                    meta.set(`${e.id}_${e.dir}`, {name: e.name, tw: e.tw, th: e.th});
                }
                for (const pl of placements) {
                    const m = meta.get(`${pl.id}_${pl.dir}`);
                    const tw = m?.tw ?? 1;
                    const th = m?.th ?? 1;
                    const obj: HoverObj = {
                        id: pl.id,
                        dir: pl.dir,
                        name: m?.name ?? `object ${pl.id}`,
                        ax: pl.x,
                        az: pl.z,
                    };
                    for (let dx = 0; dx < tw; dx++) {
                        for (let dz = 0; dz < th; dz++) {
                            const key = `${pl.floor}:${pl.x + dx},${pl.z + dz}`;
                            let arr = sceneryByTile.get(key);
                            if (!arr) sceneryByTile.set(key, (arr = []));
                            arr.push(obj);
                        }
                    }
                }
            })
            .catch(() => {
                /* hover works without names */
            });

        type HoverReq = {kind: "canvas"; x: number; y: number} | {kind: "plate"; key: string} | {kind: "none"};
        // The latest hover request, drained once per frame: one pick per rendered frame however fast the
        // mouse moves, and one path, so a nameplate and the scene are never both lit.
        let pendingHover: HoverReq | null = null;
        let canvasCursor: {x: number; y: number} | null = null;
        let hoverWanted = false;
        let hoverPendingRead = false;
        let lastHoverText = "";
        let lastPickHover: {x: number; z: number; floor: number} | null = null;
        // The sticky hover tile: a pick on a wall face sits on the tile boundary, so the hovered tile only
        // switches once the pick moves HOVER_TILE_HYST past it.
        let hoverTileX: number | null = null;
        let hoverTileZ: number | null = null;
        let hoverPlane = kindsFor(stateRef.current.floor).plane;
        // The readout reports absolute z, as the server does, so a coordinate can be pasted elsewhere.
        const hoverText = (tgt: Target): string => {
            if (!tgt) return "";
            const plane = kindsFor(stateRef.current.floor).plane;
            const zAbs = (zl: number) => zl + plane * 944;
            if (tgt.type === "entity" && propsRef.current.plainLabels) {
                // What a public viewer is told: no key, id or index.
                const who = tgt.name ?? (tgt.kind === "player" ? "Player" : "NPC");
                return (
                    `${who} · tile ${Math.round(tgt.x)},${zAbs(Math.round(tgt.z))}` +
                    (tgt.inCombat ? " · in combat" : "")
                );
            }
            if (propsRef.current.plainLabels && (tgt.type === "object" || tgt.type === "wall")) {
                // Scenery and boundaries by name and tile alone, as the 2D map's public readout names them.
                const at = tgt.type === "object" ? `${tgt.ax},${zAbs(tgt.az)}` : `${tgt.x},${zAbs(tgt.z)}`;
                return `${tgt.name} · tile ${at}`;
            }
            if (tgt.type === "entity") {
                return (
                    `${tgt.kind} ${tgt.name ?? tgt.key}` +
                    (tgt.npcId != null ? ` (id ${tgt.npcId})` : "") +
                    ` · tile ${Math.round(tgt.x)},${zAbs(Math.round(tgt.z))}` +
                    (tgt.inCombat ? " · in combat" : "")
                );
            } else if (tgt.type === "object") {
                return (
                    `${tgt.name} (id ${tgt.id}, dir ${tgt.dir},` +
                    ` anchor ${tgt.ax},${zAbs(tgt.az)}, ${tgt.w}x${tgt.h})`
                );
            } else if (tgt.type === "wall") {
                return `${tgt.name} (boundary ${tgt.id}, dir ${tgt.dir},` + ` edge ${tgt.x},${zAbs(tgt.z)})`;
            } else if (tgt.type === "grounditem") {
                const pile = stateRef.current.groundItems.filter(
                    (g) => Math.round(g.x) === Math.round(tgt.x) && Math.round(g.z) === Math.round(tgt.z),
                );
                const top = pile.find((g) => g.id === tgt.id) ?? pile.at(0);
                return groundItemHover(
                    tgt.name,
                    Math.round(tgt.x),
                    zAbs(Math.round(tgt.z)),
                    top?.amount ?? null,
                    Math.max(0, pile.length - 1),
                );
            }
            return `tile ${tgt.x},${zAbs(tgt.z)}` + ` · h ${heightAt(tgt.x, tgt.z).toFixed(0)}`;
        };
        // The one place hover is applied; React state is touched only when the readout text changes.
        const commitHover = (tgt: Target) => {
            applyHover(tgt);
            reportHoverPick(tgt);
            const hg = propsRef.current.pickTool || propsRef.current.walkTool ? hoverGround : null;
            if (hg && (hg.x !== lastPickHover?.x || hg.z !== lastPickHover.z)) {
                lastPickHover = {x: hg.x, z: hg.z, floor: hg.floor};
                propsRef.current.onTileHover?.(lastPickHover);
            }
            const text = hoverText(tgt);
            if (text !== lastHoverText) {
                lastHoverText = text;
                const report = propsRef.current.onHoverText;
                if (report) report(text);
                else setHover(text);
            }
        };
        const resolveHover = (clientX: number, clientY: number) => {
            if (!stateRef.current.manifest) return;
            commitHover(resolveTarget(clientX, clientY, true));
        };
        const hoverPlate = (key: string) => {
            const e = entityLayer.current().find((c) => c.key === key);
            commitHover(e ? {type: "entity", ...e} : null);
        };

        interface Drag {
            mode: "rotate" | "pan";
            button: number;
            pointerId: number;
            lastX: number;
            lastY: number;
            downX: number;
            downY: number;
            pivot: THREE.Vector3 | null;
            plateKey: string | null;
            shopId?: string | null;
            tagClick?: {pool: TagPool; key: string} | null;
            transport?: {name: string; dx: number; dz: number; dfloor: number} | null;
            noClick?: boolean;
            moved?: number;
            /** Past the click's slack: the camera follows the pointer. */
            dragging?: boolean;
            /**
             * The finger left on the glass as a pinch or twist ends: it pans a free camera on, but never lets go of a
             * follow, which the gesture zoomed or turned about.
             */
            afterGesture?: boolean;
        }
        let drag: Drag | null = null;

        // The followed entity's point at y 0, or null. While it answers, the camera belongs to it: panning is
        // off and rotation orbits it.
        // What is followed, a held tile as much as an entity, under one name the frame loop shares.
        const followName = (): string | null => {
            const tile = propsRef.current.followTile;
            return tile ? `${tile.x},${tile.z}` : (propsRef.current.follow ?? null);
        };
        const followPoint = (): THREE.Vector3 | null => {
            const mf = stateRef.current.manifest;
            if (!mf) return null;
            const name = followName();
            if (!name) return null;
            const tile = propsRef.current.followTile;
            const b = tile ? {x: tile.x, z: tile.z % 944} : followedEntity(entityLayer.current(), name);
            return b ? new THREE.Vector3(mf.botXTiles * 128 - (b.x * 128 + 64), 0, b.z * 128 + 64) : null;
        };
        // An orbit by a drag of the pointer, `dx` pixels across and `dy` down: the right button's on the view, and any
        // press's on the compass, as a CAD program's view gizmo orbits.
        const orbitBy = (pivot: THREE.Vector3, dx: number, dy: number) =>
            rotateAboutPivot(pivot, -dx * ORBIT_RAD_PER_PX, dy * ORBIT_RAD_PER_PX);
        dragPad(
            compass.canvas,
            (dx, dy) => {
                if (flightRef.current) return;
                // A drag takes the camera from any ease in flight.
                easeGen++;
                easeToUntil = 0;
                orbitBy(followPoint() ?? target, dx, dy);
            },
            listening.signal,
        );

        const breakFollow = (pan: Drag): boolean => {
            const onBreak = propsRef.current.onFollowBreak;
            const name = followName();
            if (!onBreak || !name || !panLetsGo(pan, LOCK_PX)) return false;
            // Asks the host to drop it: the camera follows what the host names, and nothing of its own, so the host
            // naming it again takes the camera again.
            onBreak();
            return true;
        };

        // How far a press may wander and still be a click: a hand on a mouse moves a pixel or two as it clicks.
        const CLICK_PX = 4;
        const LOCK_PX = CLICK_PX;
        // A fingertip rolls further than a mouse as it taps.
        const TOUCH_CLICK_PX = 10;
        const clickPx = (e: PointerEvent) => (e.pointerType === "touch" ? TOUCH_CLICK_PX : CLICK_PX);
        // A finger held still this long opens the menu a right click does.
        const LONG_PRESS_MS = 500;
        let longPress: ReturnType<typeof setTimeout> | undefined;
        const cancelLongPress = () => {
            clearTimeout(longPress);
            longPress = undefined;
        };
        // A camera drag takes pointer lock once past the click threshold, so it never runs out of screen.
        const lockCapable = pointerLockTrusted();
        let lockOwner: number | null = null;
        // Taking the lock teleports the cursor, and some browsers report that as motion no event can tell
        // apart, so the drag stops steering from the request until one sample has been seen under the lock.
        let lockPhase: "idle" | "pending" | "engaged" = "idle";
        // Where a request answers with a promise, the promise reports its failure, so the error event of a request
        // being retried leaves the drag's claim to the lock alone.
        let lockPromised = false;
        const isLocked = () => document.pointerLockElement === host;
        const wantLock = (pointerId: number) => {
            if (lockOwner != null || isLocked()) return;
            if (typeof host.requestPointerLock !== "function") return;
            lockOwner = pointerId;
            lockPhase = "pending";
            const clear = () => {
                lockOwner = null;
                lockPhase = "idle";
            };
            try {
                // Raw device deltas where supported; retried plain where rejected. A denial leaves the drag unlocked.
                const req: unknown = (host.requestPointerLock as (o?: {unadjustedMovement?: boolean}) => unknown)({
                    unadjustedMovement: true,
                });
                if (req instanceof Promise) {
                    lockPromised = true;
                    req.catch(() => {
                        try {
                            const again: unknown = host.requestPointerLock();
                            if (again instanceof Promise) again.catch(clear);
                        } catch {
                            clear();
                        }
                    });
                }
            } catch {
                clear();
            }
        };
        // Set while the view releases the lock itself, so the change event is not taken for the browser's.
        let selfExit = false;
        const dropLock = () => {
            lockOwner = null;
            lockPhase = "idle";
            if (isLocked()) {
                selfExit = true;
                document.exitPointerLock();
            }
        };
        const onLockChange = () => {
            if (isLocked()) {
                lockPhase = "engaged";
                // A flick can end the drag before the lock lands; nothing else would release it.
                if (!drag) dropLock();
                return;
            }
            lockOwner = null;
            lockPhase = "idle";
            if (selfExit) {
                selfExit = false;
                return;
            }
            // The browser dropped the lock mid-drag: end the drag rather than steer with a hidden cursor.
            drag = null;
        };
        const onLockError = () => {
            if (lockPromised) return;
            lockOwner = null;
            lockPhase = "idle";
        };
        document.addEventListener("pointerlockchange", onLockChange);
        document.addEventListener("pointerlockerror", onLockError);

        // Touch: one finger pans and taps; two pinch to zoom, twist to yaw (and zoom) and drag vertically to pitch, each
        // gesture held to the one it sets off as.
        const pointers = new Map<number, {x: number; y: number}>();
        interface Gesture {
            dist: number;
            midX: number;
            midY: number;
            angle: number;
            pivot: THREE.Vector3 | null;
            mode: TwoFingerGesture;
        }
        let gesture: Gesture | null = null;

        // Zooms by `factor` keeping the view-plane point under the cursor fixed; while following, about the
        // centre instead, since the target is the followed entity's.
        const zoomAbout = (clientX: number, clientY: number, factor: number) => {
            const r = renderer.domElement.getBoundingClientRect();
            const ndcX = r.width ? ((clientX - r.left) / r.width) * 2 - 1 : 0;
            const ndcY = r.height ? -(((clientY - r.top) / r.height) * 2 - 1) : 0;
            if (camera === persp) {
                raycaster.setFromCamera(new THREE.Vector2(ndcX, ndcY), persp);
                eye.addScaledVector(raycaster.ray.direction, -Math.log(factor) * FREE_ZOOM_UNITS);
                applyCamera();
                return;
            }
            const halfW = ortho.right;
            const halfH = ortho.top;
            const oldH = viewHeightUnits;
            viewHeightUnits = Math.min(1024 * 128, Math.max(6 * 128, viewHeightUnits * factor));
            const f = viewHeightUnits / oldH;
            fitFrustum();
            if (!followPoint()) {
                const {right, up} = screenBasis();
                target.addScaledVector(right, ndcX * halfW * (1 - f)).addScaledVector(up, ndcY * halfH * (1 - f));
            }
            regroundTarget();
            applyCamera();
        };

        const twoPointer = () => {
            const [a, b] = [...pointers.values()];
            return {
                a,
                b,
                dist: Math.hypot(a.x - b.x, a.y - b.y),
                midX: (a.x + b.x) / 2,
                midY: (a.y + b.y) / 2,
                angle: Math.atan2(b.y - a.y, b.x - a.x),
            };
        };
        const startGesture = () => {
            const {a, b, ...p} = twoPointer();
            gesture = {
                ...p,
                pivot: surfacePoint(p.midX, p.midY) ?? groundPoint(p.midX, p.midY),
                mode: new TwoFingerGesture(a, b),
            };
        };
        const applyGesture = (timeMs: number) => {
            if (!gesture || pointers.size < 2) return;
            const p = twoPointer();
            const mode = gesture.mode.update(p.a, p.b, timeMs);
            if (mode != null && mode !== "pitch" && gesture.dist > 0 && p.dist > 0) {
                zoomAbout(p.midX, p.midY, gesture.dist / p.dist);
            }
            if (mode === "rotate" || mode === "pitch") {
                let dYaw = p.angle - gesture.angle;
                if (dYaw > Math.PI) dYaw -= 2 * Math.PI;
                else if (dYaw < -Math.PI) dYaw += 2 * Math.PI;
                const dPitch = (p.midY - gesture.midY) * 0.008;
                const pivot = followPoint() ?? gesture.pivot ?? target;
                if (mode === "rotate") rotateAboutPivot(pivot, -dYaw, 0);
                else rotateAboutPivot(pivot, 0, dPitch);
            }
            gesture.dist = p.dist;
            gesture.midX = p.midX;
            gesture.midY = p.midY;
            gesture.angle = p.angle;
        };

        const el = renderer.domElement;
        el.style.touchAction = "none";
        host.style.touchAction = "none";
        // Input listens on the host, not the canvas, so it still arrives over the nameplates floating above.
        host.addEventListener("contextmenu", (e) => e.preventDefault(), {signal: listening.signal});
        host.addEventListener(
            "pointerdown",
            (e) => {
                if (flightRef.current) {
                    flightRef.current = null;
                    setFlying(false);
                }
                if (e.pointerType === "touch") {
                    pointers.set(e.pointerId, {x: e.clientX, y: e.clientY});
                    host.setPointerCapture(e.pointerId);
                    cancelLongPress();
                    if (pointers.size >= 2) {
                        drag = null;
                        pendingHover = {kind: "none"};
                        if (pointers.size === 2) startGesture();
                        return;
                    }
                }
                if (e.button !== 0 && e.button !== 1 && e.button !== 2) return;
                pendingHover = {kind: "none"};
                const gripEl =
                    e.button === 0
                        ? e.target instanceof Element
                            ? e.target.closest<HTMLElement>("[data-grip]")
                            : null
                        : null;
                if (gripEl && areaRect) {
                    const [kx, kz] = (gripEl.dataset.grip ?? "").split(":");
                    areaGrip = {
                        kx: kx === "null" ? null : (kx as "x0" | "x1"),
                        kz: kz === "null" ? null : (kz as "z0" | "z1"),
                    };
                    areaGripCursor = gripEl.style.cursor;
                    el.style.cursor = areaGripCursor;
                    host.setPointerCapture(e.pointerId);
                    return;
                }
                if (propsRef.current.areaTool && e.button === 0 && !e.shiftKey) {
                    const at = groundTile(e.clientX, e.clientY);
                    if (at) {
                        areaDrag = true;
                        areaRect = {x0: at.x, z0: at.z, x1: at.x, z1: at.z};
                        areaRectDirty = true;
                        host.setPointerCapture(e.pointerId);
                        return;
                    }
                }
                // Left drag pans, middle or right rotates, shift-left rotates for trackpads; a press that never
                // drags is a click.
                const mode = e.button === 0 && !e.shiftKey ? "pan" : "rotate";
                // Or the middle button starts the browser's autoscroll.
                if (e.button === 1) e.preventDefault();
                // What the press landed on is read now: pointer capture retargets every later event to the host.
                const plate = e.target instanceof Element ? e.target.closest<HTMLElement>("[data-entity-key]") : null;
                drag = {
                    mode,
                    button: e.button,
                    pointerId: e.pointerId,
                    lastX: e.clientX,
                    lastY: e.clientY,
                    downX: e.clientX,
                    downY: e.clientY,
                    moved: 0,
                    pivot:
                        mode === "rotate"
                            ? (followPoint() ?? surfacePoint(e.clientX, e.clientY) ?? groundPoint(e.clientX, e.clientY))
                            : null,
                    plateKey: plate?.dataset.entityKey ?? null,
                    shopId:
                        (e.target instanceof Element ? e.target.closest<HTMLElement>("[data-shop-id]") : null)?.dataset
                            .shopId ?? null,
                    transport: transportRowAt(e.target),
                    tagClick: resolveTagClick(e.target),
                };
                window.__w3dPivot = drag.pivot ? {x: drag.pivot.x, y: drag.pivot.y, z: drag.pivot.z} : null;
                host.setPointerCapture(e.pointerId);
                const pressed = propsRef.current.onPressPick;
                if (pressed && e.button === 0) {
                    const plateKey = drag.plateKey;
                    const plateEnt = plateKey ? entityLayer.current().find((c) => c.key === plateKey) : null;
                    pressed(
                        toPicked(
                            rawPickOf(plateEnt ? {type: "entity", ...plateEnt} : resolveTarget(e.clientX, e.clientY)),
                        ),
                    );
                }
                if (e.pointerType === "touch" && menuWanted()) {
                    const held = drag;
                    longPress = setTimeout(() => {
                        longPress = undefined;
                        if (drag !== held || held.dragging || gesture) return;
                        held.noClick = true;
                        openMenu(held.downX, held.downY);
                    }, LONG_PRESS_MS);
                }
            },
            {signal: listening.signal},
        );
        host.addEventListener(
            "pointermove",
            (e) => {
                if (areaGrip) {
                    const at = groundTile(e.clientX, e.clientY);
                    if (at) areaGrip = resizeArea(areaGrip, at);
                    return;
                }
                if (areaDrag) {
                    const at = groundTile(e.clientX, e.clientY);
                    if (at && areaRect) {
                        areaRect.x1 = at.x;
                        areaRect.z1 = at.z;
                        areaRectDirty = true;
                    }
                    return;
                }
                if (e.pointerType === "touch" && pointers.has(e.pointerId)) {
                    pointers.set(e.pointerId, {x: e.clientX, y: e.clientY});
                    if (gesture && pointers.size >= 2) {
                        applyGesture(e.timeStamp);
                        return;
                    }
                }
                if (!drag) {
                    const plate =
                        e.target instanceof Element ? e.target.closest<HTMLElement>("[data-entity-key]") : null;
                    // The tile under the pointer is lit at once; what stands on it follows from the frame's pick.
                    if (!plate && e.target === el) {
                        const t = terrainTile(e.clientX, e.clientY);
                        if (t?.x !== pointerTile?.x || t?.z !== pointerTile?.z) {
                            pointerTile = t;
                            if (t && !hoveringThing) setTileHighlights([t]);
                        }
                    }
                    pendingHover = plate?.dataset.entityKey
                        ? {kind: "plate", key: plate.dataset.entityKey}
                        : e.target === el
                          ? {kind: "canvas", x: e.clientX, y: e.clientY}
                          : {kind: "none"};
                    return;
                }
                const locked = isLocked();
                // The camera keeps still while the press may yet be a click, then catches up in one step, so a pan
                // stays under the pointer.
                if (
                    !drag.dragging &&
                    !locked &&
                    Math.hypot(e.clientX - drag.downX, e.clientY - drag.downY) < clickPx(e)
                ) {
                    return;
                }
                cancelLongPress();
                drag.dragging = true;
                let dx = locked ? e.movementX : e.clientX - drag.lastX;
                let dy = locked ? e.movementY : e.clientY - drag.lastY;
                drag.lastX = e.clientX;
                drag.lastY = e.clientY;
                if (lockPhase !== "idle") {
                    if (lockPhase === "engaged") lockPhase = "idle";
                    dx = 0;
                    dy = 0;
                }
                drag.moved = (drag.moved ?? 0) + Math.hypot(dx, dy);
                // The free camera looks about with every drag: a mouse's as a game's mouse look, a finger's as if
                // dragging the world past.
                const looking = camera === persp;
                if ((drag.mode === "rotate" || looking) && drag.moved >= LOCK_PX && e.pointerType === "mouse") {
                    drag.noClick = true;
                    if (lockCapable) wantLock(drag.pointerId);
                }
                if (looking) {
                    // A pixel of the pointer turns the view a pixel's worth at its centre, as fine as the screen.
                    const radPerPx =
                        ((FREE_FOV_DEG * Math.PI) / 180 / Math.max(1, hostH)) * (e.pointerType === "touch" ? -1 : 1);
                    rotateAboutPivot(target, -dx * radPerPx, dy * radPerPx);
                } else if (drag.mode === "rotate") {
                    orbitBy(followPoint() ?? drag.pivot ?? target, dx, dy);
                } else if (breakFollow(drag) || !followPoint()) {
                    const wpp = viewHeightUnits / (renderer.domElement.clientHeight || 600);
                    const {right, up} = screenBasis();
                    target.addScaledVector(right, -dx * wpp).addScaledVector(up, dy * wpp);
                    regroundTarget();
                    applyCamera();
                }
            },
            {signal: listening.signal},
        );
        // A menu entry's `prio` is the client's MenuItemAction value, so sorting gives the client's menu order
        // and its left click: the top entry. Walk here at 920 beats Trade at 2810 and loses to Talk-to at 720.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/enumerations/MenuItemAction.java#L41
        interface MenuEntry {
            verb: string;
            target?: string;
            tcolor?: string;
            /** How many of the target the entry stands for, ` x count` after it past 1. */
            count?: number;
            suffix?: string;
            scolor?: string;
            prio: number;
            run?: () => void;
        }

        // The client's level-difference colours for an attack entry.
        const levelColor = (delta: number) =>
            delta < -9
                ? "#ff0000"
                : delta < -6
                  ? "#ff3000"
                  : delta < -3
                    ? "#ff7000"
                    : delta < 0
                      ? "#ffb000"
                      : delta > 9
                        ? "#00ff00"
                        : delta > 6
                          ? "#40ff00"
                          : delta > 3
                            ? "#80ff00"
                            : delta > 0
                              ? "#c0ff00"
                              : "#fff";

        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Point.java#L373
        const wildernessLevel = (x: number, zAbs: number) => {
            if (x + 2304 >= 2640) return 0;
            const wild = 2203 - (zAbs + (1776 - 944 * Math.floor(zAbs / 944)));
            return wild > 0 ? 1 + Math.floor(wild / 6) : 0;
        };

        // Sent where a verb's dir field means nothing, so repeating a command reads as a new one.
        let clickNonce = 1;

        // The host's entries for the ground tile under the pointer and the NPC or player on it, ranked last.
        const hostEntries = (L: ReturnType<typeof resolveLayers>): MenuEntry[] =>
            L?.tile
                ? tileMenuEntries(
                      propsRef.current.tileMenu,
                      L.tile.x,
                      L.tile.z,
                      kindsFor(stateRef.current.floor).plane,
                      underOf(L.bot ?? L.ent),
                  )
                : [];

        const buildEntries = (clientX: number, clientY: number): MenuEntry[] => {
            const user = propsRef.current.selectedBot;
            const manifest = stateRef.current.manifest;
            if (!manifest) return [];
            const L = resolveLayers(clientX, clientY);
            if (!L) return [];
            if (!user || !botMenu(propsRef.current)) return hostEntries(L);
            const plane = kindsFor(stateRef.current.floor).plane;
            const zAbs = (zl: number) => zl + plane * 944;
            const useIt = propsRef.current.useItem ?? null;
            const endItemUse = () => propsRef.current.onUseItemDone?.();
            const entries: MenuEntry[] = [];
            const send = (
                action: Parameters<typeof sendInteract>[1],
                x: number,
                z: number,
                id: number,
                dir: number,
                used: UsedItem | null = null,
            ) => {
                sendInteract(user, action, x, z, id, dir, used?.id ?? 0, used?.noted ?? false).catch(() => {
                    // A lost click is the user's to repeat; the menu has closed either way.
                });
            };

            const ent = L.bot ?? L.ent;
            if (ent && !ent.ghost && ent.kind === "npc" && ent.npcId != null) {
                const idx = parseInt(ent.key.slice(4), 10);
                const nm = ent.name ?? npcSprites.info(ent.npcId)?.name ?? "npc";
                const x = Math.round(ent.x);
                const z = zAbs(Math.round(ent.z));
                const info = npcSprites.info(ent.npcId);
                if (useIt) {
                    entries.push({
                        verb: `Use ${useIt.name} with`,
                        target: nm,
                        tcolor: "#ff0",
                        prio: 710,
                        run: () => {
                            send("use_item_on_npc", x, z, idx, clickNonce++, useIt);
                            endItemUse();
                        },
                    });
                } else {
                    const self = (propsRef.current.observers ?? []).find((b) => b.username === user);
                    if (info?.atk) {
                        const delta = (self?.combatLvl ?? 0) - (info.lvl ?? 0);
                        entries.push({
                            verb: "Attack",
                            target: nm,
                            tcolor: "#ff0",
                            suffix: ` (level-${info.lvl})`,
                            scolor: levelColor(delta),
                            // Below Walk here when the NPC out-levels us, as the client ranks it.
                            prio: delta >= 0 ? 715 : 2715,
                            run: () => send("npc_attack", x, z, idx, clickNonce++),
                        });
                    }
                    entries.push({
                        verb: "Talk-to",
                        target: nm,
                        tcolor: "#ff0",
                        prio: 720,
                        run: () => send("npc_talk", x, z, idx, clickNonce++),
                    });
                    if (info?.cmd1) {
                        entries.push({
                            verb: info.cmd1,
                            target: nm,
                            tcolor: "#ff0",
                            prio: 725,
                            run: () => send("npc_command1", x, z, idx, clickNonce++),
                        });
                    }
                    if (info?.cmd2) {
                        entries.push({
                            verb: info.cmd2,
                            target: nm,
                            tcolor: "#ff0",
                            prio: 833,
                            run: () => send("npc_command2", x, z, idx, clickNonce++),
                        });
                    }
                }
            } else if (
                ent &&
                (ent.kind === "player" || ent.kind === "bot") &&
                !(ent.kind === "bot" && ent.name === user)
            ) {
                const idx =
                    ent.kind === "player"
                        ? parseInt(ent.key.slice(3), 10)
                        : (propsRef.current.observers ?? []).find((b) => b.username === ent.name)?.serverIndex;
                const nm = ent.name ?? "player";
                const x = Math.round(ent.x);
                const z = zAbs(Math.round(ent.z));
                if (idx != null && !useIt) {
                    // Attack is offered only in the wilderness; a foreign player's level is unknown, so it ranks as
                    // similar.
                    const wild = wildernessLevel(x, z) > 0;
                    if (wild) {
                        entries.push({
                            verb: "Attack",
                            target: nm,
                            tcolor: "#fff",
                            prio: 805,
                            run: () => send("player_attack", x, z, idx, clickNonce++),
                        });
                    } else {
                        entries.push({
                            verb: "Duel with",
                            target: nm,
                            tcolor: "#fff",
                            prio: 2806,
                            run: () => send("player_duel", x, z, idx, clickNonce++),
                        });
                    }
                    entries.push({
                        verb: "Trade with",
                        target: nm,
                        tcolor: "#fff",
                        prio: 2810,
                        run: () => send("player_trade", x, z, idx, clickNonce++),
                    });
                    entries.push({
                        verb: "Follow",
                        target: nm,
                        tcolor: "#fff",
                        prio: 2820,
                        run: () => send("player_follow", x, z, idx, clickNonce++),
                    });
                }
            }

            // One Take per item and tile in a pile, nearest first: as RuneLite collapses them, ten flax on a tile are
            // one "Take Flax x 10", and the take picks up one of them.
            const piles = new Map<string, {g: GroundItem3D; count: number}>();
            for (const g of L.ground) {
                const key = `${g.id}:${Math.round(g.x)}:${Math.round(g.z)}`;
                const pile = piles.get(key);
                if (pile) pile.count++;
                else piles.set(key, {g, count: 1});
            }
            for (const {g, count} of piles.values()) {
                const gx = Math.round(g.x);
                const gz = zAbs(Math.round(g.z));
                if (useIt) {
                    entries.push({
                        verb: `Use ${useIt.name} with`,
                        target: groundItemName(g.name),
                        tcolor: "#ff9040",
                        count,
                        prio: 210,
                        run: () => {
                            send("use_item_on_ground_item", gx, gz, g.id, clickNonce++, useIt);
                            endItemUse();
                        },
                    });
                } else {
                    entries.push({
                        verb: "Take",
                        target: groundItemName(g.name),
                        tcolor: "#ff9040",
                        count,
                        prio: 220,
                        run: () => send("ground_item", gx, gz, g.id, clickNonce++),
                    });
                }
            }

            // Only a definition's real commands appear, so decoration adds nothing and a click near it walks.
            if (L.wall?.type === "wall") {
                const wl = L.wall;
                const def = doorDefs?.get(wl.id);
                const z = zAbs(wl.z);
                if (useIt) {
                    entries.push({
                        verb: `Use ${useIt.name} with`,
                        target: wl.name,
                        tcolor: "#0ff",
                        prio: 310,
                        run: () => {
                            send("use_item_on_wall_object", wl.x, z, wl.id, wl.dir, useIt);
                            endItemUse();
                        },
                    });
                } else {
                    if (def?.cmd1) {
                        entries.push({
                            verb: def.cmd1,
                            target: wl.name,
                            tcolor: "#0ff",
                            prio: 320,
                            run: () => send("wall_object", wl.x, z, wl.id, wl.dir),
                        });
                    }
                    if (def?.cmd2) {
                        entries.push({
                            verb: def.cmd2,
                            target: wl.name,
                            tcolor: "#0ff",
                            prio: 2300,
                            run: () => send("wall_object2", wl.x, z, wl.id, wl.dir),
                        });
                    }
                }
            }

            if (L.obj?.type === "object") {
                const o = L.obj;
                const lib = objLib?.objects.get(o.id);
                const z = zAbs(o.az);
                if (useIt) {
                    entries.push({
                        verb: `Use ${useIt.name} with`,
                        target: o.name,
                        tcolor: "#0ff",
                        prio: 410,
                        run: () => {
                            send("use_item_on_object", o.ax, z, o.id, o.dir, useIt);
                            endItemUse();
                        },
                    });
                } else {
                    if (lib?.cmd1) {
                        entries.push({
                            verb: lib.cmd1,
                            target: o.name,
                            tcolor: "#0ff",
                            prio: 420,
                            run: () => send("object", o.ax, z, o.id, o.dir),
                        });
                    }
                    if (lib?.cmd2) {
                        entries.push({
                            verb: lib.cmd2,
                            target: o.name,
                            tcolor: "#0ff",
                            prio: 2400,
                            run: () => send("object2", o.ax, z, o.id, o.dir),
                        });
                    }
                }
            }

            if (L.tile) {
                const t = L.tile;
                entries.push({
                    verb: "Walk here",
                    prio: 920,
                    run: () => {
                        const walkHere = propsRef.current.onWalkHere;
                        if (walkHere) walkHere({x: t.x, z: zAbs(t.z), floor: plane});
                        else
                            sendWalk(user, {x: t.x, z: zAbs(t.z)}).catch(() => {
                                // A lost walk is the user's to repeat.
                            });
                        if (useIt) endItemUse();
                    },
                });
            }
            entries.push(...hostEntries(L));
            entries.sort((a, b) => a.prio - b.prio);
            return entries;
        };

        const menuWanted = () => menuWantedBy(propsRef.current);

        const openMenu = (clientX: number, clientY: number) => {
            const entries = buildEntries(clientX, clientY);
            if (entries.length === 0) return;
            entries.push({verb: "Cancel", prio: 4000});
            const r = host.getBoundingClientRect();
            setCtxMenu({x: clientX - r.left, y: clientY - r.top, entries});
        };

        // The ground items on the tile of (x, z), floor-local, as the feed sends them.
        const pileAt = (x: number, z: number): PickedItem[] => {
            const tx = Math.round(x),
                tz = Math.round(z);
            return stateRef.current.groundItems
                .filter((g) => Math.round(g.x) === tx && Math.round(g.z) === tz)
                .map((g) => ({
                    id: g.id,
                    name: g.name ?? null,
                    amount: g.amount ?? 1,
                    noted: g.noted === true,
                    privateItem: g.privateItem === true,
                }));
        };
        interface RawPick {
            kind: string;
            name: string | null;
            npcId: number | null;
            key: string;
            inCombat: boolean;
            appearance?: string | null;
            foot?: Footprint;
            dir?: number;
            at?: {x: number; z: number};
            items?: PickedItem[];
        }
        const emitPick = (p: RawPick | null) => {
            propsRef.current.onPickEntity(toPicked(p));
        };
        // What a click on `tgt` picks, and what hovering it reports: null for a bot, the ground and nothing.
        const rawPickOf = (tgt: Target): RawPick | null => {
            if (tgt?.type === "entity") {
                if (tgt.kind === "bot") return null;
                return {
                    kind: tgt.kind,
                    name: tgt.name ?? null,
                    npcId: tgt.npcId ?? null,
                    key: tgt.key,
                    inCombat: !!tgt.inCombat,
                    appearance: tgt.appearance,
                };
            }
            if (tgt?.type === "object") {
                return {
                    kind: "object",
                    name: tgt.name,
                    npcId: tgt.id,
                    key: `obj:${tgt.ax},${tgt.az}`,
                    inCombat: false,
                    foot: footprint(tgt.ax, tgt.plane * FLOOR_TILES + tgt.az, 0, tgt.w, tgt.h),
                    dir: tgt.dir,
                    at: {x: tgt.ax, z: tgt.plane * FLOOR_TILES + tgt.az},
                };
            }
            if (tgt?.type === "wall") {
                const plane = kindsFor(stateRef.current.floor).plane;
                return {
                    kind: "boundary",
                    name: tgt.name,
                    npcId: tgt.id,
                    key: `wall:${tgt.x},${tgt.z},${tgt.dir}`,
                    inCombat: false,
                    dir: tgt.dir,
                    at: {x: tgt.x, z: plane * FLOOR_TILES + tgt.z},
                };
            }
            if (tgt?.type === "grounditem") {
                const plane = kindsFor(stateRef.current.floor).plane;
                const pile = pileAt(tgt.x, tgt.z);
                const first = pile[0] ?? {id: tgt.id, name: tgt.name ?? null, amount: 1, noted: false};
                return {
                    kind: "item",
                    name: first.name,
                    npcId: first.id,
                    key: `item:${Math.round(tgt.x)},${Math.round(tgt.z)}`,
                    inCombat: false,
                    at: {x: Math.round(tgt.x), z: plane * FLOOR_TILES + Math.round(tgt.z)},
                    items: pile.length > 0 ? pile : [first],
                };
            }
            return null;
        };
        // The pick the pointer is over, told the host when it changes, with the pointer's point in the page.
        let lastHoverPickKey: string | null = null;
        const reportHoverPick = (tgt: Target) => {
            const report = propsRef.current.onHoverPick;
            if (!report) return;
            const raw = rawPickOf(tgt);
            const tile = hoverGround ? {x: hoverGround.x, z: hoverGround.z} : null;
            const key = `${raw?.key ?? ""}|${tile ? `${tile.x},${tile.z}` : ""}`;
            if (key === lastHoverPickKey) return;
            lastHoverPickKey = key;
            const at = (raw ?? tile) && canvasCursor ? {x: canvasCursor.x, y: canvasCursor.y} : null;
            report(toPicked(raw), at, tile);
        };
        const toPicked = (p: RawPick | null): PickedEntity | null =>
            p == null
                ? null
                : {
                      kind: p.kind,
                      name: p.name,
                      npcId: p.npcId,
                      serverIndex:
                          p.kind === "npc"
                              ? (focusOfKey(p.key)?.npc ?? null)
                              : p.kind === "player" && p.key.startsWith("pl:")
                                ? Number(p.key.slice(3))
                                : null,
                      inCombat: p.inCombat,
                      appearance: p.appearance,
                      foot: p.foot,
                      dir: p.dir,
                      at: p.at,
                      items: p.items,
                  };
        // The NPC or player an entity of the view is, for the host's menu: a bot as its observer, a ghost marked.
        const underOf = (ent: Entity3D | null): PickedEntity | null => {
            if (!ent) return null;
            if (ent.kind === "bot") {
                const own = (propsRef.current.observers ?? []).find((b) => b.username === ent.name);
                return {
                    kind: "bot",
                    name: ent.name ?? null,
                    npcId: null,
                    serverIndex: own?.serverIndex ?? null,
                    inCombat: ent.inCombat === true,
                };
            }
            const p = toPicked(rawPickOf({type: "entity", ...ent}));
            return p && (ent.ghost === true ? {...p, ghost: true} : p);
        };

        const endDrag = (e: PointerEvent) => {
            const wasClick =
                drag && !drag.noClick && Math.hypot(e.clientX - drag.downX, e.clientY - drag.downY) < clickPx(e);
            if (wasClick && ctxMenuOpenRef.current) {
                setCtxMenu(null);
                drag = null;
                if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
                return;
            }
            if (wasClick && drag?.button === 2 && menuWanted()) {
                openMenu(e.clientX, e.clientY);
                drag = null;
                if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
                return;
            }
            if (
                drag?.button === 0 &&
                !drag.noClick &&
                Math.hypot(e.clientX - drag.downX, e.clientY - drag.downY) < clickPx(e)
            ) {
                if (drag.transport) {
                    const t = drag.transport;
                    const f = Math.max(0, Math.min(3, t.dfloor));
                    setFloorIndexRef.current(f);
                    panToRef.current?.(t.dx, t.dz);
                    drag = null;
                    if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
                    return;
                }
                if (drag.shopId) {
                    propsRef.current.onSelectShop?.(drag.shopId);
                    drag = null;
                    if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
                    return;
                }
                if (drag.tagClick) {
                    drag.tagClick.pool.onClick?.(drag.tagClick.key, e);
                    drag = null;
                    if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
                    return;
                }
                const plateKey = drag.plateKey;
                // A press on a nameplate selects its entity, as a click on the sprite would.
                const plateEnt = plateKey ? entityLayer.current().find((c) => c.key === plateKey) : null;
                const tgt: Target = plateEnt ? {type: "entity", ...plateEnt} : resolveTarget(e.clientX, e.clientY);
                // Ahead of the walk tool: while picking, a click means "here", the tile the hover shows.
                if (propsRef.current.pickTool && hoverGround) {
                    propsRef.current.onTilePick?.({
                        x: hoverGround.x,
                        z: hoverGround.z,
                        floor: hoverGround.floor,
                    });
                    drag = null;
                    if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
                    return;
                }
                if (!plateEnt && hoverGround && overlayHost.click(hoverGround, syncedOverlays)) {
                    drag = null;
                    if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
                    return;
                }
                const user = propsRef.current.selectedBot;
                // The walk tool runs the top menu entry, preferring a clicked plate's own entity's entries.
                if ((propsRef.current.walkTool || propsRef.current.useItem) && user && tgt) {
                    let entries = buildEntries(e.clientX, e.clientY);
                    if (plateEnt && entries.length) {
                        const nm = plateEnt.name ?? "";
                        const own = entries.filter((en) => en.target === nm);
                        if (own.length) entries = own;
                    }
                    entries[0]?.run?.();
                } else if (tgt?.type === "entity") {
                    const selects = propsRef.current.selectOnClick;
                    entityLayer.selectedEntityKey = !selects || selects(tgt.kind) ? tgt.key : null;
                    if (tgt.kind === "bot") propsRef.current.onSelectBot?.(tgt.key.slice(4));
                    emitPick(rawPickOf(tgt));
                } else if (tgt?.type === "object" || tgt?.type === "wall" || tgt?.type === "grounditem") {
                    emitPick(rawPickOf(tgt));
                } else {
                    entityLayer.selectedEntityKey = null;
                    emitPick(null);
                }
            }
            drag = null;
            if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
        };
        const onPointerUp = (e: PointerEvent) => {
            cancelLongPress();
            if (lockOwner === e.pointerId || isLocked()) dropLock();
            if (areaGrip) {
                areaGrip = null;
                el.style.cursor = "";
                if (host.hasPointerCapture(e.pointerId)) {
                    host.releasePointerCapture(e.pointerId);
                }
                return;
            }
            if (areaDrag) {
                areaDrag = false;
                if (host.hasPointerCapture(e.pointerId)) {
                    host.releasePointerCapture(e.pointerId);
                }
                if (areaRect) {
                    propsRef.current.onAreaRectChange?.({
                        x0: Math.min(areaRect.x0, areaRect.x1),
                        x1: Math.max(areaRect.x0, areaRect.x1),
                        z0: Math.min(areaRect.z0, areaRect.z1),
                        z1: Math.max(areaRect.z0, areaRect.z1),
                    });
                }
                return;
            }
            if (e.pointerType === "touch") {
                const pair = [...pointers.keys()].slice(0, 2);
                const wasTracked = pointers.delete(e.pointerId);
                if (gesture) {
                    if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
                    // One of the pair lifted with two still down: they set off a gesture of their own.
                    if (pointers.size >= 2 && pair.includes(e.pointerId)) startGesture();
                    if (pointers.size < 2) {
                        gesture = null;
                        // Down to one finger: it keeps panning without a new press.
                        if (pointers.size === 1) {
                            const [[remId, rem]] = [...pointers.entries()];
                            drag = {
                                mode: "pan",
                                button: 0,
                                pointerId: remId,
                                lastX: rem.x,
                                lastY: rem.y,
                                downX: rem.x,
                                downY: rem.y,
                                pivot: null,
                                plateKey: null,
                                noClick: true,
                                dragging: true,
                                afterGesture: true,
                            };
                        } else {
                            drag = null;
                        }
                    }
                    return;
                }
                if (!wasTracked) return;
            }
            endDrag(e);
        };
        host.addEventListener("pointerup", onPointerUp, {signal: listening.signal});
        host.addEventListener("pointercancel", onPointerUp, {signal: listening.signal});
        host.addEventListener(
            "pointerleave",
            () => {
                if (!drag) pendingHover = {kind: "none"};
                pointerTile = null;
            },
            {signal: listening.signal},
        );
        host.addEventListener(
            "lostpointercapture",
            (e) => {
                // Taking the lock can release the capture; under the lock the drag lives on. Only the drag whose
                // pointer lost capture ends: lifting one of two fingers releases that finger's alone.
                if (lockOwner === e.pointerId || isLocked()) return;
                if (drag?.pointerId === e.pointerId) drag = null;
            },
            {signal: listening.signal},
        );

        host.addEventListener(
            "wheel",
            (e) => {
                e.preventDefault();
                zoomAbout(e.clientX, e.clientY, Math.pow(1.0015, e.deltaY));
            },
            {passive: false, signal: listening.signal},
        );
        // The keys held that fly the free camera, by code; the loop moves it by them each frame, from `freeStepAt`.
        const freeKeys = new Set<string>();
        let freeFast = false;
        let freeStepAt = 0;
        const typing = (t: EventTarget | null) =>
            t instanceof HTMLElement && (t.isContentEditable || t.closest("input, textarea, select") != null);
        window.addEventListener(
            "keydown",
            (e) => {
                freeFast = e.shiftKey;
                // While Cmd is held macOS sends no keyup for the other keys: let go of them all.
                if (e.metaKey) freeKeys.clear();
                if (camera !== persp || propsRef.current.visible === false) return;
                if (!(e.code in FREE_KEYS) || e.ctrlKey || e.metaKey || e.altKey || typing(e.target)) return;
                e.preventDefault();
                if (freeKeys.size === 0) freeStepAt = performance.now();
                freeKeys.add(e.code);
            },
            {signal: listening.signal},
        );
        window.addEventListener(
            "keyup",
            (e) => {
                freeFast = e.shiftKey;
                if (e.key === "Meta") freeKeys.clear();
                else freeKeys.delete(e.code);
            },
            {signal: listening.signal},
        );
        window.addEventListener("blur", () => freeKeys.clear(), {signal: listening.signal});
        // The free camera stays over the floor shown, its ground streamed in or not, rather than under the world.
        const keepAboveGround = () => {
            const mf = stateRef.current.manifest;
            if (camera !== persp || !mf) return;
            // With the floors beneath stacked, the lowest is the ground, drawn flat (FLATTEN) a storey below each
            // floor over it: the camera flies down through them all to it.
            const floor =
                (stackedBelow() ? -dropOf(0) : surfaceAt((mf.botXTiles * 128 - eye.x) / 128 - 0.5, eye.z / 128 - 0.5)) +
                FREE_GROUND_CLEARANCE;
            if (eye.y >= floor) return;
            eye.y = floor;
            applyCamera();
        };
        const flyByKeys = (t: number) => {
            if (camera !== persp || freeKeys.size === 0) return;
            const dt = Math.max(0, Math.min(0.1, (t - freeStepAt) / 1000));
            freeStepAt = Math.max(freeStepAt, t);
            let f = 0;
            let r = 0;
            let u = 0;
            for (const k of freeKeys) {
                const [kf, kr, ku] = FREE_KEYS[k];
                f += kf;
                r += kr;
                u += ku;
            }
            const d = FREE_SPEED * (freeFast ? FREE_FAST : 1) * dt;
            const cp = Math.cos(pitch);
            const sy = Math.sin(yaw);
            const cy = Math.cos(yaw);
            eye.x += d * (-f * cp * sy + r * cy);
            eye.y += d * (-f * Math.sin(pitch) + u);
            eye.z += d * (-f * cp * cy - r * sy);
            applyCamera();
        };

        // Ground heights per plane on a corner grid, kept for every floor visited, so each keeps its own.
        const HGRID = 1009;
        let heightsRev = 0;
        let heightsChangedAt = 0;
        let heightsRebuildAt = 0;
        // Draped overlays rebuild on a height change, and every streamed terrain cell is one, so they wait
        // for the heights to stop moving, or until they are stale too long.
        const HEIGHTS_SETTLE_MS = 250;
        const HEIGHTS_MAX_STALE_MS = 2000;
        const groundByPlane: (GroundSurface | null)[] = [null, null, null, null];
        const groundOf = (plane: number): GroundSurface => (groundByPlane[plane] ??= new GroundSurface(HGRID));
        // The plane whose cells are shown, advanced by the frame loop once the shown floor changes.
        let activePlane = kindsFor(stateRef.current.floor).plane;
        const stackedBelow = (): boolean => stateRef.current.below && (activePlane === 1 || activePlane === 2);
        // The active plane's groups always; with the floors beneath stacked, a lower plane's too, but not the
        // ground session's copies of the storeys those planes now draw themselves.
        const planeShown = (plane: number, kind: string): boolean => {
            if (plane === activePlane) return true;
            if (!stackedBelow() || plane > activePlane) return false;
            const storey = STOREY_OF_KIND[kind];
            return storey === undefined || storey > activePlane;
        };
        const groupShown = (g: THREE.Object3D): boolean =>
            planeShown(g.userData.plane as number, g.userData.kind as string);
        // How far a shown plane sits below its baked height: a storey per floor between it and the active one.
        const dropOf = (plane: number): number =>
            stackedBelow() && plane < activePlane ? (activePlane - plane) * STOREY_UNITS : 0;
        // The planes whose floors the free camera sees from below as ceilings over `plane`, as the roofs show: those
        // above it up to the second floor.
        const ceilingPlanesOf = (plane: number): number[] =>
            camera === persp && stateRef.current.roofs && plane <= 1 ? (plane === 0 ? [1, 2] : [2]) : [];
        let drapeFloor: FloorKey | null = null;
        let drapePlane = activePlane;
        // The plane draped overlays sit on: the shown floor's, as soon as a render has set it.
        const planeForDrape = (): number => {
            const f = stateRef.current.floor;
            if (f !== drapeFloor) {
                drapeFloor = f;
                drapePlane = kindsFor(f).plane;
            }
            return drapePlane;
        };
        // Where things stand on the shown floor; overlays lie on surfaceAt, the terrain as drawn.
        const heightAt = (x: number, z: number): number => groundOf(planeForDrape()).standAt(x, z);
        const surfaceAt = (x: number, z: number): number => groundOf(planeForDrape()).surfaceAt(x, z);
        const heightAtOf =
            (plane: number) =>
            (x: number, z: number): number =>
                groundOf(plane).standAt(x, z);
        // The terrain's normal in three space, x mirrored.
        const groundNormalAt = (x: number, z: number, out: THREE.Vector3): THREE.Vector3 => {
            const dhdx = heightAt(x + 0.5, z) - heightAt(x - 0.5, z);
            const dhdz = heightAt(x, z + 0.5) - heightAt(x, z - 0.5);
            return out.set(dhdx / 128, 1, -dhdz / 128).normalize();
        };

        const entityHost = document.createElement("div");
        entityHost.style.cssText =
            // No text selection from a drag that starts on a nameplate.
            "position:absolute;inset:0;overflow:hidden;" + "pointer-events:none;user-select:none;";
        host.appendChild(entityHost);
        const entityLayer = new EntityLayer(scene, entityHost);
        entityLayer.drawWith(renderer, UNPICKED_LAYER);
        let lastEntitiesRev = -1;
        let lastSightHeightsRev = -1;
        const sightLayer = new SightLayer(scene);
        const watchedSight = new WatchedSightLayer(scene, 0xff4a3d);
        let watchedAt = "";
        const wildernessLayer = new WildernessLayer(postScene, entityHost);
        let lastWildStride = 0;
        let lastWildFloor: FloorKey | null = null;
        let lastWildHeightsRev = -1;

        const areaRibbon = new Ribbon(scene, 0x4ec9ff, 0.9, 0.3);
        let areaRect: {x0: number; z0: number; x1: number; z1: number} | null = null;
        let areaRectDirty = false;
        let lastAreaHeightsRev = -1;
        const areaEdges = () => (areaRect ? boxEdges(areaRect) : null);
        const rebuildAreaRect = (toWorld: (x: number, z: number) => THREE.Vector3) => {
            areaRibbon.extrude(areaRect ? [{pts: boxPerimeter(areaRect), closed: true}] : [], toWorld);
        };

        interface Grip {
            kx: "x0" | "x1" | null;
            kz: "z0" | "z1" | null;
        }
        const GRIPS: Grip[] = [
            {kx: "x0", kz: "z0"},
            {kx: "x1", kz: "z0"},
            {kx: "x0", kz: "z1"},
            {kx: "x1", kz: "z1"},
            {kx: "x0", kz: null},
            {kx: "x1", kz: null},
            {kx: null, kz: "z0"},
            {kx: null, kz: "z1"},
        ];
        const gripKey = (g: Grip) => `${g.kx}:${g.kz}`;
        // The committed rectangle's resize handles: DOM squares, one size at every zoom, hit-tested by the
        // browser and able to wear a resize cursor.
        const gripDivs = new Map<string, HTMLDivElement>();
        const gripTile = (g: Grip, e: {x0: number; x1: number; z0: number; z1: number}) => ({
            x: g.kx === "x0" ? e.x0 : g.kx === "x1" ? e.x1 : (e.x0 + e.x1) / 2,
            z: g.kz === "z0" ? e.z0 : g.kz === "z1" ? e.z1 : (e.z0 + e.z1) / 2,
        });
        let pinnedMenu: HTMLDivElement | null = null;
        let pinnedLines: readonly MenuLine[] | null = null;
        const framePinnedMenu = (toWorld: (x: number, z: number) => THREE.Vector3) => {
            const m = propsRef.current.menuAt;
            if (!m) {
                if (pinnedMenu) pinnedMenu.style.display = "none";
                return;
            }
            if (!pinnedMenu) {
                pinnedMenu = document.createElement("div");
                Object.assign(pinnedMenu.style, MENU_STYLE, {
                    position: "absolute",
                    zIndex: "2000000",
                    pointerEvents: "none",
                    transformOrigin: "0 0",
                    lineHeight: "15px",
                    textShadow: MENU_TEXT_SHADOW,
                });
                entityHost.appendChild(pinnedMenu);
            }
            if (m.lines !== pinnedLines) {
                pinnedLines = m.lines;
                const span = (text: string, color: string) => {
                    const el = document.createElement("span");
                    el.textContent = text;
                    el.style.color = color;
                    return el;
                };
                const row = (verb: string, color: string, l?: MenuLine) => {
                    const el = document.createElement("div");
                    el.append(span(verb, color));
                    // RuneLite's collapsed ground items: "Take Shark x 13", the count in the name's colour.
                    const count = l?.count != null && l.count > 1 ? ` x ${l.count}` : "";
                    if (l?.target) el.append(span(` ${l.target}${count}`, l.tcolor ?? "#fff"));
                    return el;
                };
                pinnedMenu.replaceChildren(row("Choose option", "#0ff"), ...m.lines.map((l) => row(l.verb, "#fff", l)));
            }
            camera.updateMatrixWorld();
            const v = toWorld(m.x, m.z % 944).project(camera);
            // Behind the free camera's eye, or past its far plane.
            if (v.z > 1) {
                pinnedMenu.style.display = "none";
                return;
            }
            const px = ((v.x + 1) / 2) * (host.clientWidth || 800);
            const py = ((1 - v.y) / 2) * (host.clientHeight || 600);
            pinnedMenu.style.display = "";
            pinnedMenu.style.transform = `scale(${m.scale})`;
            // Kept on screen, as the client keeps its own.
            const w = pinnedMenu.offsetWidth * m.scale;
            const h = pinnedMenu.offsetHeight * m.scale;
            const left = Math.max(0, Math.min((host.clientWidth || 800) - w, px - 4 * m.scale));
            const top = Math.max(0, Math.min((host.clientHeight || 600) - h, py - 8 * m.scale));
            pinnedMenu.style.left = `${left}px`;
            pinnedMenu.style.top = `${top}px`;
        };
        // Picked from where a handle lands on screen relative to the box's centre, since the camera turns.
        const CURSORS = ["ew-resize", "nesw-resize", "ns-resize", "nwse-resize"];
        const frameAreaGrips = (toWorld: (x: number, z: number) => THREE.Vector3) => {
            const e = areaEdges();
            const armed = propsRef.current.areaTool === true;
            const show = e != null && !areaDrag && !armed;
            if (!show) {
                for (const d of gripDivs.values()) d.style.display = "none";
                return;
            }
            camera.updateMatrixWorld();
            const w = host.clientWidth || 800;
            const h = host.clientHeight || 600;
            const mid = toWorld((e.x0 + e.x1) / 2, (e.z0 + e.z1) / 2).project(camera);
            const mx = ((mid.x + 1) / 2) * w;
            const my = ((1 - mid.y) / 2) * h;
            for (const g of GRIPS) {
                const key = gripKey(g);
                let div = gripDivs.get(key);
                if (!div) {
                    div = document.createElement("div");
                    div.dataset.grip = key;
                    div.style.cssText =
                        "position:absolute;width:9px;height:9px;" +
                        "transform:translate(-50%,-50%);border-radius:2px;" +
                        "background:#4ec9ff;border:1px solid #0d1117;" +
                        "pointer-events:auto;z-index:906000;";
                    entityHost.appendChild(div);
                    gripDivs.set(key, div);
                }
                const t = gripTile(g, e);
                const v = toWorld(t.x, t.z).project(camera);
                if (v.z > 1 || v.z < -1 || v.x < -1.05 || v.x > 1.05 || v.y < -1.05 || v.y > 1.05) {
                    div.style.display = "none";
                    continue;
                }
                const px = ((v.x + 1) / 2) * w;
                const py = ((1 - v.y) / 2) * h;
                div.style.display = "";
                div.style.left = `${px}px`;
                div.style.top = `${py}px`;
                const a = Math.atan2(my - py, px - mx);
                const oct = ((Math.round(a / (Math.PI / 4)) % 4) + 4) % 4;
                div.style.cursor = CURSORS[oct];
            }
        };
        // Moves the edges a handle owns; dragged past the opposite edge the box flips and the handle follows
        // its edge. Reported live, so a host can track the drag.
        const resizeArea = (g: Grip, to: {x: number; z: number}): Grip => {
            if (!areaRect) return g;
            let {x0, x1, z0, z1} = areaRect;
            let {kx, kz} = g;
            if (kx === "x0") x0 = to.x;
            else if (kx === "x1") x1 = to.x;
            if (kz === "z0") z0 = to.z;
            else if (kz === "z1") z1 = to.z;
            if (x0 > x1) {
                [x0, x1] = [x1, x0];
                if (kx) kx = kx === "x0" ? "x1" : "x0";
            }
            if (z0 > z1) {
                [z0, z1] = [z1, z0];
                if (kz) kz = kz === "z0" ? "z1" : "z0";
            }
            const changed = x0 !== areaRect.x0 || x1 !== areaRect.x1 || z0 !== areaRect.z0 || z1 !== areaRect.z1;
            if (changed) {
                areaRect = {x0, x1, z0, z1};
                areaRectDirty = true;
                propsRef.current.onAreaRectChange?.({x0, x1, z0, z1});
            }
            return {kx, kz};
        };
        let areaGrip: Grip | null = null;
        let areaGripCursor = "";
        const sameArea = (
            a: {x0: number; z0: number; x1: number; z1: number} | null | undefined,
            b: {x0: number; z0: number; x1: number; z1: number} | null | undefined,
        ) =>
            !a || !b ? (a ?? null) === (b ?? null) : a.x0 === b.x0 && a.x1 === b.x1 && a.z0 === b.z0 && a.z1 === b.z1;

        const spriteDepthShift = {value: 0};
        const npcSprites = new NpcSpriteLayer(scene, spriteDepthShift);
        const playerSprites = new PlayerSpriteLayer(scene, spriteDepthShift);
        entityLayer.npcDims = (id) => npcSprites.dims(id);
        // Parts whose last load failed or came back empty: retried as before, but the gate does not wait on them.
        const failedParts = new Set<string>();
        let chatFontLoading = false;
        // The atlases and the font are retried by the periodic loop until they load.
        const loadChatFont = () => {
            if (chatFontLoading || entityLayer.chatFont) return;
            chatFontLoading = true;
            loadGameFont()
                .then((f) => {
                    if (!disposed) entityLayer.chatFont = f;
                })
                .catch(() => {
                    chatFontLoading = false;
                    failedParts.add("chat font");
                });
        };
        loadChatFont();
        const groundItems = new GroundItemLayer(scene);
        const projectileLayer = new ProjectileLayer(scene);
        // The projectiles the last frame drew: while any is, the view keeps drawing.
        let projectilesDrawn = 0;
        // The observers' flights and the host's.
        const flightsAt = (now: number): ProjectileFlight[] => {
            const sent = propsRef.current.projectiles?.live(now, PROJECTILE_FLIGHT_MS) ?? [];
            return sent.length === 0 ? projFlightsRef.current : projFlightsRef.current.concat(sent);
        };
        let npcAtlasLoading = false;
        // While the low atlas stands in: what the full one needs to know, and whether it is on its way.
        let npcLowAtlas: {texelsPerUnit: number; baked: number; fetching: boolean} | null = null;
        const loadNpcAtlas = () => {
            if (npcAtlasLoading) return;
            npcAtlasLoading = true;
            void fetchNpcAtlas().then((a) => {
                if (disposed || !a) {
                    npcAtlasLoading = false;
                    failedParts.add("npc atlas");
                    return;
                }
                failedParts.delete("npc atlas");
                npcSprites.setAtlas(a);
                if (a.lowFactor > 1) {
                    npcLowAtlas = {texelsPerUnit: a.scale / a.lowFactor, baked: a.baked, fetching: false};
                }
            });
        };
        // The full atlas once a sprite would draw bigger than the low one has texels for.
        const upgradeNpcAtlas = () => {
            const low = npcLowAtlas;
            if (!low || low.fetching) return;
            const devicePxPerUnit = (renderer.getPixelRatio() * hostH) / viewHeightUnits;
            if (devicePxPerUnit <= low.texelsPerUnit * 1.5) return;
            low.fetching = true;
            fetchFullNpcAtlas(low.baked).then(
                (tex) => {
                    if (disposed) {
                        tex.dispose();
                        return;
                    }
                    npcLowAtlas = null;
                    npcSprites.setFullTexture(tex);
                },
                (e: unknown) => {
                    // The low atlas stays: a fetch every frame after a failure would never end.
                    console.warn("[world3d] the full NPC atlas did not load:", e);
                    failedParts.add("npc atlas");
                },
            );
        };

        let itemAtlasLoading = false;
        const loadItemAtlas = () => {
            if (itemAtlasLoading) return;
            itemAtlasLoading = true;
            void fetchItemAtlas().then((a) => {
                if (disposed || !a) {
                    itemAtlasLoading = false;
                    failedParts.add("item atlas");
                    return;
                }
                failedParts.delete("item atlas");
                groundItems.setAtlas(a);
                entityLayer.itemFrame = (id) => {
                    const f = a.frames.get(id);
                    return f
                        ? {x: f.x, y: f.y, w: f.w, h: f.h, atlasW: a.width, atlasH: a.height, src: a.pngUrl}
                        : null;
                };
            });
        };

        let objLib: ObjectLibrary | null = null;
        const placementsByCell = new Map<string, SceneryPlacement[]>();
        const staticByTile = new Map<string, SceneryPlacement>();
        // Scenery is assembled per 48-tile cell from the static placements and the object library; a live
        // object at a tile, or its removal, overrides the static one there and rebuilds just that cell.
        let overrides = new Map<string, SceneryOverride>();
        // Scenery models placed often enough on a floor to outweigh a draw call of their own, and every animated one:
        // each model on the GPU once, drawn per placement. The rest are merged into their regions, as cells are.
        const sceneryInstances = new SceneryInstances(scene, (textured, translucent, frame) =>
            materialFor(textured ? 0 : -1, stateRef.current.manifest?.baked ?? 0, translucent, frame, true),
        );
        // Every other cell group is drawn merged into its region's, one mesh per material: terrain, walls and roofs in
        // regions 8 bundle cells across and one bundle's rows down, scenery and doors in regions of 4 by 4 of their
        // 48-tile cells, which a live object's change rebuilds whole.
        const batches = new CellBatches(scene);
        const STATIC_REGION = 8;
        const LIVE_REGION = 4;
        // A scenery or door cell's region, from its key `plane:cx,cz`.
        const liveRegionOf = (key: string, kind: string): string => {
            const [p, xz] = key.split(":");
            const [cx, cz] = xz.split(",").map(Number);
            return `${p}:${kind}:${Math.floor(cx / LIVE_REGION)},${Math.floor(cz / LIVE_REGION)}`;
        };
        const dirtyCells = new Set<string>();
        const terrainReady = new Set<string>();
        // Scenery cells waiting on a neighbour's terrain, by that terrain cell's key: an object centred over
        // the next cell reads its ground there.
        const sceneryWaits = new Map<string, Set<string>>();
        const sceneryWaiting = new Set<string>();
        let lastObservedRev = -1;
        const cellKeyOf = (plane: number, x: number, z: number) =>
            `${plane}:${Math.floor((x - 24) / 48)},${Math.floor((z - 24) / 48)}`;
        let bakedTerrain: Set<string> | null = null;
        // A cell the bake left without terrain never lands one, and has no ground to wait for.
        const terrainBaked = (ck: string): boolean => {
            const m = stateRef.current.manifest;
            if (!m) return true;
            bakedTerrain ??= new Set(
                m.cells.filter((c) => c.kinds.includes("terrain")).map((c) => cellKeyOf(c.plane, c.botX0, c.botZ0)),
            );
            return bakedTerrain.has(ck);
        };
        const tileKeyOf = (plane: number, x: number, z: number) => `${plane}:${x},${z}`;

        // Windmill sails get a pivot each, their geometry recentred on the hub to spin in place.
        const windmillMeshes = new Map<string, {group: THREE.Group; axis: THREE.Vector3; discs: THREE.Mesh[]}[]>();
        const disposeSceneryCell = (key: string) => {
            sceneryInstances.removeCell(key);
            batches.remove(`s${key}`);
            const mills = windmillMeshes.get(key);
            if (mills) {
                for (const {group} of mills) {
                    scene.remove(group);
                    group.traverse((o) => {
                        if (o instanceof THREE.Mesh) (o.geometry as THREE.BufferGeometry).dispose();
                    });
                }
                windmillMeshes.delete(key);
            }
        };

        const sceneryIdFor = (pl: ResolvedPlacement) => packSceneryId(pl.x, pl.z);
        // The bytes past which a model's placements on a floor, merged, outweigh a draw call: those it has more of are
        // instanced.
        const INSTANCED_BYTES = 128 << 10;
        // Bytes a vertex of merged scenery takes, about; see assembleCell.
        const MERGED_VERTEX_BYTES = 24;
        // The models instanced on each floor, from its static placements; reckoned again when either source arrives.
        let instancedModels: Map<number, Set<number>> | null = null;
        const isInstanced = (lib: ObjectLibrary, plane: number, model: number): boolean => {
            if (!instancedModels) {
                const counts = new Map<string, number>();
                for (const pls of placementsByCell.values()) {
                    for (const pl of pls) {
                        const m = lib.objects.get(pl.id)?.model;
                        if (m == null) continue;
                        const k = `${pl.floor}|${m}`;
                        counts.set(k, (counts.get(k) ?? 0) + 1);
                    }
                }
                instancedModels = new Map();
                for (const [k, n] of counts) {
                    const [floor, m] = k.split("|").map(Number);
                    const vertices = (lib.groupsForModel(m) ?? []).reduce((a, g) => a + g.n, 0);
                    if (n * vertices * MERGED_VERTEX_BYTES <= INSTANCED_BYTES) continue;
                    let set = instancedModels.get(floor);
                    if (!set) instancedModels.set(floor, (set = new Set()));
                    set.add(m);
                }
            }
            return instancedModels.get(plane)?.has(model) ?? false;
        };
        // The cell's objects that neither animate nor turn and are not instanced, as one group of world-space meshes for
        // its region.
        const mergedSceneryGroup = (
            lib: ObjectLibrary,
            manifest: WorldMeshManifest,
            plane: number,
            placements: ResolvedPlacement[],
        ): THREE.Group => {
            const group = new THREE.Group();
            group.userData.kind = "scenery";
            group.userData.plane = plane;
            for (const {tex, translucent, geometry} of assembleCell(
                lib,
                placements,
                manifest.botXTiles * 128,
                heightAtOf(plane),
                sceneryIdFor,
            )) {
                group.add(new THREE.Mesh(layered(geometry, tex), materialFor(tex, manifest.baked, translucent)));
            }
            return freezeTransform(group);
        };
        // Cell `key`'s objects as they stand: its static placements, with what has been seen in their place.
        const resolvedScenery = (key: string, plane: number): ResolvedPlacement[] => {
            const statics = placementsByCell.get(key) ?? [];
            const resolved: ResolvedPlacement[] = [];
            const staticTiles = new Set<string>();
            for (const pl of statics) {
                const tk = tileKeyOf(plane, pl.x, pl.z);
                staticTiles.add(tk);
                const ov = overrides.get(tk);
                if (!ov) {
                    resolved.push({id: pl.id, dir: pl.dir, x: pl.x, z: pl.z});
                } else if (ov.id >= 0) {
                    resolved.push({id: ov.id, dir: ov.dir, x: pl.x, z: pl.z});
                }
            }
            for (const [tk, ov] of overrides) {
                if (ov.id < 0) continue;
                const [p0, xz] = [tk.split(":")[0], tk.split(":")[1]];
                if (parseInt(p0, 10) !== plane || staticTiles.has(tk)) continue;
                const [x, z] = xz.split(",").map(Number);
                if (cellKeyOf(plane, x, z) !== key) continue;
                resolved.push({id: ov.id, dir: ov.dir, x, z});
            }
            return resolved;
        };
        const buildSceneryCell = (key: string) => {
            const manifest = stateRef.current.manifest;
            const lib = objLib;
            if (!lib || !manifest) return;
            const plane = parseInt(key.split(":")[0], 10);
            const resolved = resolvedScenery(key, plane);
            // Built once the ground under every object's centre is in; until then the cell keeps what it shows.
            const lacking = new Set<string>();
            for (const pl of resolved) {
                const c = centreTileOf(lib, pl);
                const ck = c && cellKeyOf(plane, c.x, c.z);
                if (ck && !terrainReady.has(ck) && terrainBaked(ck)) lacking.add(ck);
            }
            for (const ck of lacking) {
                let waiting = sceneryWaits.get(ck);
                if (!waiting) sceneryWaits.set(ck, (waiting = new Set()));
                waiting.add(key);
            }
            if (lacking.size > 0) {
                sceneryWaiting.add(key);
                return;
            }
            sceneryWaiting.delete(key);
            disposeSceneryCell(key);
            if (resolved.length === 0) return;
            const worldWidthUnits = manifest.botXTiles * 128;
            // The cell's own plane's heights, since this may rebuild a hidden floor; its groups stay hidden
            // unless that floor is shown.
            const cellHeightAt = heightAtOf(plane);
            const animated = resolved.filter((pl) => lib.anims.has(pl.id));
            const windmills = resolved.filter((pl) => pl.id === WINDMILL_ID);
            const statics = resolved.filter((pl) => !lib.anims.has(pl.id) && pl.id !== WINDMILL_ID);
            const many = (pl: ResolvedPlacement) => isInstanced(lib, plane, lib.objects.get(pl.id)?.model ?? -1);
            const merged = statics.filter((pl) => !many(pl));
            sceneryInstances.setCell(
                lib,
                key,
                plane,
                statics.filter(many),
                animated,
                worldWidthUnits,
                cellHeightAt,
                sceneryIdFor,
            );
            if (merged.length > 0) {
                const group = mergedSceneryGroup(lib, manifest, plane, merged);
                batches.add(`s${key}`, group, liveRegionOf(key, "scenery"), plane, "scenery");
            }
            if (windmills.length > 0) {
                const mills: {group: THREE.Group; axis: THREE.Vector3; discs: THREE.Mesh[]}[] = [];
                for (const pl of windmills) {
                    const hub = sceneryHub(lib, pl, worldWidthUnits, cellHeightAt);
                    if (!hub) continue;
                    const pivot = new THREE.Group();
                    pivot.userData.kind = "scenery";
                    pivot.userData.plane = plane;
                    pivot.userData.baseY = hub.y;
                    pivot.position.copy(hub);
                    const yawR = (pl.dir * 32 * 2 * Math.PI) / 256;
                    const discs: THREE.Mesh[] = [];
                    // The model's local x, turned by the placement's yaw as assembleCell turns it, x mirrored.
                    const axis = new THREE.Vector3(-Math.cos(yawR), 0, -Math.sin(yawR)).normalize();
                    for (const {tex, translucent, geometry} of assembleCell(
                        lib,
                        [pl],
                        worldWidthUnits,
                        cellHeightAt,
                        sceneryIdFor,
                    )) {
                        geometry.translate(-hub.x, -hub.y, -hub.z);
                        if (tex < 0 && !translucent) {
                            meanColour(geometry, sailMeanU.value);
                            sailDiscMat.color.setRGB(
                                sailMeanU.value.x,
                                sailMeanU.value.y,
                                sailMeanU.value.z,
                                THREE.SRGBColorSpace,
                            );
                            const swept = sweptDisc(geometry, axis);
                            sailCover = swept.cover;
                            sailRadius = Math.max(sailRadius, swept.radius);
                            const disc = new THREE.Mesh(new THREE.CircleGeometry(swept.radius, 32), sailDiscMat);
                            discs.push(disc);
                            disc.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), axis);
                            disc.layers.set(UNPICKED_LAYER);
                            pivot.add(disc);
                        }
                        pivot.add(
                            new THREE.Mesh(
                                layered(geometry, tex),
                                materialFor(tex, manifest.baked, translucent, 0, false, tex < 0 && !translucent),
                            ),
                        );
                    }
                    pivot.visible = plane === activePlane;
                    mills.push({group: pivot, axis, discs});
                    scene.add(pivot);
                }
                windmillMeshes.set(key, mills);
            }
        };

        let doorDefs: Map<number, DoorDefLite> | null = null;
        const doorsByCell = new Map<string, BoundaryPlacement[]>();
        const staticDoorByEdge = new Map<string, BoundaryPlacement>();
        const doorOverrides = new Map<string, number>();
        const doorMeshes = new Map<string, THREE.Group>();
        const edgeKeyOf = (plane: number, x: number, z: number, dir: number) => `${plane}:${x},${z},${dir}`;

        const disposeDoorCell = (key: string) => {
            const g = doorMeshes.get(key);
            if (!g) return;
            batches.remove(`d${key}`);
            g.traverse((o) => {
                if (o instanceof THREE.Mesh) (o.geometry as THREE.BufferGeometry).dispose();
            });
            doorMeshes.delete(key);
        };

        const buildDoorCell = (key: string) => {
            const manifest = stateRef.current.manifest;
            if (!doorDefs || !manifest) return;
            disposeDoorCell(key);
            const statics = doorsByCell.get(key) ?? [];
            const plane = parseInt(key.split(":")[0], 10);
            const resolved: BoundaryPlacement[] = [];
            const staticEdges = new Set<string>();
            for (const b of statics) {
                const ek = edgeKeyOf(plane, b.x, b.z, b.dir);
                staticEdges.add(ek);
                const ov = doorOverrides.get(ek);
                // -1 is a removed boundary, such as an open door that has no open id.
                if (ov === -1) continue;
                resolved.push(ov != null ? {...b, id: ov} : b);
            }
            for (const [ek, id] of doorOverrides) {
                if (id < 0) continue;
                const [p0, rest] = [ek.split(":")[0], ek.split(":")[1]];
                if (parseInt(p0, 10) !== plane || staticEdges.has(ek)) continue;
                const [x, z, dir] = rest.split(",").map(Number);
                if (cellKeyOf(plane, x, z) !== key) continue;
                resolved.push({id, x, z, floor: plane, dir});
            }
            if (resolved.length === 0) return;
            const worldWidthUnits = manifest.botXTiles * 128;
            const group = new THREE.Group();
            group.userData.kind = "doors";
            group.userData.plane = plane;
            const planeHeightAt = heightAtOf(plane);
            const corner = (cx: number, cz: number) => planeHeightAt(cx - 0.5, cz - 0.5);
            for (const {tex, geometry} of assembleDoors(doorDefs, resolved, worldWidthUnits, corner, (b) =>
                packDoorId(b.x, b.z, b.dir),
            )) {
                group.add(new THREE.Mesh(layered(geometry, tex), materialFor(tex, manifest.baked)));
            }
            group.visible = plane === activePlane;
            doorMeshes.set(key, group);
            batches.add(`d${key}`, freezeTransform(group), liveRegionOf(key, "doors"), plane, "doors");
        };

        let doorDataLoading = false;
        const loadDoorData = () => {
            if (doorDefs || doorDataLoading) return;
            doorDataLoading = true;
            void fetchDoorData().then((d) => {
                doorDataLoading = false;
                if (!d) failedParts.add("doors");
                if (disposed || !d) return;
                failedParts.delete("doors");
                doorDefs = d.defs;
                for (const b of d.boundaries) {
                    const ck = cellKeyOf(b.floor, b.x, b.z);
                    let arr = doorsByCell.get(ck);
                    if (!arr) doorsByCell.set(ck, (arr = []));
                    arr.push(b);
                    staticDoorByEdge.set(edgeKeyOf(b.floor, b.x, b.z, b.dir), b);
                }
                for (const key of terrainReady) dirtyCells.add(key);
            });
        };

        type Target =
            | {
                  type: "entity";
                  key: string;
                  kind: string;
                  name?: string | null;
                  npcId?: number;
                  appearance?: string | null;
                  x: number;
                  z: number;
                  inCombat?: boolean;
                  ghost?: boolean;
              }
            | {
                  type: "object";
                  id: number;
                  name: string;
                  plane: number;
                  ax: number;
                  az: number;
                  dir: number;
                  w: number;
                  h: number;
              }
            | {type: "wall"; id: number; name: string; x: number; z: number; dir: number}
            | {type: "grounditem"; id: number; name?: string | null; x: number; z: number}
            | {type: "tile"; x: number; z: number}
            | null;

        // Hover highlight quads for the tiles under what the cursor is on.
        const TILE_POOL = 48;
        const tileGeo = new THREE.BufferGeometry();
        tileGeo.setAttribute("position", new THREE.BufferAttribute(new Float32Array(TILE_POOL * 4 * 3), 3));
        tileGeo.setIndex(new THREE.BufferAttribute(new Uint16Array(TILE_POOL * 6), 1));
        tileGeo.setDrawRange(0, 0);
        const tileMat = new THREE.MeshBasicMaterial({
            color: 0xffe45c,
            transparent: true,
            opacity: 0.28,
            depthWrite: false,
            polygonOffset: true,
            polygonOffsetFactor: -3,
            polygonOffsetUnits: -3,
            side: THREE.DoubleSide,
            forceSinglePass: true,
        });
        const tileMesh = new THREE.Mesh(tileGeo, tileMat);
        tileMesh.renderOrder = 9;
        tileMesh.frustumCulled = false;
        // Out of the picks, where it would cover the object beneath it.
        tileMesh.userData.noPick = true;
        scene.add(freezeTransform(tileMesh));

        const tileScratch: TileCorners = {h00: 0, h10: 0, h11: 0, h01: 0, main: false};
        const setTileHighlights = (tiles: {x: number; z: number}[]) => {
            const posA = tileGeo.getAttribute("position") as THREE.BufferAttribute;
            const idxA = need(tileGeo.getIndex(), "tile highlight index");
            const manifest = stateRef.current.manifest;
            if (!manifest) return;
            const W = manifest.botXTiles * 128;
            const ground = groundOf(planeForDrape());
            let i = 0;
            for (const t of tiles) {
                if (i >= TILE_POOL) break;
                const c = ground.tile(t.x, t.z, tileScratch);
                const ys = [c.h00, c.h10, c.h11, c.h01];
                for (let k = 0; k < 4; k++) {
                    const cx = t.x + (k === 1 || k === 2 ? 1 : 0);
                    const cz = t.z + (k >= 2 ? 1 : 0);
                    posA.setXYZ(i * 4 + k, W - cx * 128, ys[k] + 3, cz * 128);
                }
                tileTriangles(c.main).forEach((v, k) => idxA.setX(i * 6 + k, i * 4 + v));
                i++;
            }
            posA.needsUpdate = true;
            idxA.needsUpdate = true;
            tileGeo.setDrawRange(0, i * 6);
            highlightedTile = tiles.length > 0 ? `${tiles[0].x},${tiles[0].z}` : "";
        };
        // The first tile highlighted, for a headless check of the hover's latency.
        let highlightedTile = "";
        window.__w3dHoverTile = () => highlightedTile;

        let sceneryGlow: THREE.Group | null = null;
        let sceneryGlowKey = "";
        const glowMat = new THREE.MeshBasicMaterial({
            color: 0xffe45c,
            transparent: true,
            opacity: 0.4,
            blending: THREE.AdditiveBlending,
            depthWrite: false,
        });
        // The hovered object re-assembled and drawn additively; out of the picks, where it would fight the
        // real object and flicker its own hover.
        const setSceneryGlow = (o: {id: number; dir: number; ax: number; az: number} | null) => {
            const key = o ? `${o.id}:${o.ax},${o.az},${o.dir}` : "";
            if (key === sceneryGlowKey) return;
            sceneryGlowKey = key;
            if (sceneryGlow) {
                scene.remove(sceneryGlow);
                sceneryGlow.traverse((m) => {
                    if (m instanceof THREE.Mesh) (m.geometry as THREE.BufferGeometry).dispose();
                });
                sceneryGlow = null;
            }
            const manifest = stateRef.current.manifest;
            if (!o || !objLib || !manifest) return;
            const group = new THREE.Group();
            for (const {geometry} of assembleCell(
                objLib,
                [{id: o.id, dir: o.dir, x: o.ax, z: o.az}],
                manifest.botXTiles * 128,
                heightAt,
            )) {
                const mesh = new THREE.Mesh(geometry, glowMat);
                mesh.renderOrder = 9;
                group.add(mesh);
            }
            group.userData.noPick = true;
            sceneryGlow = group;
            scene.add(freezeTransform(group));
        };

        const overlayHost = new OverlayHost(scene, camera, entityHost, postScene);
        const clusterGrid = clusterOverlay();
        const dangerZones = dangerOverlay();
        const walkingComponents = componentsOverlay();
        let clusterList: {manifest: WorldMeshManifest; ids: number[]} | null = null;
        const clustersOf = (m: WorldMeshManifest): number[] => {
            if (clusterList?.manifest !== m) clusterList = {manifest: m, ids: manifestClusters(m)};
            return clusterList.ids;
        };
        // The heights revision as overlays see it: it moves only once the terrain has settled, so a draped
        // overlay redrapes once per pan rather than once per streamed cell.
        let settledHeightsRev = -1;
        let syncedOverlays: OverlayEntry[] = [];
        let hoverGround: OverlayPoint | null = null;

        // A countdown tag over each depleted object.
        const respawnTags = new TagPool(entityHost, {
            css:
                "font:10px monospace;color:rgba(196,200,208,.5);" +
                "background:rgba(10,14,24,.25);padding:0 4px;border-radius:4px;",
            offsetY: 26,
        });
        const frameRespawnTags = (
            plane: number,
            showTags: boolean,
            zoomTiles: number,
            view: ViewSize,
            toWorld: (x: number, z: number) => THREE.Vector3,
        ) => {
            const st = stateRef.current;
            respawnTags.begin(view, camera);
            if (showTags && zoomTiles <= 60) {
                for (const g of st.respawnGhosts) {
                    if (g.plane !== plane) continue;
                    respawnTags.put(
                        `${g.x},${g.z}`,
                        toWorld(g.x, g.z),
                        `${objLib?.objects.get(g.id)?.name ?? g.id} · ${g.t}t`,
                    );
                }
            }
            respawnTags.end();
        };

        interface TransportMarker {
            name: string;
            label?: string | null;
            req?: string | null;
            perEntry?: boolean;
            anchor: {x: number; z: number} | null;
            boundary?: {x: number; z: number; dir: number} | null;
            entries: {x: number; z: number}[];
            dx: number;
            dz: number;
            dfloor: number;
        }
        // One row of a transport label: transports with the same label, requirement and destination merged,
        // their entries pooled. Per-entry crossings merge whatever their destination, each entry its own.
        interface TransportRow {
            name: string;
            req: string | null;
            perEntry: boolean;
            dx: number;
            dz: number;
            dfloor: number;
            entries: {x: number; z: number}[];
        }
        // Everything one object carries, and the footprint the cursor may cross without dropping it.
        interface TransportGroup {
            key: string;
            title: string;
            at: {x: number; z: number};
            rows: TransportRow[];
            entries: {x: number; z: number}[];
            footprint: Set<string>;
        }
        const addToGroup = (g: TransportGroup, t: TransportMarker) => {
            const name = t.label != null && t.label !== "" ? t.label : t.name.replace(/ @\d+,\d+$/, "");
            const req = t.req ?? null;
            const perEntry = t.perEntry === true;
            let row = g.rows.find(
                (r) =>
                    r.name === name &&
                    r.req === req &&
                    r.perEntry === perEntry &&
                    (perEntry || (r.dx === t.dx && r.dz === t.dz && r.dfloor === t.dfloor)),
            );
            if (!row) {
                row = {name, req, perEntry, dx: t.dx, dz: t.dz, dfloor: t.dfloor, entries: []};
                g.rows.push(row);
            }
            for (const en of t.entries) {
                const k = `${en.x},${en.z}`;
                if (!g.footprint.has(k)) g.entries.push(en);
                if (!row.entries.some((e) => e.x === en.x && e.z === en.z)) row.entries.push(en);
                g.footprint.add(k);
            }
        };
        const transportOutlineMat = new THREE.LineBasicMaterial({
            color: 0x7ee3ff,
            transparent: true,
            opacity: 0.85,
        });
        const transportGlows: THREE.Group[] = [];
        // Outlines waiting on a terrain cell, by cell key: drawn before it lands, one would drape on height 0.
        const transportWaits = new Map<string, (() => void)[]>();
        // Runs `draw` once every cell under `tiles` has its terrain, at once if they all have.
        const whenTerrain = (plane: number, tiles: Iterable<{x: number; z: number}>, draw: () => void) => {
            const missing = new Set<string>();
            for (const t of tiles) {
                const ck = cellKeyOf(plane, t.x, t.z);
                if (!terrainReady.has(ck) && terrainBaked(ck)) missing.add(ck);
            }
            if (missing.size === 0) {
                draw();
                return;
            }
            let left = missing.size;
            for (const ck of missing) {
                let waits = transportWaits.get(ck);
                if (!waits) transportWaits.set(ck, (waits = []));
                waits.push(() => {
                    if (--left === 0) draw();
                });
            }
        };
        const addOutline = (geometries: Iterable<{geometry: THREE.BufferGeometry}>) => {
            const group = new THREE.Group();
            for (const {geometry} of geometries) {
                // An edge outline of the model, not a fill, so it marks the object without painting over it.
                const edges = new THREE.EdgesGeometry(geometry, 35);
                geometry.dispose();
                const line = new THREE.LineSegments(edges, transportOutlineMat);
                line.renderOrder = 8;
                group.add(line);
            }
            group.userData.noPick = true;
            transportGlows.push(group);
            scene.add(freezeTransform(group));
        };
        // A transport's anchor object, or the wall it crosses, is outlined in cyan; hovering it lights the
        // entry tiles and raises one label for every transport it carries, each row saying where it goes.
        const transportByAnchor = new Map<string, TransportGroup>();
        const rebuildTransportGlows = () => {
            for (const g of transportGlows) {
                scene.remove(g);
                g.traverse((m) => {
                    if (m instanceof THREE.Mesh || m instanceof THREE.Line)
                        (m.geometry as THREE.BufferGeometry).dispose();
                });
            }
            transportGlows.length = 0;
            transportWaits.clear();
            transportByAnchor.clear();
            transportByWall.clear();
            const manifest = stateRef.current.manifest;
            const shown = propsRef.current.layers?.transports !== false;
            if (!shown || !objLib || !manifest) return;
            const plane = kindsFor(stateRef.current.floor).plane;
            for (const t of propsRef.current.transports ?? []) {
                if (t.boundary && doorDefs) {
                    const wk = `${t.boundary.x},${t.boundary.z}`;
                    let g = transportByWall.get(wk);
                    if (!g) {
                        const title = outlineWall(t.boundary, plane, manifest);
                        if (title != null) {
                            g = {
                                key: `w:${wk}`,
                                title,
                                at: t.boundary,
                                rows: [],
                                entries: [],
                                footprint: new Set([wk]),
                            };
                            transportByWall.set(wk, g);
                        }
                    }
                    if (g) addToGroup(g, t);
                }
                const anchor = t.anchor;
                if (!anchor) continue;
                const objs = sceneryByTile.get(`${plane}:${anchor.x},${anchor.z}`);
                const o = objs?.find((oo) => oo.ax === anchor.x && oo.az === anchor.z) ?? objs?.[0];
                if (!o) continue;
                const ak = `${o.ax},${o.az}`;
                const known = transportByAnchor.get(ak);
                if (known) {
                    addToGroup(known, t);
                    continue;
                }
                const lib = objLib.objects.get(o.id);
                const turned = o.dir !== 0 && o.dir !== 4;
                const fw = lib ? (turned ? lib.h : lib.w) : 1;
                const fh = lib ? (turned ? lib.w : lib.h) : 1;
                const footprint = new Set<string>();
                for (let dx = 0; dx < fw; dx++) {
                    for (let dz = 0; dz < fh; dz++) footprint.add(`${o.ax + dx},${o.az + dz}`);
                }
                const g: TransportGroup = {
                    key: `a:${ak}`,
                    title: o.name,
                    at: {x: o.ax, z: o.az},
                    rows: [],
                    entries: [],
                    footprint,
                };
                transportByAnchor.set(ak, g);
                addToGroup(g, t);
                const objects = objLib;
                const tiles = [...footprint].map((k) => {
                    const [x, z] = k.split(",").map(Number);
                    return {x, z};
                });
                whenTerrain(plane, tiles, () => {
                    addOutline(
                        assembleCell(
                            objects,
                            [{id: o.id, dir: o.dir, x: o.ax, z: o.az}],
                            manifest.botXTiles * 128,
                            heightAtOf(plane),
                        ),
                    );
                });
            }
        };
        const transportByWall = new Map<string, TransportGroup>();
        // Outlines the wall a transport crosses: the one on its own edge, or every wall of the tile where the
        // edge is unknown.
        const outlineWall = (
            at: {x: number; z: number; dir: number},
            plane: number,
            manifest: WorldMeshManifest,
        ): string | null => {
            const walls = (doorsByCell.get(cellKeyOf(plane, at.x, at.z)) ?? []).filter(
                (b) => b.x === at.x && b.z === at.z && (at.dir < 0 || b.dir === at.dir),
            );
            if (walls.length === 0 || !doorDefs) return null;
            const defs = doorDefs;
            whenTerrain(plane, [at], () => {
                const planeHeightAt = heightAtOf(plane);
                const corner = (cx: number, cz: number) => planeHeightAt(cx - 0.5, cz - 0.5);
                addOutline(assembleDoors(defs, walls, manifest.botXTiles * 128, corner));
            });
            return defs.get(walls[0].id)?.name ?? "wall";
        };
        let lastTransports: unknown;
        let lastTransportsDoors = -1;
        let lastTransportsShown: boolean | undefined;
        let lastTransportsFloor: unknown;
        let lastTransportsLib: ObjectLibrary | null = null;
        let lastTransportsSceneryCount = -1;
        let hoverGroup: TransportGroup | null = null;
        let hoverRow: number | null = null;
        let hoverLeftAt = 0;
        // The label outlives the hover a moment: the pick falls through gaps in a model, and the way to the
        // label crosses whatever stands between.
        const TRANSPORT_HOVER_GRACE_MS = 450;
        let transportGen = 0;
        const clearTransportHover = () => {
            hoverGroup = null;
            hoverRow = null;
            hoverLeftAt = 0;
        };
        const entryRibbon = new Ribbon(scene, 0x7ee3ff, 0.9, 0.25);
        let lastEntryKey = "";
        let lastEntryHeightsRev = -1;
        const entryKey = () => (hoverGroup ? `${transportGen}:${hoverGroup.key}#${hoverRow ?? ""}` : "");
        const rebuildEntryOutline = (toWorld: (x: number, z: number) => THREE.Vector3) => {
            const g = hoverGroup;
            const entries = !g ? [] : ((hoverRow != null ? g.rows[hoverRow]?.entries : undefined) ?? g.entries);
            const chains: {pts: {x: number; z: number}[]; closed: boolean}[] = [];
            for (const en of entries) {
                chains.push({
                    closed: true,
                    pts: [
                        {x: en.x - 0.5, z: en.z - 0.5},
                        {x: en.x + 0.5, z: en.z - 0.5},
                        {x: en.x + 0.5, z: en.z + 0.5},
                        {x: en.x - 0.5, z: en.z + 0.5},
                    ],
                });
            }
            entryRibbon.extrude(chains, toWorld);
        };
        const transportChipTag = new TagPool(entityHost, {
            css:
                "font:10px monospace;color:#7ee3ff;background:rgba(10,24,32,.88);" +
                "padding:3px 7px;border:1px solid rgba(126,227,255,.5);border-radius:4px;" +
                "line-height:1.35;text-align:left;cursor:default;",
            band: "chrome",
            offsetY: 24,
            interactive: true,
            dataset: {transport: "1"},
        });
        const buildTransportLabel = (div: HTMLDivElement, g: TransportGroup) => {
            const head = document.createElement("div");
            head.textContent = g.title;
            head.style.cssText = "color:#c9d1d9;font-weight:bold;padding-bottom:2px;";
            div.append(head);
            g.rows.forEach((r, i) => {
                const row = document.createElement("div");
                row.dataset.transportRow = String(i);
                row.style.cssText =
                    "padding:2px 4px;margin:0 -4px;cursor:pointer;" +
                    "border-top:1px solid rgba(126,227,255,.18);border-radius:3px;";
                const name = document.createElement("div");
                name.textContent = `⇋ ${r.name}`;
                const dest = document.createElement("div");
                dest.textContent = r.perEntry
                    ? "→ straight from each entry tile"
                    : // A per-entry crossing lands each entry on its own tile, so it names the rule, not one landing; the
                      // landing prints absolute z, like every coordinate this view shows.
                      `→ ${r.dx}, ${r.dz + r.dfloor * 944}`;
                dest.style.textDecoration = "underline";
                const req = document.createElement("div");
                req.textContent = r.req ? `needs ${r.req}` : "no requirements";
                req.style.cssText = `color:${r.req ? "#e3b341" : "#8b949e"};` + "white-space:normal;max-width:320px;";
                row.append(name, dest, req);
                // No AbortSignal: the tag pool replaces the label's children before each rebuild, so these rows go
                // with their listeners; tying them to the view's signal would keep every row ever hovered alive.
                // eslint-disable-next-line @eslint-react/web-api-no-leaked-event-listener -- see above
                row.addEventListener("pointerenter", () => {
                    hoverRow = i;
                    row.style.background = "rgba(126,227,255,.14)";
                });
                // eslint-disable-next-line @eslint-react/web-api-no-leaked-event-listener -- see above
                row.addEventListener("pointerleave", () => {
                    if (hoverRow === i) hoverRow = null;
                    row.style.background = "";
                });
                div.append(row);
            });
        };
        const labelHovered = () => transportChipTag.get("chip")?.matches(":hover") === true;
        const transportRowAt = (target: EventTarget | null): TransportRow | null => {
            const el = target instanceof Element ? target : null;
            if (!hoverGroup || !el?.closest("[data-transport]")) return null;
            const row = el.closest<HTMLElement>("[data-transport-row]");
            if (row) return hoverGroup.rows[Number(row.dataset.transportRow)] ?? null;
            return hoverGroup.rows.length === 1 ? hoverGroup.rows[0] : null;
        };
        const frameTransportChip = (now: number, view: ViewSize, toWorld: (x: number, z: number) => THREE.Vector3) => {
            if (hoverGroup && hoverLeftAt !== 0) {
                if (labelHovered()) hoverLeftAt = 0;
                else if (now - hoverLeftAt > TRANSPORT_HOVER_GRACE_MS) clearTransportHover();
            }
            const g = hoverGroup;
            transportChipTag.begin(view, camera);
            if (g) {
                transportChipTag.put("chip", toWorld(g.at.x, g.at.z), {
                    stamp: `${transportGen}:${g.key}`,
                    build: (d) => buildTransportLabel(d, g),
                });
            }
            transportChipTag.end();
        };

        // Searches a few tiles back, so a footprint larger than a tile matches.
        const objectAtTile = (plane: number, x: number, z: number): Target => {
            for (let dx = 0; dx >= -4; dx--) {
                for (let dz = 0; dz >= -4; dz--) {
                    const ax = x + dx;
                    const az = z + dz;
                    const tk = tileKeyOf(plane, ax, az);
                    const pl = staticByTile.get(tk);
                    const ov = overrides.get(tk);
                    const id = ov ? ov.id : pl?.id;
                    const dir = ov ? ov.dir : (pl?.dir ?? 0);
                    if (id == null || id < 0) continue;
                    const obj = objLib?.objects.get(id);
                    if (!obj) continue;
                    const w = dir === 0 || dir === 4 ? obj.w : obj.h;
                    const h = dir === 0 || dir === 4 ? obj.h : obj.w;
                    if (x >= ax && x < ax + w && z >= az && z < az + h) {
                        return {type: "object", id, name: obj.name, plane, ax, az, dir, w, h};
                    }
                }
            }
            return null;
        };

        const segDist = (px: number, pz: number, x1: number, z1: number, x2: number, z2: number) => {
            const dx = x2 - x1;
            const dz = z2 - z1;
            const len2 = dx * dx + dz * dz;
            const t = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((px - x1) * dx + (pz - z1) * dz) / len2));
            return Math.hypot(px - (x1 + t * dx), pz - (z1 + t * dz));
        };

        // The boundary edge nearest a ground point, within 0.3 tiles. Corner c sits at c - 0.5 between tile
        // centres; dir 0 is the edge of constant z, 1 of constant x, 2 and 3 the diagonals.
        const wallAtPoint = (plane: number, fx: number, fz: number): Target => {
            if (!doorDefs) return null;
            const tx = Math.floor(fx + 0.5);
            const tz = Math.floor(fz + 0.5);
            let best: Target = null;
            let bestD = 0.3;
            for (let dx = -1; dx <= 1; dx++) {
                for (let dz = -1; dz <= 1; dz++) {
                    const bx = tx + dx;
                    const bz = tz + dz;
                    for (let dir = 0; dir < 4; dir++) {
                        const ek = edgeKeyOf(plane, bx, bz, dir);
                        const id = doorOverrides.get(ek) ?? staticDoorByEdge.get(ek)?.id;
                        if (id == null) continue;
                        const def = doorDefs.get(id);
                        if (!def || def.height <= 0) continue;
                        const x1 = bx - 0.5;
                        const z1 = bz - 0.5;
                        const [ex1, ez1, ex2, ez2] =
                            dir === 0
                                ? [x1, z1, x1 + 1, z1]
                                : dir === 1
                                  ? [x1, z1, x1, z1 + 1]
                                  : dir === 2
                                    ? [x1 + 1, z1, x1, z1 + 1]
                                    : [x1, z1, x1 + 1, z1 + 1];
                        const d = segDist(fx, fz, ex1, ez1, ex2, ez2);
                        if (d < bestD) {
                            bestD = d;
                            best = {type: "wall", id, name: def.name, x: bx, z: bz, dir};
                        }
                    }
                }
            }
            return best;
        };

        // The object or boundary drawn at the cursor, from the shared pick: frontmost, and correct through
        // cut-outs, so a tall gate answers across its whole silhouette.
        const idPick = (clientX: number, clientY: number): Target => {
            if (!objLib) return null;
            if (!ensurePickAt(clientX, clientY)) return null;
            const a = idBuf[3];
            // Only the marker nibble is a hit: 0 is sky, 255 terrain.
            if (a < 8 || a > 15) return null;
            const val = idBuf[0] | (idBuf[1] << 8) | (idBuf[2] << 16) | (a << 24);
            const x = (val >> 12) & 4095;
            const z = val & 4095;
            const plane = kindsFor(stateRef.current.floor).plane;
            if (((val >> 26) & 1) === 1) {
                const dir = (val >> 24) & 3;
                const ek = edgeKeyOf(plane, x, z, dir);
                const id = doorOverrides.get(ek) ?? staticDoorByEdge.get(ek)?.id;
                const def = id != null ? doorDefs?.get(id) : undefined;
                return def && id != null ? {type: "wall", id, name: def.name, x, z, dir} : null;
            }
            return objectAtTile(plane, x, z);
        };

        // Everything under the cursor, one candidate per layer: the menu offers them all, hover and selection
        // take the first by fixed precedence. A bot under the cursor always wins; other entities compete with
        // objects by depth.
        interface Layers {
            bot: Entity3D | null;
            ent: Entity3D | null;
            ground: GroundItem3D[];
            wall: Target;
            obj: Target;
            tile: {x: number; z: number} | null;
            entDepth: number | null;
            objDepth: number | null;
        }
        // How far along the view a point of the world is, from the camera.
        const viewDepthOf = () => {
            const camPos = camera.position;
            const viewDir = new THREE.Vector3(
                -Math.cos(pitch) * Math.sin(yaw),
                -Math.sin(pitch),
                -Math.cos(pitch) * Math.cos(yaw),
            );
            return (wx: number, wy: number, wz: number) =>
                (wx - camPos.x) * viewDir.x + (wy - camPos.y) * viewDir.y + (wz - camPos.z) * viewDir.z;
        };
        // Where an entity can be hovered on the canvas, in its pixels: the ellipse about (sx, cy) of half-axes halfW and
        // ry, its feet at sy; null where the free camera does not draw it. W is the world's width in engine units.
        const entityBox = (e: Entity3D, W: number, depthOf: ReturnType<typeof viewDepthOf>) => {
            const r = canvasRect;
            const wx = W - (e.x * 128 + 64);
            const wyFeet = heightAt(e.x, e.z);
            const wz = e.z * 128 + 64;
            const feetDepth = depthOf(wx, wyFeet, wz);
            // Through the free camera, what is drawn is what can be hovered.
            if (camera === persp && (feetDepth < FREE_NEAR || !spritesDrawnAt(e.x, e.z))) return null;
            // A pixel's worth of engine units at the feet.
            const pxPerUnit =
                camera === persp
                    ? ((r.height / 2) * persp.projectionMatrix.elements[5]) / feetDepth
                    : r.width / (ortho.right - ortho.left);
            const feet = new THREE.Vector3(wx, wyFeet, wz).project(camera);
            const dims = e.kind === "npc" && e.npcId != null ? npcSprites.dims(e.npcId) : null;
            const wUnits = dims ? Math.max(56, dims.w) : 90;
            const hUnits = dims ? Math.max(70, dims.h) : 230;
            const fighting = e.dir === 8 || e.dir === 9;
            const shift = e.dir === 8 ? -30 : e.dir === 9 ? 30 : 0;
            const halfW = (wUnits / 2 + (fighting ? 15 : 0)) * pxPerUnit;
            const height = hUnits * pxPerUnit;
            const sx = ((feet.x + 1) / 2) * r.width + shift * pxPerUnit;
            const sy = ((1 - feet.y) / 2) * r.height;
            const plateH = dims ? dims.h : e.appearance ? 220 : 130;
            // The box reaches up to the nameplate, drawn 12 px above the sprite, so head and plate leave no gap.
            const top = Math.min(sy - height, sy - plateH * pxPerUnit - 12);
            const bottom = sy + 10;
            return {sx, sy, cy: (top + bottom) / 2, halfW, ry: (bottom - top) / 2, height, hUnits, wx, wyFeet, wz};
        };
        // Each entity's box on the page, its middle and half-axes, where the view resolves it when nothing nearer covers it:
        // for page-driving tests, which find what is drawn without a pick at every pixel.
        window.__w3dFigures = () => {
            const manifest = stateRef.current.manifest;
            const r = canvasRect;
            if (!manifest || !r.width || !r.height) return [];
            const depthOf = viewDepthOf();
            const out: {key: string; x: number; y: number; rx: number; ry: number}[] = [];
            for (const e of entityLayer.current()) {
                const b = entityBox(e, manifest.botXTiles * 128, depthOf);
                if (b) out.push({key: e.key, x: r.left + b.sx, y: r.top + b.cy, rx: b.halfW, ry: b.ry});
            }
            return out;
        };
        const resolveLayers = (clientX: number, clientY: number, stableTile = false): Layers | null => {
            const manifest = stateRef.current.manifest;
            if (!manifest) return null;
            const W = manifest.botXTiles * 128;
            const depthOf = viewDepthOf();
            let bestBot: Entity3D | null = null;
            let bestBotDepth = Infinity;
            let bestEnt: Entity3D | null = null;
            let bestEntDepth = Infinity;
            {
                const r = canvasRect;
                if (r.width && r.height) {
                    const px = clientX - r.left;
                    const py = clientY - r.top;
                    for (const e of entityLayer.current()) {
                        const b = entityBox(e, W, depthOf);
                        if (!b) continue;
                        const nx = (px - b.sx) / b.halfW;
                        const ny = (py - b.cy) / b.ry;
                        if (nx * nx + ny * ny > 1) continue;
                        // Depth at the cursor's height up the upright billboard.
                        const frac = Math.max(0, Math.min(1, (b.sy - py) / b.height));
                        const depth = depthOf(b.wx, b.wyFeet + frac * b.hUnits, b.wz);
                        if (e.kind === "bot") {
                            if (depth < bestBotDepth) {
                                bestBotDepth = depth;
                                bestBot = e;
                            }
                        } else if (depth < bestEntDepth) {
                            bestEntDepth = depth;
                            bestEnt = e;
                        }
                    }
                }
            }
            const p = surfacePoint(clientX, clientY) ?? groundPoint(clientX, clientY);
            if (!p) {
                return {
                    bot: bestBot,
                    ent: bestEnt,
                    ground: [],
                    wall: null,
                    obj: null,
                    tile: null,
                    entDepth: null,
                    objDepth: null,
                };
            }
            const objDepth = depthOf(p.x, p.y, p.z);
            const fx = (W - p.x) / 128 - 0.5;
            const fz = p.z / 128 - 0.5;
            // A click on an entity's ground ring selects it too. The radius stays under a tile, so objects on the
            // next tile keep their clicks.
            if (!bestBot && !bestEnt) {
                const ring = entityLayer.nearestEntity(fx, fz, 0.6);
                if (ring) {
                    if (ring.kind === "bot") bestBot = ring;
                    else {
                        bestEnt = ring;
                        bestEntDepth = depthOf(W - (ring.x * 128 + 64), heightAt(ring.x, ring.z), ring.z * 128 + 64);
                    }
                }
            }
            const stick = (f: number, prev: number | null) => {
                const r = Math.floor(f + 0.5);
                if (!stableTile || prev === null) return r;
                return f >= prev - 0.5 - HOVER_TILE_HYST && f <= prev + 0.5 + HOVER_TILE_HYST ? prev : r;
            };
            const tx = stick(fx, stableTile ? hoverTileX : null);
            const tz = stick(fz, stableTile ? hoverTileZ : null);
            if (stableTile) {
                hoverTileX = tx;
                hoverTileZ = tz;
            }
            // Every item within 0.7 tiles, nearest first, so a pile offers all of its items.
            const ground: {g: GroundItem3D; d: number}[] = [];
            for (const g of stateRef.current.groundItems) {
                const d = Math.hypot(g.x - fx, g.z - fz);
                if (d < 0.7) ground.push({g, d});
            }
            ground.sort((a, b) => a.d - b.d);
            const plane = kindsFor(stateRef.current.floor).plane;
            const idHit = idPick(clientX, clientY);
            let wall: Target = null;
            let obj: Target = null;
            if (idHit) {
                if (idHit.type === "wall") wall = idHit;
                else obj = idHit;
            } else if (!objLib) {
                // No id pixels until the object library loads: fall back to proximity.
                wall = wallAtPoint(plane, fx, fz);
                obj = objectAtTile(plane, tx, tz);
            } else {
                // The id pick covers every anchor it can pack, so a miss means no object is drawn under the cursor and
                // the tile stands, even beneath one. Only anchors past the 12-bit range fall back to the footprint.
                const fb = objectAtTile(plane, tx, tz);
                if (fb?.type === "object" && (fb.ax >= 4096 || fb.az >= 4096)) obj = fb;
            }
            return {
                bot: bestBot,
                ent: bestEnt,
                ground: ground.map((e) => e.g),
                wall,
                obj,
                tile: {x: tx, z: tz},
                entDepth: bestEnt ? bestEntDepth : null,
                objDepth,
            };
        };

        // The last frame's tile-to-world mapping, for the debug hooks.
        let lastToWorld: ((x: number, z: number) => THREE.Vector3) | null = null;
        window.__w3dResolve = (x: number, y: number) => resolveTarget(x, y);
        window.__w3dTerrainTile = (x: number, y: number) => terrainTile(x, y);
        const resolveTarget = (clientX: number, clientY: number, stableTile = false): Target => {
            const L = resolveLayers(clientX, clientY, stableTile);
            if (!L) {
                hoverGround = null;
                return null;
            }
            const hoverPlane2 = kindsFor(stateRef.current.floor).plane;
            const mf = stateRef.current.manifest;
            hoverGround =
                L.tile && mf
                    ? {
                          x: L.tile.x,
                          z: L.tile.z + hoverPlane2 * 944,
                          floor: hoverPlane2,
                          world: new THREE.Vector3(
                              mf.botXTiles * 128 - (L.tile.x * 128 + 64),
                              surfaceAt(L.tile.x, L.tile.z),
                              L.tile.z * 128 + 64,
                          ),
                      }
                    : null;
            if (L.bot) return {type: "entity", ...L.bot};
            const objTgt: Target = L.wall ?? L.obj;
            if (L.ent) {
                if (objTgt && L.objDepth != null && L.entDepth != null && L.objDepth < L.entDepth) return objTgt;
                return {type: "entity", ...L.ent};
            }
            if (L.ground.length > 0) {
                const g = L.ground[0];
                return {type: "grounditem", id: g.id, name: g.name, x: g.x, z: g.z};
            }
            if (objTgt) return objTgt;
            return L.tile ? {type: "tile", x: L.tile.x, z: L.tile.z} : null;
        };

        const applyHover = (tgt: Target) => {
            hoveringThing = tgt != null && tgt.type !== "tile";
            // Every overlay drawn this frame hears the hover, whatever the target: an entity standing in a zone
            // does not stop the zone highlighting.
            const overlayClaims = overlayHost.hover(hoverGround, syncedOverlays);
            entityLayer.hoverKey = tgt?.type === "entity" ? tgt.key : null;
            npcSprites.highlightKey = tgt?.type === "entity" && tgt.kind === "npc" ? tgt.key : null;
            playerSprites.highlightKey =
                tgt?.type === "entity" && (tgt.kind === "bot" || tgt.kind === "player") ? tgt.key : null;
            const hit =
                tgt?.type === "object"
                    ? transportByAnchor.get(`${tgt.ax},${tgt.az}`)
                    : tgt?.type === "wall"
                      ? transportByWall.get(`${tgt.x},${tgt.z}`)
                      : undefined;
            if (hit) {
                if (hit !== hoverGroup) hoverRow = null;
                hoverGroup = hit;
                hoverLeftAt = 0;
            } else if (hoverGroup) {
                const gp = hoverGround;
                const plane = kindsFor(stateRef.current.floor).plane;
                const onFootprint = gp?.floor === plane && hoverGroup.footprint.has(`${gp.x},${gp.z - plane * 944}`);
                // The transport's footprint and its label hold the hover; anywhere else starts the grace.
                if (onFootprint || labelHovered()) hoverLeftAt = 0;
                else if (hoverLeftAt === 0) hoverLeftAt = performance.now();
            }
            if (tgt?.type === "object") {
                setSceneryGlow(tgt);
                const tiles = [];
                for (let dx = 0; dx < tgt.w; dx++) {
                    for (let dz = 0; dz < tgt.h; dz++) {
                        tiles.push({x: tgt.ax + dx, z: tgt.az + dz});
                    }
                }
                setTileHighlights(tiles);
            } else {
                setSceneryGlow(null);
                if (tgt?.type === "entity" || tgt?.type === "grounditem") {
                    setTileHighlights([{x: Math.round(tgt.x), z: Math.round(tgt.z)}]);
                } else if (tgt?.type === "wall") {
                    setTileHighlights([{x: tgt.x, z: tgt.z}]);
                } else if (tgt?.type === "tile") {
                    // The pick is a frame or two behind the pointer: the terrain's tile is where it is now. A tool's
                    // tile is resolved at once, and is the one its click lands on.
                    const tool = propsRef.current.pickTool === true || propsRef.current.walkTool === true;
                    setTileHighlights([(tool ? null : pointerTile) ?? {x: tgt.x, z: tgt.z}]);
                } else {
                    setTileHighlights([]);
                }
            }
            // A grip drag keeps its handle's cursor: with the pointer captured by the host, the handle's own CSS
            // no longer applies.
            el.style.cursor = areaGrip
                ? areaGripCursor
                : tgt?.type === "entity" ||
                    tgt?.type === "object" ||
                    tgt?.type === "wall" ||
                    tgt?.type === "grounditem" ||
                    overlayClaims
                  ? "pointer"
                  : "";
        };

        // Keyed by textured or not, translucency and frame. The pick pass switches every material in this map, so
        // each variant lives in it.
        const materials = new Map<string, THREE.RawShaderMaterial>();
        // The ground plane's corner heights as the FLATTEN shader reads them: whole numbers, a corner not yet
        // streamed as 0, plus 0.5 where the tile splits along its main diagonal. Uploaded at most every 250 ms
        // while the plane streams in.
        const groundHeightsTex = new THREE.DataTexture(
            new Float32Array(HGRID * HGRID),
            HGRID,
            HGRID,
            THREE.RedFormat,
            THREE.FloatType,
        );
        groundHeightsTex.minFilter = THREE.NearestFilter;
        groundHeightsTex.magFilter = THREE.NearestFilter;
        groundHeightsTex.needsUpdate = true;
        let groundTexRev = -1;
        let groundTexAt = -Infinity;
        // The rows of the ground's grid a terrain cell wrote since the last upload; only they are copied and sent.
        const groundRowsDirty = new Uint8Array(HGRID);
        let groundRowsAny = false;
        const markGroundRows = (z0: number, z1: number) => {
            for (let z = Math.max(0, z0); z <= Math.min(HGRID - 1, z1); z++) groundRowsDirty[z] = 1;
            groundRowsAny = true;
        };
        const refreshGroundHeights = (now: number) => {
            if (heightsRev === groundTexRev || now - groundTexAt < 250) return;
            groundTexRev = heightsRev;
            groundTexAt = now;
            if (!groundRowsAny) return;
            groundRowsAny = false;
            const src = groundOf(0).heights;
            const splits = groundOf(0).splits;
            const dst = groundHeightsTex.image.data as Float32Array;
            for (let z = 0; z < HGRID; z++) {
                if (!groundRowsDirty[z]) continue;
                groundRowsDirty[z] = 0;
                for (let i = z * HGRID, end = i + HGRID; i < end; i++) {
                    dst[i] = (Number.isNaN(src[i]) ? 0 : Math.round(src[i])) + (splits[i] === 1 ? 0.5 : 0);
                }
                // A range counts four components to a texel, whatever the format; one row per range.
                groundHeightsTex.addUpdateRange(z * HGRID * 4, HGRID * 4);
            }
            groundHeightsTex.needsUpdate = true;
        };
        // Frame 1 draws the ground beneath an upper floor, flattened into that floor's frame (FLATTEN); it
        // shares the frame-0 material's texture and scroll uniforms. Front faces only: the bake emits each
        // visible side of a face as its own triangle, wound and shaded for that side.
        // Every texture in one array: one material for all textured geometry (and one for the rest), a layer
        // attribute choosing the texture, so cells merge across textures.
        const texArrayU: THREE.IUniform<THREE.DataArrayTexture | null> = {value: null};
        const vScrollU: THREE.IUniform<number> = {value: 0};
        const sailMeanU: THREE.IUniform<THREE.Vector3> = {value: new THREE.Vector3()};
        const sailBlendU: THREE.IUniform<number> = {value: 0};
        // What turning sails look like from far off, where they are drawn faded out: the disc they sweep, in their
        // mean colour, as opaque as the share of it they cover. It turns with them, about its own centre.
        const sailDiscMat = new THREE.MeshBasicMaterial({transparent: true, depthWrite: false, side: THREE.DoubleSide});
        let sailCover = 0;
        // The longest sail's reach in engine units, for how fast its tip sweeps the screen.
        let sailRadius = 0;
        const scrollLayerU: THREE.IUniform<number> = {value: WATER_TEX};
        // With props.interlaceFog, every world material is compiled with CLIENT_FOG, whose depths this offsets.
        let clientFog = false;
        const clientDepthOffsetU: THREE.IUniform<number> = {value: 0};
        // Frame 2 raises a flat upper floor onto the ground (RAISE). `under` 1 draws only the faces turned away, as
        // seen from below; 2 draws both sides, the far one darker.
        const materialFor = (
            tex: number,
            baked: number,
            translucent = false,
            frame: 0 | 1 | 2 = 0,
            instanced = false,
            sail = false,
            under: 0 | 1 | 2 = 0,
        ) => {
            const textured = tex >= 0;
            const key = `${textured ? "tex" : "flat"}|${translucent ? 1 : 0}${frame ? `|frame${frame}` : ""}${instanced ? "|inst" : ""}${sail ? "|sail" : ""}${under ? `|under${under}` : ""}`;
            let m = materials.get(key);
            if (m) return m;
            const uniforms: Record<string, THREE.IUniform> = {
                map: texArrayU,
                textured: {value: textured},
                vScroll: vScrollU,
                scrollLayer: scrollLayerU,
                pickMode: {value: 0},
                clientDepthOffset: clientDepthOffsetU,
                ...(sail ? {sailMean: sailMeanU, sailBlend: sailBlendU} : {}),
                ...(frame
                    ? {
                          groundHeights: {value: groundHeightsTex},
                          worldWidth: {value: (stateRef.current.manifest?.botXTiles ?? 0) * 128},
                      }
                    : {}),
            };
            m = new THREE.RawShaderMaterial({
                glslVersion: THREE.GLSL3,
                vertexShader: VERT,
                fragmentShader: FRAG,
                uniforms,
                side: under === 1 ? THREE.BackSide : under === 2 ? THREE.DoubleSide : THREE.FrontSide,
                defines: {
                    ...(frame === 1 ? {FLATTEN: 1} : frame === 2 ? {RAISE: 1} : {}),
                    ...(under ? {UNDER: under} : {}),
                    ...(instanced ? {INSTANCED: 1} : {}),
                    ...(sail ? {SAIL: 1} : {}),
                    ...(clientFog ? {CLIENT_FOG: 1} : {}),
                },
            });
            m.userData.desc = {tex: textured ? 0 : -1, baked, translucent, instanced};
            if (sail) m.transparent = true;
            if (translucent) {
                m.transparent = true;
                m.depthWrite = false;
                // The client's translucent scanline adds the face's colour to half the background: src + dst / 2,
                // not an alpha blend. https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/graphics/two/GraphicsController.java#L96
                m.blending = THREE.CustomBlending;
                m.blendEquation = THREE.AddEquation;
                m.blendSrc = THREE.OneFactor;
                m.blendDst = THREE.ConstantColorFactor;
                m.blendColor = new THREE.Color(0.5, 0.5, 0.5);
            }
            // What the pick pass restores after forcing NoBlending and depth writes.
            m.userData.blending = m.blending;
            m.userData.depthWrite = m.depthWrite;
            if (under === 1) {
                m.stencilWrite = true;
                m.stencilWriteMask = 0;
                m.stencilFunc = THREE.NotEqualStencilFunc;
                m.stencilRef = FIGURE_STENCIL;
            }
            materials.set(key, m);
            return m;
        };
        // Materials whose programs have been asked for, by the first object that showed each.
        const linking = new WeakSet<THREE.Material>();
        // The world's own materials' programs, started before any of the world arrives to draw with them.
        const linkWorldPrograms = (baked: number) => {
            const probe = new THREE.Group();
            for (const tex of [0, -1]) {
                for (const translucent of [false, true]) {
                    for (const instanced of [false, true]) {
                        const m = materialFor(tex, baked, translucent, 0, instanced);
                        if (linking.has(m)) continue;
                        linking.add(m);
                        probe.add(new THREE.Mesh(new THREE.BufferGeometry(), m));
                    }
                }
            }
            if (probe.children.length > 0) renderer.compile(probe, camera, scene);
        };

        window.__w3dAnim = () => ({
            anims: objLib ? objLib.anims.size : -1,
            ...sceneryInstances.describe(),
        });
        // The ground items on the floor shown, each where it is drawn on the page.
        window.__w3dGround = () => {
            const r = host.getBoundingClientRect();
            const at = lastToWorld;
            if (!at) return [];
            return stateRef.current.groundItems.map((g) => {
                const v = at(g.x, g.z).project(camera);
                return {
                    id: g.id,
                    x: g.x,
                    z: g.z,
                    sx: r.left + ((v.x + 1) / 2) * r.width,
                    sy: r.top + ((1 - v.y) / 2) * r.height,
                };
            });
        };
        window.__w3dSel = () => ({
            selectedEntityKey: entityLayer.selectedEntityKey,
            hoverKey: entityLayer.hoverKey,
            propSelected: propsRef.current.selectedBot ?? null,
        });
        window.__w3dWindmills = () => {
            const out: {plane: number; visible: boolean; quat: number[]}[] = [];
            for (const [, mills] of windmillMeshes) {
                for (const {group} of mills) {
                    out.push({
                        plane: group.userData.plane as number,
                        visible: group.visible,
                        quat: [group.quaternion.x, group.quaternion.y, group.quaternion.z, group.quaternion.w],
                    });
                }
            }
            return out;
        };
        // The meshes the next frame draws, by what holds them: a region's kind, or the scene child's name or type.
        window.__w3dDraws = () => {
            const out: Record<string, number> = {};
            const walk = (o: THREE.Object3D, label: string) => {
                if (!o.visible) return;
                if (o instanceof THREE.Mesh || o instanceof THREE.Points || o instanceof THREE.Line)
                    out[label] = (out[label] ?? 0) + 1;
                for (const c of o.children) walk(c, label);
            };
            for (const c of scene.children) {
                const kind = (c.userData.kind as string | undefined) ?? (c.name || c.type);
                walk(c, c.userData.region ? `region ${kind}` : kind);
            }
            out.slowestRegionMs = batches.slowestMs;
            out.rebuilds = batches.rebuilds;
            for (const [k, ms] of Object.entries(batches.slowestByKind)) out[`slowest ${k} ms`] = ms;
            let regions = 0;
            let regionMeshes = 0;
            for (const g of batches.groups()) {
                regions++;
                regionMeshes += g.children.length;
            }
            out.regions = regions;
            out.regionMeshes = regionMeshes;
            out.sceneChildren = scene.children.length;
            return out;
        };
        // Bytes of region geometry by kind and of the scenery's buffers, and how many cells are built.
        window.__w3dMem = () => ({
            ...batches.bytesByKind,
            cellsBuilt: loaded.size,
            sceneryInstanced: sceneryInstances.bytes,
            rebuilds: batches.rebuilds,
        });
        window.__w3dPlanes = () => {
            let wrongVisible = 0;
            let retained = 0;
            const byPlane: Record<string, {groups: number; visible: number; ys: number[]; drawnYs: number[]}> = {};
            const ceilings = ceilingPlanesOf(activePlane);
            const check = (g: THREE.Group) => {
                const plane = g.userData.plane as number;
                const ceiling = g.userData.kind === "terrain" && ceilings.includes(plane);
                if (!ceiling && !planeShown(plane, g.userData.kind as string)) {
                    retained++;
                    if (g.visible) wrongVisible++;
                }
                const k = `p${g.userData.plane as number}:${g.userData.kind as string}`;
                const row = (byPlane[k] ??= {groups: 0, visible: 0, ys: [], drawnYs: []});
                row.groups++;
                if (g.visible) row.visible++;
                if (!row.ys.includes(g.position.y)) row.ys.push(g.position.y);
                const drawn = g.children.at(0)?.matrixWorld.elements[13];
                if (drawn !== undefined && !row.drawnYs.includes(drawn)) row.drawnYs.push(drawn);
            };
            for (const g of batches.groups()) check(g);
            for (const g of sceneryInstances.groups()) check(g);
            const m = stateRef.current.manifest;
            const tx = m ? (m.botXTiles * 128 - target.x) / 128 : 0;
            const tz = target.z / 128;
            const heightsAtTarget = [0, 1, 2, 3].map((p) => heightAtOf(p)(tx, tz));
            return {
                activePlane,
                retained,
                wrongVisible,
                culled: culledCells,
                loaded: loaded.size,
                scenery: sceneryInstances.cells,
                byPlane,
                heightsAtTarget,
            };
        };
        // Terrain-kind cells built, by key. The whole plane is fetched, its bundle nearest the camera target first. The
        // floor shown and the one before it stay resident, so a switch back is instant; any other is dropped.
        const loaded = new Set<string>();
        // How many cells each static region of the bake holds: a region holding them all is whole, and lets them go.
        let staticRegionCells: Map<string, number> | null = null;
        // A static region is STATIC_REGION cells across and the rows of one bundle down: every cell of it comes in
        // one bundle, so it is whole, merged and let go of before the next bundle is fetched.
        const staticRegionOf = (manifest: WorldMeshManifest, plane: number, kind: string, a: number, b: number) => {
            const bundle = manifest.bundles.find((x) => x.plane === plane && b >= x.bMin && b <= x.bMax);
            return `${plane}:${kind}:${Math.floor(a / STATIC_REGION)},${bundle ? bundle.file : Math.floor(b / STATIC_REGION)}`;
        };
        const sealAtOf = (manifest: WorldMeshManifest, region: string): number => {
            if (!staticRegionCells) {
                staticRegionCells = new Map();
                for (const c of manifest.cells) {
                    const kinds = kindsFor(floorKeyForIndex(c.plane)).kinds;
                    for (const kind of c.kinds) {
                        if (!kinds.includes(kind)) continue;
                        const r = staticRegionOf(manifest, c.plane, kind, c.a, c.b);
                        staticRegionCells.set(r, (staticRegionCells.get(r) ?? 0) + 1);
                    }
                }
            }
            return staticRegionCells.get(region) ?? 0;
        };
        // Bundle files being fetched, and those every cell of which has arrived.
        const inflight = new Set<string>();
        const fetchedBundles = new Set<string>();
        const bundleByUrl = new Map<string, WorldMeshBundle>();
        const urlByFile = new Map<string, string>();
        // Stopped because their floor is no longer wanted: not tried again until it is.
        const cancelled = new Set<string>();
        let queue: {bundle: WorldMeshBundle; d: number}[] = [];
        let queuedPlanes: number[] = [];
        // Cells unpacked and waiting to be built, and the keys of the floor's cells not built yet.
        let arrived: {plane: number; a: number; b: number; kind: number; cell: ParsedCell}[] = [];
        // Each plane's cells' corners, as the bundle worker places them.
        const cornersByPlane = new Map<number, [number, number, number, number][]>();
        const cornersOf = (manifest: WorldMeshManifest, plane: number) => {
            let c = cornersByPlane.get(plane);
            if (!c) {
                c = manifest.cells
                    .filter((cell) => cell.plane === plane)
                    .map((cell) => [cell.a, cell.b, cell.botX0, cell.botZ0]);
                cornersByPlane.set(plane, c);
            }
            return c;
        };
        const wanted = new Set<string>();
        let cellMeta: Map<string, WorldMeshCell> | null = null;
        let queuedFloor: FloorKey | null = null;
        let queuedBelow: boolean | null = null;
        // The ceiling planes queued with the floor: fetched after it, never waited for.
        let queuedCeilings: number[] = [];
        const BUNDLE_CONCURRENCY = 1;
        // How long a bundle that failed waits before it is fetched again.
        const BUNDLE_RETRY_MS = 5000;
        // A bundle silent this long, in ms, is given up and fetched again: one at a time, a stalled one holds back all.
        const BUNDLE_IDLE_MS = 20000;
        // When each bundle being fetched was last heard from, by file.
        const lastHeard = new Map<string, number>();
        const watchBundles = () => {
            const now = performance.now();
            for (const file of inflight) {
                const url = urlByFile.get(file);
                if (!url || now - (lastHeard.get(file) ?? now) < BUNDLE_IDLE_MS) continue;
                lastHeard.set(file, now);
                bundles.cancel(url);
            }
        };
        const watchTimer = setInterval(watchBundles, 250);
        const retryTimers = new Set<ReturnType<typeof setTimeout>>();
        // Set when cells arrive, so the next pump puts the nearest first.
        let arrivedUnsorted = false;
        // How long one pump may spend building cells before it yields: a frame's worth while the world is shown, more
        // while nothing is, when only the page around the view has to stay responsive.
        const BUILD_BUDGET_MS = 8;
        // Scenery cells built in one pump at most, however much of its budget is left.
        const SCENERY_CELLS_PER_PUMP = 8;
        // How long a region waits after a change, while cells still arrive, before it merges.
        const REGION_QUIET_MS = 300;
        const HIDDEN_BUILD_BUDGET_MS = 40;
        const buildBudget = () =>
            presented && propsRef.current.visible !== false ? BUILD_BUDGET_MS : HIDDEN_BUILD_BUDGET_MS;
        const cellKeyFor = (plane: number, a: number, b: number, kind: string) => `p${plane}_${a}_${b}_${kind}`;

        let pumpTimer: ReturnType<typeof setTimeout> | undefined;
        const schedulePump = () => {
            pumpTimer ??= setTimeout(() => {
                pumpTimer = undefined;
                pump();
            }, 0);
        };
        const bundles = new BundleLoader((msg) => {
            const bundle = bundleByUrl.get(msg.url);
            if (!bundle) return;
            lastHeard.set(bundle.file, performance.now());
            for (const c of msg.cells) arrived.push({plane: bundle.plane, ...c});
            if (msg.cells.length > 0) arrivedUnsorted = true;
            if (msg.done) {
                inflight.delete(bundle.file);
                if (!msg.error) {
                    // A bundle of a plane dropped while it came in is fetched again when that plane is wanted.
                    if (residentPlanes.includes(bundle.plane)) fetchedBundles.add(bundle.file);
                } else if (cancelled.has(bundle.file)) {
                    cancelled.delete(bundle.file);
                } else {
                    // What did arrive stays; the rest is fetched again a little later, while its floor is wanted.
                    const retry = setTimeout(() => {
                        retryTimers.delete(retry);
                        if (disposed || !queuedPlanes.includes(bundle.plane)) return;
                        if (inflight.has(bundle.file) || fetchedBundles.has(bundle.file)) return;
                        queue.push({bundle, d: 0});
                        schedulePump();
                    }, BUNDLE_RETRY_MS);
                    retryTimers.add(retry);
                }
            }
            schedulePump();
        });
        let reportedPending = -1;
        const buildCell = (c: (typeof arrived)[number], manifest: WorldMeshManifest) => {
            sceneRev++;
            const kind = CELL_KINDS[c.kind];
            const key = cellKeyFor(c.plane, c.a, c.b, kind);
            wanted.delete(key);
            const cell = cellMeta?.get(`${c.plane}_${c.a}_${c.b}`);
            // A bundle holds every kind of its plane; a floor draws only its own. A dropped plane's late cells are not.
            if (!cell || loaded.has(key) || !residentPlanes.includes(c.plane)) return;
            if (!kindsFor(floorKeyForIndex(c.plane)).kinds.includes(kind)) return;
            const group = new THREE.Group();
            group.userData.kind = kind;
            group.userData.plane = cell.plane;
            if (kind === "terrain") groundOf(cell.plane).add(c.cell);
            for (const g of c.cell.groups) {
                const geo = new THREE.BufferGeometry();
                geo.setAttribute("position", new THREE.BufferAttribute(g.position, 3));
                // Bytes, which the shader reads as the floats 0 to 255 they stand for.
                geo.setAttribute("shade", new THREE.BufferAttribute(g.shade, 1));
                if (g.base) geo.setAttribute("base", new THREE.BufferAttribute(g.base, 3, true));
                if (g.uv) geo.setAttribute("uv", new THREE.BufferAttribute(g.uv, 2));
                geo.setIndex(new THREE.BufferAttribute(g.index, 1));
                group.add(new THREE.Mesh(layered(geo, g.tex), materialFor(g.tex, manifest.baked)));
            }
            loaded.add(key);
            const region = staticRegionOf(manifest, cell.plane, kind, cell.a, cell.b);
            batches.add(key, freezeTransform(group), region, cell.plane, kind, sealAtOf(manifest, region));
            if (kind === "terrain") {
                heightsRev++;
                heightsChangedAt = performance.now();
                if (cell.plane === 0) markGroundRows(cell.botZ0, cell.botZ0 + manifest.cellTiles);
                const ck = cellKeyOf(cell.plane, cell.botX0, cell.botZ0);
                terrainReady.add(ck);
                dirtyCells.add(ck);
                for (const waiting of sceneryWaits.get(ck) ?? []) dirtyCells.add(waiting);
                sceneryWaits.delete(ck);
                const waits = transportWaits.get(ck);
                transportWaits.delete(ck);
                for (const w of waits ?? []) w();
            }
        };

        // The planes whose cells may be resident: the floor asked for and the one before it.
        let residentPlanes: number[] = [];
        // Drops every cell, region and scenery of `plane`, and what says its bundles were fetched, so it loads afresh.
        const dropPlane = (plane: number) => {
            const prefix = `${plane}:`;
            for (const key of [...windmillMeshes.keys()]) if (key.startsWith(prefix)) disposeSceneryCell(key);
            sceneryInstances.dropPlane(plane);
            for (const key of [...doorMeshes.keys()]) if (key.startsWith(prefix)) disposeDoorCell(key);
            batches.dropPlane(plane);
            for (const key of [...loaded]) if (key.startsWith(`p${plane}_`)) loaded.delete(key);
            for (const set of [terrainReady, dirtyCells, sceneryWaiting]) {
                for (const key of [...set]) if (key.startsWith(prefix)) set.delete(key);
            }
            for (const key of [...sceneryWaits.keys()]) if (key.startsWith(prefix)) sceneryWaits.delete(key);
            for (const b of stateRef.current.manifest?.bundles ?? []) {
                if (b.plane === plane) fetchedBundles.delete(b.file);
            }
            arrived = arrived.filter((c) => c.plane !== plane);
        };

        // One bundle at a time, the next once the one before is built and its static regions merged: what the page
        // holds at once is about one bundle's cells over the world it has built, never the whole plane's.
        const startBundles = (manifest: WorldMeshManifest) => {
            const worldWidthUnits = manifest.botXTiles * 128;
            while (
                inflight.size < BUNDLE_CONCURRENCY &&
                queue.length > 0 &&
                arrived.length === 0 &&
                !batches.staticPending
            ) {
                const next = queue.shift();
                if (!next) break;
                const {bundle} = next;
                if (fetchedBundles.has(bundle.file) || inflight.has(bundle.file)) continue;
                inflight.add(bundle.file);
                const url = worldMeshBundleUrl(bundle, manifest.baked);
                bundleByUrl.set(url, bundle);
                urlByFile.set(bundle.file, url);
                lastHeard.set(bundle.file, performance.now());
                bundles.load(url, bundle.rawBytes, worldWidthUnits, cornersOf(manifest, bundle.plane));
            }
        };

        const pump = () => {
            const st = stateRef.current;
            const manifest = st.manifest;
            if (!manifest) return;
            const worldWidthUnits = manifest.botXTiles * 128;
            // The floor asked for loads while the shown one stays up.
            const {plane} = kindsFor(st.wantFloor);
            cellMeta ??= new Map(manifest.cells.map((c) => [`${c.plane}_${c.a}_${c.b}`, c]));

            const ceilings = ceilingPlanesOf(plane);
            if (queuedFloor !== st.wantFloor || queuedBelow !== st.below || ceilings.join() !== queuedCeilings.join()) {
                queuedFloor = st.wantFloor;
                queuedBelow = st.below;
                queuedCeilings = ceilings;
                const botX = (worldWidthUnits - target.x) / 128;
                const botZ = target.z / 128;
                const stacked = st.below && (plane === 1 || plane === 2);
                const floorPlanes = stacked ? Array.from({length: plane + 1}, (_, p) => p) : [plane];
                const planes = [...floorPlanes, ...ceilings.filter((p) => !floorPlanes.includes(p))];
                // The floor shown stays until the one asked for is ready to take its place.
                const shownPlane = kindsFor(st.floor).plane;
                const shownPlanes =
                    st.below && (shownPlane === 1 || shownPlane === 2)
                        ? Array.from({length: shownPlane + 1}, (_, p) => p)
                        : [shownPlane];
                const keep = new Set([...planes, ...queuedPlanes, ...shownPlanes, ...ceilingPlanesOf(shownPlane)]);
                for (const p of residentPlanes) if (!keep.has(p)) dropPlane(p);
                residentPlanes = [...keep];
                queue = [];
                queuedPlanes = planes;
                wanted.clear();
                for (const cell of manifest.cells) {
                    if (!floorPlanes.includes(cell.plane)) continue;
                    const kinds = kindsFor(floorKeyForIndex(cell.plane)).kinds;
                    for (const kind of cell.kinds) {
                        const key = cellKeyFor(cell.plane, cell.a, cell.b, kind);
                        if (!loaded.has(key) && kinds.includes(kind)) wanted.add(key);
                    }
                }
                // Another floor's downloads would hold this one's back.
                for (const file of inflight) {
                    const url = urlByFile.get(file);
                    const b = url ? bundleByUrl.get(url) : undefined;
                    if (url && b && !planes.includes(b.plane)) {
                        cancelled.add(file);
                        bundles.cancel(url);
                    }
                }
                arrivedUnsorted = true;
                // A bake of another format may have none: it draws nothing, and the host says it is out of date.
                for (const bundle of (manifest.bundles as WorldMeshBundle[] | undefined) ?? []) {
                    if (!planes.includes(bundle.plane)) continue;
                    if (fetchedBundles.has(bundle.file) || inflight.has(bundle.file)) continue;
                    // Rows b of a bundle are whole sector rows; a sector row's middle is 48 (b - 37) tiles down.
                    const midZ = ((bundle.bMin + bundle.bMax) / 2 - 37) * manifest.cellTiles;
                    const midX = manifest.botXTiles / 2;
                    // The ceilings come after the floor itself.
                    const after = floorPlanes.includes(bundle.plane) ? 0 : 1e6;
                    queue.push({bundle, d: after + Math.abs(midZ - botZ) + Math.abs(midX - botX) / 4});
                }
                queue.sort((x, y) => x.d - y.d);
            }

            startBundles(manifest);

            // The floor's own cells first, nearest the camera first.
            if (arrivedUnsorted && arrived.length > 1) {
                arrivedUnsorted = false;
                const camX = (worldWidthUnits - target.x) / 128;
                const camZ = target.z / 128;
                const rank = (c: (typeof arrived)[number]) => {
                    const cell = cellMeta?.get(`${c.plane}_${c.a}_${c.b}`);
                    const d = cell ? Math.hypot(cell.botX0 + 24 - camX, cell.botZ0 + 24 - camZ) : 1e9;
                    return (queuedCeilings.includes(c.plane) ? 5e6 : queuedPlanes.includes(c.plane) ? 0 : 1e7) + d;
                };
                const ranked = arrived.map((c) => ({c, r: rank(c)}));
                ranked.sort((x, y) => x.r - y.r);
                arrived = ranked.map((x) => x.c);
            }
            // Built a few at a time, so loading never holds a frame back long.
            const buildStart = performance.now();
            let built = 0;
            const budget = buildBudget();
            while (built < arrived.length && performance.now() - buildStart < budget) {
                buildCell(arrived[built++], manifest);
            }
            arrived = built === arrived.length ? [] : arrived.slice(built);
            if (arrived.length > 0) schedulePump();

            // Overrides are exactly the observations that differ from the static placements: one no longer among
            // them reverts to the static object. Each change dirties only its own cell.
            if (st.observedRev !== lastObservedRev && objLib) {
                lastObservedRev = st.observedRev;
                const dirtyKey = (k: string) => {
                    const [p0, rest] = [k.split(":")[0], k.split(":")[1]];
                    const [x, z] = rest.split(",").map(Number);
                    dirtyCells.add(cellKeyOf(parseInt(p0, 10), x, z));
                };
                if (doorDefs) {
                    const freshDoors = differingEdges(
                        edgeOverrides(st.observedDoors),
                        (ek) => staticDoorByEdge.get(ek)?.id,
                    );
                    for (const [ek, id] of freshDoors) {
                        if (doorOverrides.get(ek) !== id) {
                            doorOverrides.set(ek, id);
                            dirtyKey(ek);
                        }
                    }
                    for (const ek of [...doorOverrides.keys()]) {
                        if (!freshDoors.has(ek)) {
                            doorOverrides.delete(ek);
                            dirtyKey(ek);
                        }
                    }
                }
                const fresh = differingObjects(objectOverrides(st.observed), (tk) => staticByTile.get(tk));
                for (const [tk, ov] of fresh) {
                    const was = overrides.get(tk);
                    if (was?.id !== ov.id || was.dir !== ov.dir) dirtyKey(tk);
                }
                for (const tk of overrides.keys()) {
                    if (!fresh.has(tk)) dirtyKey(tk);
                }
                overrides = fresh;
            }
            if (objLib) {
                // A few dirty cells per pump, each only once its terrain is in, so scenery sits on real ground; the
                // rest on the next, at once.
                const sceneryStart = performance.now();
                let n = 0;
                const sceneryBudget = buildBudget();
                for (const key of dirtyCells) {
                    if (n++ >= SCENERY_CELLS_PER_PUMP || performance.now() - sceneryStart >= sceneryBudget) break;
                    dirtyCells.delete(key);
                    if (terrainReady.has(key)) {
                        sceneRev++;
                        buildSceneryCell(key);
                        buildDoorCell(key);
                    }
                }
                if (dirtyCells.size > 0) schedulePump();
            }
            // Regions merge once the cells they hold stop changing within a pump.
            // While cells still arrive, a region waits for its neighbours a moment rather than merge once for each.
            const building = dirtyCells.size > 0 || arrived.length > 0;
            if (batches.pending && !batches.flush(buildBudget(), building ? REGION_QUIET_MS : 0)) schedulePump();
            startBundles(manifest);
            syncUrl();
            const pending = wanted.size + dirtyCells.size;
            if (pending !== reportedPending) {
                reportedPending = pending;
                propsRef.current.onStreamPending?.(pending);
            }
        };

        let disposed = false;
        // Whether the view has shown its world: until then it builds unseen, and shows it in one frame.
        let presented = false;
        // Whether the scene's shaders have compiled for the presentation the gate waits on.
        let compiled: "no" | "compiling" | "yes" = "no";
        // Whether the scene has been drawn at all, which compiles what it drew.
        let rendered = false;
        let texturesLoading = false;
        const loadTextures = (baked: number) => {
            if (texArrayU.value || texturesLoading) return;
            texturesLoading = true;
            loadTextureArray(worldMeshTexturesUrl(baked)).then(
                (t) => {
                    texturesLoading = false;
                    if (disposed) {
                        t.dispose();
                        return;
                    }
                    texArrayU.value = t;
                    failedParts.delete("textures");
                },
                (e: unknown) => {
                    texturesLoading = false;
                    failedParts.add("textures");
                    console.warn("[world3d] the textures did not load:", e);
                },
            );
        };
        let objLibLoading = false;
        // The library resolves null until it is baked; the retry interval below calls this again.
        const loadObjLib = (baked: number) => {
            if (objLib || objLibLoading) return;
            objLibLoading = true;
            void ObjectLibrary.fetch(baked).then((lib) => {
                objLibLoading = false;
                if (!lib) failedParts.add("object library");
                if (disposed || !lib) return;
                failedParts.delete("object library");
                objLib = lib;
                instancedModels = null;
                for (const key of terrainReady) dirtyCells.add(key);
            });
        };
        // A hidden view fetches none of the world until it is first shown: a page that opens on another view, or
        // never shows this one, downloads none of it.
        let streaming = false;
        const startStreaming = () => {
            const m = stateRef.current.manifest;
            if (streaming || !m || (propsRef.current.visible === false && !propsRef.current.warm)) return;
            streaming = true;
            linkWorldPrograms(m.baked);
            loadObjLib(m.baked);
            loadTextures(m.baked);
            loadDoorData();
            loadNpcAtlas();
            loadItemAtlas();
            pump();
        };
        if (propsRef.current.visible !== false || propsRef.current.warm) bundles.prepare();
        fetchWorldMeshManifest()
            .then((m) => {
                if (disposed) return;
                stateRef.current.manifest = m;
                propsRef.current.onManifest?.(m);
                const worldWidthUnits = m.botXTiles * 128;
                worldMaxUnits = Math.max(m.botXTiles, m.botZTiles) * 128;
                const f = stateRef.current.focusBot;
                const sv = propsRef.current.sharedView?.current;
                const fx = sv?.x ?? num(q.get("x")) ?? f.x;
                const fz = sv?.z ?? num(q.get("z")) ?? f.z;
                const tx = worldWidthUnits - fx * 128;
                const tz = fz * 128;
                target.set(tx, 0, tz);
                cameraPlaced = true;
                // The shared camera whole, as it is now: the host may have placed it again since the view began.
                if (sv) adoptShared();
                else applyCamera();
                // The view's own URL: a shared camera seeded from it carries the same x and z.
                const eyeTiles = propsRef.current.writeUrl === false ? null : num(q.get("eye"));
                if (eyeTiles != null) {
                    setFree(true);
                    eye.set(tx, eyeTiles * 128, tz);
                    const p0 = num(q.get("pitch"));
                    if (p0 != null) {
                        pitch = Math.max(-FREE_PITCH_LIMIT, Math.min(FREE_PITCH_LIMIT, (p0 * Math.PI) / 180));
                    }
                    applyCamera();
                }
                setStatus("");
                startStreaming();
            })
            .catch((e: unknown) =>
                setStatus(`world mesh not ready (${e instanceof Error ? e.message : String(e)}) — retrying…`),
            );
        const retry = setInterval(() => {
            if (!stateRef.current.manifest) {
                fetchWorldMeshManifest()
                    .then((m) => {
                        if (disposed) return;
                        stateRef.current.manifest = m;
                        propsRef.current.onManifest?.(m);
                        worldMaxUnits = Math.max(m.botXTiles, m.botZTiles) * 128;
                        cameraPlaced = true;
                        adoptShared();
                        setStatus("");
                        startStreaming();
                    })
                    .catch(() => {
                        // Not baked yet: the next tick of this interval asks again.
                    });
            } else if (streaming) {
                if (!objLib) loadObjLib(stateRef.current.manifest.baked);
                loadTextures(stateRef.current.manifest.baked);
                loadDoorData();
                loadNpcAtlas();
                loadItemAtlas();
                loadChatFont();
            }
        }, 5000);

        // The tour is a closed loop: waypoint i leads to i + 1 mod N, in the arriving waypoint's `sec`. Yaw is
        // unwrapped by each leg's shortest turn, so the heading joins smoothly across the wrap.
        const flyPts = FLYBY.map((w) => ({...w}));
        const flyN = flyPts.length;
        const flyDyaw: number[] = [];
        for (let i = 0; i < flyN; i++) {
            let d = flyPts[(i + 1) % flyN].yaw - flyPts[i].yaw;
            d = ((((d + 180) % 360) + 360) % 360) - 180;
            flyDyaw.push(d);
        }
        const flyYawWind = flyDyaw.reduce((a, b) => a + b, 0);
        const flyYawCum = [flyPts[0].yaw];
        for (let i = 0; i < flyN; i++) flyYawCum.push(flyYawCum[i] + flyDyaw[i]);
        const flyYawU = (k: number): number => {
            const turns = Math.floor(k / flyN);
            const r = ((k % flyN) + flyN) % flyN;
            return flyYawCum[r] + turns * flyYawWind;
        };
        const flySeg: number[] = [];
        for (let i = 0; i < flyN; i++) flySeg.push(flyPts[(i + 1) % flyN].sec ?? 6);
        const flyT: number[] = [0];
        for (let i = 0; i < flyN; i++) flyT.push(flyT[i] + flySeg[i]);
        const flyTotal = flyT[flyN];
        const flyDtAround = (k: number) =>
            flySeg[((k % flyN) + flyN) % flyN] + flySeg[(((k - 1) % flyN) + flyN) % flyN];
        // Constant speed along a Catmull-Rom spline with time-based tangents over cyclic neighbours: position
        // and velocity stay continuous across every seam, the wrap included, so the loop never stalls.
        const flyAt = (tSec: number) => {
            const manifest = stateRef.current.manifest;
            if (!manifest) return;
            const tt = flyTotal > 0 ? ((tSec % flyTotal) + flyTotal) % flyTotal : 0;
            let i = 0;
            while (i < flyN - 1 && tt >= flyT[i + 1]) i++;
            const u = (tt - flyT[i]) / Math.max(1e-6, flySeg[i]);
            const P = (k: number) => flyPts[((k % flyN) + flyN) % flyN];
            const comp = (get: (w: FlyPoint) => number) => {
                const m0 = (get(P(i + 1)) - get(P(i - 1))) / flyDtAround(i);
                const m1 = (get(P(i + 2)) - get(P(i))) / flyDtAround(i + 1);
                return hermite(get(P(i)), m0, get(P(i + 1)), m1, flySeg[i], u);
            };
            const yawM0 = (flyYawU(i + 1) - flyYawU(i - 1)) / flyDtAround(i);
            const yawM1 = (flyYawU(i + 2) - flyYawU(i)) / flyDtAround(i + 1);
            const yawDeg = hermite(flyYawU(i), yawM0, flyYawU(i + 1), yawM1, flySeg[i], u);
            const worldWidthUnits = manifest.botXTiles * 128;
            target.set(worldWidthUnits - comp((w) => w.x) * 128, 0, comp((w) => w.z) * 128);
            yaw = (yawDeg * Math.PI) / 180;
            pitch = Math.max(PITCH_MIN, Math.min(PITCH_MAX, (comp((w) => w.pitch) * Math.PI) / 180));
            viewHeightUnits = Math.exp(comp((w) => Math.log(w.zoom * 128)));
            fitFrustum();
            applyCamera();
        };

        let lastStream = 0;
        let followPrevT = 0;
        let pendingSnap = false;
        let pendingFresh = false;
        let entitiesEpoch = propsRef.current.entitiesEpoch ?? 0;
        const shotScratch = new THREE.Vector3();
        // Eases the camera towards the shot that frames `framing.also` around `at`. The fit is taken along the
        // screen's own axes, so it is exact at any yaw and pitch; the first frame (dt 0) cuts to it.
        const frameShot = (
            at: THREE.Vector3,
            framing: NonNullable<World3DViewProps["framing"]>,
            dt: number,
            toWorld: (x: number, z: number, out?: THREE.Vector3) => THREE.Vector3,
            now: number,
        ) => {
            const {right, up} = screenBasis();
            const entities = entityLayer.current(now);
            let x0 = 0;
            let x1 = 0;
            let y0 = 0;
            let y1 = 0;
            for (const name of framing.also) {
                const e = followedEntity(entities, name);
                if (!e) continue;
                const d = toWorld(e.x, e.z, shotScratch).sub(at);
                if (framing.reachTiles != null && Math.hypot(d.x, d.z) > framing.reachTiles * 128) continue;
                const sx = d.dot(right);
                const sy = d.dot(up);
                x0 = Math.min(x0, sx);
                x1 = Math.max(x1, sx);
                y0 = Math.min(y0, sy);
                y1 = Math.max(y1, sy);
            }
            // Room for a body around every point, more above its feet than below.
            const pad = 2 * 128;
            x0 -= pad;
            x1 += pad;
            y0 -= pad;
            y1 += 2.5 * pad;
            const toward = framing.toward ?? 0.5;
            const cx = ((x0 + x1) / 2) * toward;
            const cy = ((y0 + y1) / 2) * toward;
            const need = 2 * Math.max(y1 - cy, cy - y0, Math.max(x1 - cx, cx - x0) / aspect);
            const want = Math.min(framing.maxTiles * 128, Math.max(framing.minTiles * 128, need));
            // A group too wide for the frame is cut, never the followed entity: the offset is bounded by the
            // narrower of the frame now and the one eased towards, so the pan never outruns the zoom.
            const shown = Math.min(want, viewHeightUnits);
            const halfW = Math.max(0, (shown * aspect) / 2 - pad);
            const ox = Math.max(-halfW, Math.min(halfW, cx));
            const oy = Math.max(Math.min(0, 2.5 * pad - shown / 2), Math.min(Math.max(0, shown / 2 - pad), cy));
            // A ground step away from the camera rises sin(pitch) of itself on screen, and the target sits at
            // height 0 while the followed entity stands at at.y.
            const ahead = (oy + Math.cos(pitch) * at.y) / Math.max(0.05, Math.sin(pitch));
            const gx = at.x + right.x * ox - Math.sin(yaw) * ahead;
            const gz = at.z + right.z * ox - Math.cos(yaw) * ahead;
            const rate = framing.rate ?? 1;
            const kPan = dt > 0 ? 1 - Math.exp(-dt / ((framing.easeS ?? 0.35) * rate)) : 1;
            const kZoom = dt > 0 ? 1 - Math.exp(-dt / ((framing.easeS ?? 0.8) * rate)) : 1;
            target.x += (gx - target.x) * kPan;
            target.y = 0;
            target.z += (gz - target.z) * kPan;
            viewHeightUnits *= Math.pow(want / viewHeightUnits, kZoom);
            fitFrustum();
        };
        const cullFrustum = new THREE.Frustum();
        const cullViewProj = new THREE.Matrix4();
        const spriteViewProjM = new THREE.Matrix4();
        // Where the sprites were last placed: the inputs they were placed from, and the view's translation then.
        const placed = {key: "", entitiesRev: -1, groundItems: null as unknown, e12: 0, e13: 0, e14: 0, at: -Infinity};
        // How far beyond the canvas, as a share of its half-size, sprites are placed, so a pan shows them until the
        // next placing.
        const SPRITE_PAN_SHARE = 0.5;
        const cullViewInv = new THREE.Matrix4();
        // A group's box from its children's geometry, baked in world space; cached on the group. Null, for a
        // group without geometry, shows it rather than hide it on a guess.
        const cellBox = (g: THREE.Object3D): THREE.Box3 | null => {
            const cached = g.userData.cullBox as THREE.Box3 | null | undefined;
            if (cached !== undefined) return cached;
            let box: THREE.Box3 | null = null;
            for (const child of g.children) {
                const geo = (child as {geometry?: THREE.BufferGeometry}).geometry;
                if (!geo) continue;
                if (!geo.boundingBox) geo.computeBoundingBox();
                if (!geo.boundingBox) continue;
                box = box ? box.union(geo.boundingBox) : geo.boundingBox.clone();
            }
            g.userData.cullBox = box;
            return box;
        };
        const cullBoxScratch = new THREE.Box3();
        const inView = (g: THREE.Object3D): boolean => {
            const box = cellBox(g);
            return box === null || boxInView(box, g);
        };
        // Whether `box`, baked in world space like the geometry of `g`, is in view where `g` is drawn.
        const boxInView = (box: THREE.Box3, g: THREE.Object3D, frustum = cullFrustum): boolean => {
            const frame = g.userData.frame as number | undefined;
            if (g.position.y === 0 && !frame) return frustum.intersectsBox(box);
            cullBoxScratch.copy(box);
            if (frame === 1) {
                // Flattened, a vertex keeps only its height over the ground beneath: at most the box's own height.
                cullBoxScratch.max.y = box.max.y - box.min.y + 128;
                cullBoxScratch.min.y = -128;
            } else if (frame === 2) {
                cullBoxScratch.max.y = box.max.y + GROUND_MAX_UNITS;
            }
            cullBoxScratch.min.y += g.position.y;
            cullBoxScratch.max.y += g.position.y;
            return frustum.intersectsBox(cullBoxScratch);
        };
        // Scenery is culled against a view SCENERY_MARGIN wider on every side, as a share of its half-size, kept until
        // the view turns, zooms or pans past half that margin: a pan then changes the instances drawn, which uploads
        // them all again, only now and then.
        const SCENERY_MARGIN = 0.25;
        const sceneryFrustum = new THREE.Frustum();
        const sceneryCull = new THREE.Matrix4();
        let sceneryCullKey = "";
        let sceneryCullX = 0;
        let sceneryCullY = 0;
        const updateSceneryFrustum = () => {
            const e = cullViewProj.elements;
            // The view's basis and size: a pan moves the view's translation alone, give or take a rounding.
            // A move of the free camera shifts near things on screen more than far ones: it is kept while the eye
            // stays within a sixth of a tile.
            const key =
                camera === persp
                    ? `free|${yaw}|${pitch}|${persp.aspect}|${Math.round(eye.x / 24)},${Math.round(eye.y / 24)},${Math.round(eye.z / 24)}`
                    : `${yaw}|${pitch}|${ortho.left}|${ortho.right}|${ortho.top}|${ortho.bottom}`;
            const kept =
                key === sceneryCullKey &&
                (camera === persp ||
                    (Math.abs(e[12] - sceneryCullX) <= SCENERY_MARGIN / 2 &&
                        Math.abs(e[13] - sceneryCullY) <= SCENERY_MARGIN / 2));
            if (!kept) {
                sceneryCullKey = key;
                sceneryCullX = e[12];
                sceneryCullY = e[13];
                const w = sceneryCull.copy(cullViewProj).elements;
                // Rows x and y: what was at the view's edge is now SCENERY_MARGIN inside it.
                for (const k of [0, 4, 8, 12, 1, 5, 9, 13]) w[k] /= 1 + SCENERY_MARGIN;
                sceneryFrustum.setFromProjectionMatrix(sceneryCull);
            }
            // The far and near planes are the view's own, which a pan moves.
            sceneryFrustum.planes[4].copy(cullFrustum.planes[4]);
            sceneryFrustum.planes[5].copy(cullFrustum.planes[5]);
        };
        const sceneryBoxInView = (box: THREE.Box3, g: THREE.Object3D) => boxInView(box, g, sceneryFrustum);
        // Only the ground has elevation to give up, and only while it is drawn beneath an upper floor.
        const frameOf = (plane: number): 0 | 1 => (plane === 0 && dropOf(plane) > 0 ? 1 : 0);
        // Moves a group to where its plane is drawn: as baked, or a storey lower per floor between it and the
        // active one. Groups are frozen and the frame's one scene walk has run, so a move re-bakes the
        // matrices here.
        // A ceiling group is an upper floor's terrain drawn from below, a storey up per floor above the active one.
        const place = (g: THREE.Object3D, ceiling = false) => {
            const plane = g.userData.plane as number;
            const drop = ceiling ? (activePlane - plane) * STOREY_UNITS : dropOf(plane);
            const frame: 0 | 1 | 2 = ceiling ? (activePlane === 0 ? 2 : 0) : frameOf(plane);
            const under: 0 | 1 | 2 = ceiling
                ? 1
                : camera === persp && ROOF_FACE_KINDS.has(g.userData.kind as string)
                  ? 2
                  : 0;
            // A windmill pivot turns about its hub, so the shader cannot flatten it by position: it moves rigidly
            // by the ground under the hub, and its matrix is live.
            if (g.userData.baseY !== undefined) {
                const m = stateRef.current.manifest;
                const ground =
                    frame && m
                        ? heightAtOf(0)((m.botXTiles * 128 - g.position.x) / 128 - 0.5, g.position.z / 128 - 0.5)
                        : 0;
                g.position.y = g.userData.baseY - ground - drop;
                return;
            }
            const y = 0 - drop;
            if (g.position.y !== y) {
                g.position.y = y;
                g.updateMatrix();
                g.updateMatrixWorld(true);
            }
            if ((g.userData.frame ?? 0) !== frame || (g.userData.under ?? 0) !== under) {
                g.userData.frame = frame;
                g.userData.under = under;
                for (const child of g.children) {
                    const mesh = child as THREE.Mesh;
                    mesh.layers.set(ceiling ? CEILING_LAYER : 0);
                    const d = (mesh.material as THREE.Material).userData.desc as
                        {tex: number; baked: number; translucent: boolean; instanced: boolean} | undefined;
                    if (!d) continue;
                    mesh.material = materialFor(d.tex, d.baked, d.translucent, frame, d.instanced, false, under);
                    // three culls by the sphere where the mesh was baked; flattened, it is drawn elsewhere, so the cell
                    // test stands alone.
                    mesh.frustumCulled = frame === 0;
                }
            }
        };
        let culledCells = 0;
        // Decides every cell group's visibility each frame: plane, roofs, animation frame and viewport. A
        // hidden group spares three the per-mesh culling of its whole subtree, and a cell panned back into
        // view shows on the next frame.
        const updateCullFrustum = () => {
            // The camera is outside the scene graph, so the frame's scene walk has not refreshed it.
            camera.updateMatrixWorld();
            cullViewInv.copy(camera.matrixWorld).invert();
            cullViewProj.multiplyMatrices(camera.projectionMatrix, cullViewInv);
            cullFrustum.setFromProjectionMatrix(cullViewProj);
        };
        const cullCells = (t: number) => {
            updateCullFrustum();
            updateSceneryFrustum();
            const roofs = stateRef.current.roofs;
            const ceilings = ceilingPlanesOf(activePlane);
            if (stackedBelow() || (activePlane === 0 && ceilings.length > 0)) refreshGroundHeights(t);
            culledCells = 0;
            ceilingsDrawn = false;
            for (const g of batches.groups()) {
                const ceiling = g.userData.kind === "terrain" && ceilings.includes(g.userData.plane as number);
                const eligible = ceiling || (groupShown(g) && !(ROOF_KINDS.has(g.userData.kind as string) && !roofs));
                if (eligible) place(g, ceiling);
                g.visible = eligible && inView(g);
                if (ceiling && g.visible) ceilingsDrawn = true;
                if (eligible && !g.visible) culledCells++;
            }
            sceneryInstances.update(
                t,
                (g) => {
                    const shown = groupShown(g);
                    if (shown) place(g);
                    return shown;
                },
                sceneryBoxInView,
            );
            for (const [, mills] of windmillMeshes) {
                for (const {group} of mills) {
                    group.visible = groupShown(group);
                    if (group.visible) place(group);
                }
            }
        };

        // The view shows its world, and a floor asked for replaces the one shown, only once every part of the frame is
        // in: the libraries and atlases, the host's world state and transports, and each cell in view with its ground,
        // walls, roofs, scenery and doors. A part that never loads holds it GATE_MAX_MS at most.
        const GATE_MAX_MS = 20000;
        let gateFloor: FloorKey | null = null;
        let gateSince = 0;
        // Every cell in view of the floor being gated is built: draped overlays may settle on its heights at once.
        let gateCellsDone = false;
        const holdBox = new THREE.Box3();
        const npcAtlasWanted = (): boolean => {
            const low = npcLowAtlas;
            if (!low) return false;
            const devicePxPerUnit = (renderer.getPixelRatio() * hostH) / viewHeightUnits;
            return devicePxPerUnit > low.texelsPerUnit * 1.5;
        };
        const viewProgress = (want: FloorKey): {done: number; total: number} => {
            const st = stateRef.current;
            const manifest = st.manifest;
            let done = 0;
            let total = 0;
            const missing: string[] = [];
            const part = (ok: boolean, name?: string) => {
                total++;
                if (ok || (name !== undefined && failedParts.has(name))) done++;
                else if (name && missing.length < 8) missing.push(name);
            };
            part(manifest != null, "manifest");
            part(objLib != null, "object library");
            part(texArrayU.value != null, "textures");
            part(doorDefs != null, "doors");
            part(npcSprites.ready && !npcAtlasWanted(), "npc atlas");
            part(playerSprites.ready, "player atlas");
            part(groundItems.ready, "item atlas");
            part(entityLayer.chatFont != null, "chat font");
            part(propsRef.current.worldReady !== false, "world state");
            part(propsRef.current.transports !== null, "transports");
            const logged = () => {
                window.__w3dGate = missing;
                const last = window.__w3dGateLog?.at(-1);
                if (missing.join() !== last?.missing.join() || (missing.length === 0 && last.done !== done)) {
                    (window.__w3dGateLog ??= []).push({t: Math.round(performance.now()), missing: [...missing], done});
                }
            };
            if (!manifest) {
                logged();
                return {done, total: total + 1};
            }
            updateCullFrustum();
            const {plane} = kindsFor(want);
            const stacked = st.below && (plane === 1 || plane === 2);
            const worldWidthUnits = manifest.botXTiles * 128;
            const span = manifest.cellTiles * 128;
            let cellsDone = true;
            for (const cell of manifest.cells) {
                if (cell.plane !== plane && !(stacked && cell.plane < plane)) continue;
                const kinds = kindsFor(floorKeyForIndex(cell.plane)).kinds;
                const xMax = worldWidthUnits - cell.botX0 * 128;
                holdBox.min.set(xMax - span, -1024, cell.botZ0 * 128);
                holdBox.max.set(xMax, 2048, cell.botZ0 * 128 + span);
                if (!cullFrustum.intersectsBox(holdBox)) continue;
                for (const kind of kinds) {
                    if (!cell.kinds.includes(kind) || (ROOF_KINDS.has(kind) && !st.roofs)) continue;
                    const ok = loaded.has(cellKeyFor(cell.plane, cell.a, cell.b, kind));
                    if (!ok) cellsDone = false;
                    part(ok, `cell ${cell.plane}_${cell.a}_${cell.b} ${kind}`);
                }
                const ck = cellKeyOf(cell.plane, cell.botX0, cell.botZ0);
                part(
                    failedParts.has("object library") ||
                        (objLib != null &&
                            (doorDefs != null || failedParts.has("doors")) &&
                            !dirtyCells.has(ck) &&
                            !sceneryWaiting.has(ck)),
                    `scenery ${ck}`,
                );
            }
            gateCellsDone = cellsDone;
            // The overlays draped on this frame's heights.
            part(settledHeightsRev === heightsRev, "heights");
            part(!batches.pending, "regions");
            logged();
            return {done, total};
        };
        const gateReady = (want: FloorKey, t: number): boolean => {
            if (want !== gateFloor) {
                gateFloor = want;
                gateSince = t;
                gateCellsDone = false;
            }
            const p = viewProgress(want);
            reportLoading(p.done >= p.total ? null : {...p, holding: presented, floor: want});
            if (p.done >= p.total) return true;
            if (t - gateSince < GATE_MAX_MS) return false;
            console.warn(`[world3d] shown after ${GATE_MAX_MS} ms with ${p.done} of ${p.total} parts in`);
            return true;
        };
        let reportedLoading: ViewLoading | null = {done: 0, total: 1, holding: false};
        let loadingAt = -Infinity;
        const reportLoading = (p: ViewLoading | null) => {
            const now = performance.now();
            const same =
                p === null
                    ? reportedLoading === null
                    : reportedLoading?.done === p.done &&
                      reportedLoading.total === p.total &&
                      reportedLoading.holding === p.holding &&
                      reportedLoading.floor === p.floor;
            // A few times a second: each report renders the host.
            if (same || (p !== null && reportedLoading !== null && now - loadingAt < 200)) return;
            loadingAt = now;
            reportedLoading = p;
            propsRef.current.onLoading?.(p);
            setLoading(p);
        };
        let loopFloor = stateRef.current.floor;

        let raf = 0;
        let warmAt = -Infinity;
        let gatedRenderAt = -Infinity;
        // While gated, a frame is drawn now and then, unseen, so the shaders and uploads are done by the reveal.
        const GATED_RENDER_MS = 250;
        // Starts the programs of materials the scene holds for the first time, hidden ones too (an empty ribbon shows
        // only once it has something to draw), without drawing with them; true when it started any.
        const linkNewPrograms = (): boolean => {
            let started = false;
            scene.traverse((o) => {
                const m = (o as Partial<THREE.Mesh>).material;
                const drawn =
                    o instanceof THREE.Mesh ||
                    o instanceof THREE.Points ||
                    o instanceof THREE.Line ||
                    o instanceof THREE.Sprite;
                if (!m || !drawn) return;
                for (const mat of Array.isArray(m) ? m : [m]) {
                    if (linking.has(mat)) continue;
                    linking.add(mat);
                    renderer.compile(o, camera, scene);
                    started = true;
                }
            });
            return started;
        };
        const step = (t: number) => {
            // On the page's clock, which a capture's virtual one is not.
            const now = performance.now();
            for (const ease of cameraEases) if (!ease(now)) cameraEases.delete(ease);
            // Hidden: cells and the WebGL context stay resident for an instant return, but nothing is rendered, and
            // nothing streamed unless the view is kept warm; the first visible frame is the floor asked for.
            if (propsRef.current.visible === false || !stateRef.current.manifest) {
                const s0 = stateRef.current;
                gateFloor = null;
                if (s0.wantFloor !== s0.floor) setShownFloorIndex(floorIndexForKey(s0.wantFloor));
                if (propsRef.current.visible === false) {
                    if (propsRef.current.warm && s0.manifest && t - warmAt > 250) {
                        warmAt = t;
                        adoptShared();
                        startStreaming();
                        pump();
                    }
                    return;
                }
            }
            readLayout();
            const st = stateRef.current;
            flyByKeys(t);
            keepAboveGround();
            const fl = flightRef.current;
            if (fl) {
                const tSec = (t - fl.start) / 1000;
                flyAt(tSec);
                if (tSec >= flyTotal) {
                    flightRef.current = null;
                    setFlying(false);
                }
            }
            if (st.manifest) {
                startStreaming();
                if (
                    st.wantFloor !== queuedFloor ||
                    st.below !== queuedBelow ||
                    ceilingPlanesOf(kindsFor(st.wantFloor).plane).join() !== queuedCeilings.join()
                ) {
                    pump();
                }
                if (!presented) {
                    if (st.wantFloor !== st.floor) setShownFloorIndex(floorIndexForKey(st.wantFloor));
                } else if (st.wantFloor === st.floor) {
                    if (gateFloor !== null) reportLoading(null);
                    gateFloor = null;
                } else if (gateReady(st.wantFloor, t)) {
                    setShownFloorIndex(floorIndexForKey(st.wantFloor));
                }
                // The render that shows a floor assembles its entities, so its cells show on the frame they do.
                const floorSwapped = st.floor !== loopFloor;
                if (floorSwapped) {
                    gateCellsDone = false;
                    loopFloor = st.floor;
                    activePlane = kindsFor(st.floor).plane;
                    // Every draped layer redrapes on the floor now shown.
                    heightsRev++;
                }
                sightLayer.visible = st.sight;
                watchedSight.visible = st.sight;
                entityLayer.showPlates = st.tags;
                entityLayer.plateFor = propsRef.current.nameplates ?? null;
                if (propsRef.current.selectedKey !== undefined) {
                    entityLayer.selectedEntityKey = propsRef.current.selectedKey;
                }
                entityLayer.plainPlates = propsRef.current.plainLabels === true;
                entityLayer.barsAfterHits = propsRef.current.barsAfterHits === true;
                if ((propsRef.current.interlaceFog === true) !== clientFog) {
                    clientFog = !clientFog;
                    for (const m of materials.values()) {
                        if (clientFog) m.defines.CLIENT_FOG = 1;
                        else delete m.defines.CLIENT_FOG;
                        m.needsUpdate = true;
                    }
                }
                if (snapNextRef.current) {
                    snapNextRef.current = false;
                    pendingSnap = true;
                }
                const epoch = propsRef.current.entitiesEpoch ?? 0;
                if (epoch !== entitiesEpoch) {
                    entitiesEpoch = epoch;
                    pendingFresh = true;
                    pendingSnap = true;
                }
                entityLayer.stepTiles = propsRef.current.stepTiles ?? null;
                const sightDirty = st.entitiesRev !== lastEntitiesRev;
                if (sightDirty) {
                    lastEntitiesRev = st.entitiesRev;
                    // Scrubbing snaps every update; steady playback lerps, replaying the motion as it happened.
                    if (pendingFresh) {
                        pendingFresh = false;
                        entityLayer.reset();
                        npcSprites.forget();
                        playerSprites.forget();
                    }
                    const snap = propsRef.current.scrubbing === true || pendingSnap;
                    // A tick's age by the world's tick, which the feed gives: a seed's old lines are not new.
                    const worldTick = propsRef.current.world?.tick;
                    const tickMs = propsRef.current.tickMs ?? 640;
                    entityLayer.update(
                        st.entities,
                        t,
                        snap,
                        worldTick == null ? undefined : (tick) => (worldTick - tick) * tickMs,
                    );
                    if (pendingSnap) {
                        pendingSnap = false;
                        followPrevT = 0;
                    }
                }
                const worldWidthUnits = st.manifest.botXTiles * 128;
                // Plane-local z. `out` spares a caller placing one label per entity a fresh vector each call.
                const toWorld = (x: number, z: number, out?: THREE.Vector3) =>
                    (out ?? new THREE.Vector3()).set(worldWidthUnits - (x * 128 + 64), heightAt(x, z), z * 128 + 64);
                lastToWorld = toWorld;
                // What lies on the ground follows the terrain as drawn, tile by tile.
                const toSurface = (x: number, z: number, out?: THREE.Vector3) =>
                    (out ?? new THREE.Vector3()).set(worldWidthUnits - (x * 128 + 64), surfaceAt(x, z), z * 128 + 64);
                // The follow moves the camera first, so all that is placed by the camera this frame sees it where it is drawn.
                const tile = propsRef.current.followTile;
                const held = tile ? {x: tile.x, z: tile.z % 944} : null;
                const fol = followName();
                if (fol && !flightRef.current && camera !== persp) {
                    const b = held ?? followedEntity(entityLayer.current(t), fol);
                    if (b) {
                        const wp = toWorld(b.x, b.z);
                        // The target sits at height 0: aimed under the entity's feet, they stand at the view's
                        // centre whatever the ground's height there.
                        const {x: gx, z: gz} = groundAim(wp.x, wp.y, wp.z, pitch, yaw);
                        // Cut, rather than ease, to an entity first seen, seen again, or gone far off at once (a
                        // teleport, a ladder): easing would sweep the camera across the map.
                        const far = Math.hypot(gx - target.x, gz - target.z) > FOLLOW_CUT_TILES * 128;
                        const framing = propsRef.current.framing;
                        // A stall counts as a tenth of a second shown, so the camera never jumps after one.
                        const maxDt = 0.1 * (framing?.rate ?? 1);
                        // A follow begun, or moved to another target nearby (a ghost's respawn, a player seen again),
                        // eases from where the camera is, as a frame's worth of time; a framed shot cuts to its fit.
                        const begun = framing ? 0 : 1 / 60;
                        const dt = far ? 0 : followPrevT ? Math.min(maxDt, (t - followPrevT) / 1000) : begun;
                        if (framing) {
                            frameShot(wp, framing, dt, toWorld, t);
                        } else {
                            // A frame-rate independent ease (time constant 0.12 s) glides over the pauses between
                            // entity updates; a cut (dt 0) snaps.
                            const k = dt > 0 ? 1 - Math.exp(-dt / 0.12) : 1;
                            target.x += (gx - target.x) * k;
                            target.y = 0;
                            target.z += (gz - target.z) * k;
                        }
                        applyCamera();
                        followPrevT = t;
                    } else {
                        followPrevT = 0;
                    }
                } else {
                    followPrevT = 0;
                }
                // Sight is drawn around live bots and the players marked as seeing: an offline bot sees nothing now.
                if (sightDirty) {
                    sightLayer.update(
                        st.entities.filter((e) => (e.kind === "bot" && !e.offline) || e.sees === true),
                        toSurface,
                    );
                }
                // A floor is shown with its ground in view in, so its overlays drape at once.
                const heightsQuiet =
                    floorSwapped ||
                    gateCellsDone ||
                    t - heightsChangedAt >= HEIGHTS_SETTLE_MS ||
                    t - heightsRebuildAt >= HEIGHTS_MAX_STALE_MS;
                if (heightsQuiet) heightsRebuildAt = t;
                // The outline drapes over the terrain, so it redrapes once streamed heights settle.
                if (!sightDirty && heightsQuiet && heightsRev !== lastSightHeightsRev) {
                    sightLayer.update(
                        st.entities.filter((e) => (e.kind === "bot" && !e.offline) || e.sees === true),
                        toSurface,
                    );
                }
                if (heightsQuiet || sightDirty) lastSightHeightsRev = heightsRev;
                const watched = followedEntity(st.entities, propsRef.current.watchedSight);
                const watchedKey = watched ? `${watched.x},${watched.z},${lastSightHeightsRev}` : "";
                if (watchedKey !== watchedAt) {
                    watchedAt = watchedKey;
                    watchedSight.update(watched, toSurface);
                }

                // The prop is the box. A sweep or grip drag in flight wins; when it ends the prop takes over again,
                // kept if the embedder committed it, gone if not.
                const ownedRect = propsRef.current.areaRect ?? null;
                if (!areaDrag && !areaGrip && !sameArea(ownedRect, areaRect)) {
                    areaRect = ownedRect ? {...ownedRect} : null;
                    areaRectDirty = true;
                }
                if (areaRectDirty || (heightsQuiet && heightsRev !== lastAreaHeightsRev)) {
                    areaRectDirty = false;
                    lastAreaHeightsRev = heightsRev;
                    rebuildAreaRect(toSurface);
                }
                frameAreaGrips(toSurface);
                framePinnedMenu(toWorld);
                const tagView = {w: hostW, h: hostH};
                frameRespawnTags(kindsFor(st.floor).plane, st.tags, viewHeightUnits / 128, tagView, toWorld);
                upgradeNpcAtlas();
                entityLayer.lerpMs = propsRef.current.tickMs ?? 640;
                if (heightsQuiet && heightsRev !== settledHeightsRev) settledHeightsRev = heightsRev;
                const plane = kindsFor(st.floor).plane;
                // The view's own draped layers go through the same overlay interface as an embedder's.
                syncedOverlays = [
                    ...(propsRef.current.layers?.dangerZones ? [overlay("danger", dangerZones, null)] : []),
                    overlay("route", routeOverlay, st.route),
                    overlay("plan", planOverlay, st.plan),
                    overlay("trail", trailOverlay, st.trail),
                    ...(st.clusters ? [overlay("clusters", clusterGrid, clustersOf(st.manifest))] : []),
                    ...(st.components || st.reachable ? [overlay("components", walkingComponents, st.reachable)] : []),
                    ...(propsRef.current.overlays ?? []),
                ];
                overlayDueAt =
                    t +
                    overlayHost.sync(syncedOverlays, {
                        floor: plane,
                        heightsRev: settledHeightsRev,
                        zoomTiles: viewHeightUnits / 128,
                        view: tagView,
                        // Overlays work in absolute z, the form their data arrives in.
                        toWorld: (x, zAbs, out) => toSurface(x, zAbs - plane * 944, out),
                        tile: (x, zAbs, out) => groundOf(plane).tile(x, zAbs - plane * 944, out),
                        npcAt: (serverIndex) => {
                            const p = entityLayer.at(`npc:${serverIndex}`, t);
                            return p && {x: p.x, z: p.z + plane * 944, id: p.npcId};
                        },
                    });
                {
                    const shown =
                        stateRef.current.manifest?.wilderness === true && propsRef.current.layers?.wilderness !== false;
                    // Through the free camera the lines stay behind what hides them, and the labels, which name a
                    // line where it leaves the screen, read only from above.
                    wildernessLayer.show(shown, camera !== persp);
                    wildernessLayer.opacity = fogLook().lineOpacity;
                    const stride = wildernessStrideFor(hostH / (viewHeightUnits / 128));
                    if (
                        shown &&
                        (stride !== lastWildStride ||
                            st.floor !== lastWildFloor ||
                            (heightsQuiet && heightsRev !== lastWildHeightsRev))
                    ) {
                        lastWildStride = stride;
                        lastWildFloor = st.floor;
                        lastWildHeightsRev = heightsRev;
                        wildernessLayer.rebuild(stride, toSurface);
                    }
                    wildernessLayer.frameLabels(shown && camera !== persp, camera, hostW, hostH, toSurface);
                }
                {
                    const shown = propsRef.current.layers?.transports !== false;
                    // While a floor loads, the prop already holds its transports and the old floor's stay up.
                    if (
                        st.wantFloor === st.floor &&
                        (propsRef.current.transports !== lastTransports ||
                            shown !== lastTransportsShown ||
                            st.floor !== lastTransportsFloor ||
                            doorsByCell.size !== lastTransportsDoors ||
                            sceneryByTile.size !== lastTransportsSceneryCount ||
                            objLib !== lastTransportsLib)
                    ) {
                        lastTransports = propsRef.current.transports;
                        lastTransportsDoors = doorsByCell.size;
                        lastTransportsShown = shown;
                        lastTransportsFloor = st.floor;
                        lastTransportsSceneryCount = sceneryByTile.size;
                        lastTransportsLib = objLib;
                        clearTransportHover();
                        transportGen++;
                        rebuildTransportGlows();
                    }
                }
                frameTransportChip(t, tagView, toWorld);
                if (entryKey() !== lastEntryKey || (heightsQuiet && heightsRev !== lastEntryHeightsRev)) {
                    lastEntryKey = entryKey();
                    lastEntryHeightsRev = heightsRev;
                    rebuildEntryOutline(toSurface);
                }
                // The client scrolls the water texture a row per frame, https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L12308
                // and a frame is 20 ms, so its 64 rows loop in 1280 ms. https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L397
                vScrollU.value = -((t / 1280) % 1);
                const camToward = new THREE.Vector3(
                    Math.cos(pitch) * Math.sin(yaw),
                    Math.sin(pitch),
                    Math.cos(pitch) * Math.cos(yaw),
                );
                let fogCentre: THREE.Vector3 | null = null;
                if (clientFog && camera === persp) {
                    // The free camera is the client's eye: depths are its own.
                    fogCentre = eye.clone().addScaledVector(camToward, -CLIENT_EYE_UNITS);
                    clientDepthOffsetU.value = 0;
                } else if (clientFog) {
                    const rise = clientLookAlong(target, camToward, (x, z) =>
                        heightAt((worldWidthUnits - x - 64) / 128, (z - 64) / 128),
                    );
                    fogCentre = target.clone().addScaledVector(camToward, rise);
                    clientDepthOffsetU.value = DIST - rise - CLIENT_EYE_UNITS;
                }
                const drawnAt = (p: THREE.Vector3) =>
                    fogCentre == null || clientDepth(p, fogCentre, camToward) < INTERLACE_DRAW_DISTANCE;
                const flights = flightsAt(t);
                if (flights.length > 0) {
                    // Live mobs only, mid-glide: a spawn's marker is no projectile's end. A live NPC drawn apart from
                    // the spawn whose index it holds (`npc:<index>:<id>`) answers for its index too.
                    const posByKey = new Map<string, {x: number; z: number}>();
                    const npcByKey = new Map<string, number>();
                    const aliases: [string, string][] = [];
                    for (const c of entityLayer.current()) {
                        const at = entityLayer.at(c.key, t);
                        if (!at) continue;
                        posByKey.set(c.key, {x: at.x, z: at.z});
                        if (c.kind === "npc" && c.npcId != null) npcByKey.set(c.key, c.npcId);
                        const own = /^(npc:\d+):\d+$/.exec(c.key);
                        if (own) aliases.push([own[1], c.key]);
                    }
                    for (const [k, live] of aliases) {
                        if (posByKey.has(k)) continue;
                        const p = posByKey.get(live);
                        if (p) posByKey.set(k, p);
                        const id = npcByKey.get(live);
                        if (id != null) npcByKey.set(k, id);
                    }
                    projectilesDrawn = projectileLayer.frame(
                        t,
                        flights,
                        (k) => posByKey.get(k) ?? null,
                        toWorld,
                        (k) => {
                            // A player casts at the height of NPC 0, its character's npcId (mudclient.java:5069); an
                            // NPC no longer drawn keeps the height it had.
                            const id = k.startsWith("npc:") ? npcByKey.get(k) : 0;
                            const h = id == null ? null : npcSprites.dims(id)?.h;
                            return h == null ? null : h / 2;
                        },
                        drawnAt,
                    );
                } else {
                    projectilesDrawn = projectileLayer.frame(
                        t,
                        [],
                        () => null,
                        toWorld,
                        () => null,
                    );
                }
                const millAngle = (t / WINDMILL_PERIOD_MS) * Math.PI * 2;
                // Engine units a screen pixel spans. Sails about 36 pixels across (16 units a pixel) begin to give way to
                // the disc they sweep; at 15 pixels (40), where they would be flashing noise, only the disc is drawn.
                const unitsPerPixel = viewHeightUnits / Math.max(1, renderer.domElement.height);
                sailBlendU.value = THREE.MathUtils.smoothstep(unitsPerPixel, 16, 40);
                sailDiscMat.opacity = sailBlendU.value * sailCover;
                sailDiscMat.visible = sailDiscMat.opacity > 0;
                for (const [, mills] of windmillMeshes) {
                    for (const {group, axis, discs} of mills) {
                        if (group.visible) {
                            group.quaternion.setFromAxisAngle(axis, millAngle);
                        }
                        // The client draws the sails' faces, each cut on its own; the disc standing in for them goes
                        // with its hub. Set on a hidden mill too, which a cull may show before the next frame.
                        const drawn = drawnAt(group.position);
                        for (const disc of discs) disc.visible = drawn;
                    }
                }
                entityLayer.groundRev = heightsRev;
                const viewProj = spriteViewProj(camera, spriteViewProjM);
                // The sprites and rings are in world space, so a pan leaves them where they belong, the sprites' depths
                // shifted as the pan shifts every depth; the overlays over them move by the pan's pixels. They are
                // placed again when what they show or how they face the camera changes, when the view has panned far
                // enough to bring in what the last placing left out, and when their entities have moved half a pixel
                // or their frames are due.
                const e = viewProj.elements;
                let spriteView = viewTest(viewProj, worldWidthUnits, SPRITE_PAN_SHARE);
                let fogKey = "";
                if (fogCentre) {
                    spriteView = withinDrawDistance(spriteView, toWorld, fogCentre, camToward);
                    fogKey = `|${Math.round(fogCentre.x / 16)},${Math.round(fogCentre.y / 16)},${Math.round(fogCentre.z / 16)}`;
                }
                spritesDrawnAt = spriteView;
                const spriteKey =
                    `${yaw}|${pitch}|${viewHeightUnits}|${renderer.domElement.width}|${renderer.domElement.height}` +
                    `|${heightsRev}|${st.floor}|${npcSprites.highlightKey}|${playerSprites.highlightKey}` +
                    `|${npcSprites.revision}|${playerSprites.revision}|${groundItems.revision}|${entityLayer.revision}` +
                    `|${entityLayer.hoverKey}|${entityLayer.selectedEntityKey}${fogKey}` +
                    (camera === persp ? `|${eye.x},${eye.y},${eye.z}` : "");
                const placeSprites =
                    spriteKey !== placed.key ||
                    st.entitiesRev !== placed.entitiesRev ||
                    st.groundItems !== placed.groundItems ||
                    Math.abs(e[12] - placed.e12) > SPRITE_PAN_SHARE * 0.8 ||
                    Math.abs(e[13] - placed.e13) > SPRITE_PAN_SHARE * 0.8 ||
                    t - placed.at + 8 >= entityMotionMs(t, spriteView);
                if (placeSprites) {
                    entityLayer.unhurried = capturing;
                    entityLayer.frame(
                        t,
                        toWorld,
                        groundNormalAt,
                        camera,
                        hostW,
                        hostH,
                        viewHeightUnits / 128,
                        spriteView,
                        SPRITE_PAN_SHARE,
                    );
                } else {
                    entityLayer.pan(((e[12] - placed.e12) * hostW) / 2, ((placed.e13 - e[13]) * hostH) / 2);
                    entityLayer.drawPending();
                }
                const {right: screenRight, up: camU} = screenBasis();
                // In perspective a lift along the view's axis would move a sprite on screen, the nearer the more.
                const lift = camera === persp ? 0 : 160 * Math.sin(pitch);
                const pixel = viewHeightUnits / Math.max(1, renderer.domElement.height);
                if (placeSprites) {
                    placed.key = spriteKey;
                    placed.entitiesRev = st.entitiesRev;
                    placed.groundItems = st.groundItems;
                    placed.e12 = e[12];
                    placed.e13 = e[13];
                    placed.e14 = e[14];
                    placed.at = t;
                    npcSprites.frame(
                        t,
                        entityLayer.snapshot(NPC_KINDS, t) as readonly NpcSpriteState[],
                        toWorld,
                        screenRight,
                        camU,
                        yaw,
                        camToward,
                        lift,
                        viewProj,
                        pixel,
                        spriteView,
                    );
                    playerSprites.frame(
                        t,
                        entityLayer.snapshot(PEOPLE_KINDS, t) as readonly PlayerSpriteState[],
                        toWorld,
                        screenRight,
                        camU,
                        yaw,
                        camToward,
                        lift,
                        viewProj,
                        pixel,
                        spriteView,
                    );
                    groundItems.frame(st.groundItems, toWorld, screenRight, camU, camToward, lift, pixel, spriteView);
                }
                spriteDepthShift.value = e[14] - placed.e14;
            }
            if (t - lastStream > 250) {
                lastStream = t;
                pump();
            }
            // The one world-matrix walk a frame: after everything that moves objects, before both renders.
            scene.updateMatrixWorld();
            // Before both renders: the pick's frustum lies inside the camera's, so a culled cell is never under
            // the cursor.
            cullCells(t);
            sceneryAnimating = sceneryInstances.animating;
            consumePick();
            // Resolved at the point the pick was taken, not the latest cursor, so the id and depth match the
            // billboard test.
            if (hoverPendingRead && pickReady) {
                hoverPendingRead = false;
                resolveHover(pickReady.x, pickReady.y);
            }
            if (canvasCursor) {
                const p = kindsFor(st.floor).plane;
                // A floor switch changes what lies under a still cursor and the z the readout prints: spend a pick.
                if (p !== hoverPlane) {
                    hoverPlane = p;
                    hoverWanted = true;
                }
            }
            if (pendingHover) {
                const h = pendingHover;
                pendingHover = null;
                if (h.kind === "canvas") {
                    canvasCursor = {x: h.x, y: h.y};
                    hoverWanted = true;
                } else {
                    canvasCursor = null;
                    hoverWanted = false;
                    if (h.kind === "plate") hoverPlate(h.key);
                    else commitHover(null);
                }
            }
            // While a tool picks tiles the highlight is its cursor, so the pick renders and reads before this
            // frame's render; a frame behind would read as lag.
            if (hoverWanted && canvasCursor && (propsRef.current.pickTool || propsRef.current.walkTool)) {
                hoverWanted = false;
                hoverPendingRead = false;
                if (renderPickAt(canvasCursor.x, canvasCursor.y)) {
                    consumePick();
                    resolveHover(canvasCursor.x, canvasCursor.y);
                }
            }
            if (!presented) {
                // Once every part is in, the scene's programs compile without blocking the page (the driver's
                // parallel compile where it has one), and the view shows on the frame after.
                const ready = st.manifest != null && gateReady(st.floor, t);
                if (ready && compiled === "no") {
                    compiled = "compiling";
                    renderer.compileAsync(scene, camera).then(
                        () => {
                            if (compiled === "compiling") compiled = "yes";
                        },
                        () => {
                            if (compiled === "compiling") compiled = "yes";
                        },
                    );
                }
                if (ready && compiled === "yes") {
                    compiled = "no";
                    presented = true;
                    // A gate that gave up waiting reported progress last: the view is shown now.
                    reportLoading(null);
                    gateFloor = null;
                    gateCellsDone = false;
                    host.style.visibility = "";
                    window.__mapReady ??= performance.now();
                    window.__mapPresented = (window.__mapPresented ?? 0) + 1;
                    window.__mapPresentedAt = performance.now();
                } else {
                    compass.render();
                    if (t - gatedRenderAt < GATED_RENDER_MS) return;
                    gatedRenderAt = t;
                    // A program first used in a render stalls the page until it has linked; started now, it links
                    // on the driver's threads, and the next unseen render finds it done.
                    if (linkNewPrograms()) return;
                }
            }
            drawFrame();
            rendered = true;
            if (bakeWanted && presented) stepBake(t);
            compass.render();
            if (hoverWanted && canvasCursor) {
                hoverWanted = false;
                if (renderPickAt(canvasCursor.x, canvasCursor.y)) hoverPendingRead = true;
            }
        };
        // A frame is stepped only when it would show something the last one did not: on input, a resize, a new render
        // of the component (props, the feed), a camera change, a cell built, a hover or selection lit, while anything
        // loads, eases, follows or flies, when an overlay or animated scenery next changes, and otherwise as often as the
        // fastest motion on screen needs to move under half a pixel between frames. IDLE_STEP_MS bounds how late
        // anything else that changes with time shows (an overhead's or a hit splat's expiry).
        const IDLE_STEP_MS = 200;
        // A sprite's frames swap about this often in a fight or a walk; once it spans a few pixels, they are seen.
        const SPRITE_FRAME_MS = 100;
        const SPRITE_SEEN_PX = 4;
        let steppedAt = -Infinity;
        let steppedProps: unknown = null;
        let steppedRev = -1;
        let steppedObservedRev = -1;
        let steppedZoom = viewHeightUnits;
        // What is lit for hover and selection: set inside a step, after the sprites and rings were placed for it.
        const litKeys = () =>
            `${entityLayer.hoverKey}|${entityLayer.selectedEntityKey}|${npcSprites.highlightKey}|${playerSprites.highlightKey}`;
        let steppedLit = "";
        let steppedSceneRev = -1;
        const stepViewProj = new THREE.Matrix4();
        let input = true;
        const onInput = () => {
            input = true;
        };
        for (const type of [
            "pointerdown",
            "pointermove",
            "pointerup",
            "pointercancel",
            "wheel",
            "keydown",
            "keyup",
            "touchstart",
            "touchmove",
            "touchend",
        ]) {
            window.addEventListener(type, onInput, {capture: true, passive: true, signal: listening.signal});
        }
        // How long something moving `unitsPerMs` engine units a millisecond takes to move half a screen pixel.
        const halfPixelMs = (unitsPerMs: number): number =>
            0.5 / ((hostH / Math.max(1, viewHeightUnits)) * Math.max(1e-9, unitsPerMs));
        // How often the entities `inView` keeps need drawing again for their glides and their sprites' frames.
        const entityMotionMs = (t: number, inView: InView): number => {
            const {gliding, fighting} = entityLayer.motion(t, inView);
            let ms = IDLE_STEP_MS;
            if (gliding) ms = Math.min(ms, halfPixelMs((Math.SQRT2 * 128) / entityLayer.lerpMs));
            if ((gliding || fighting) && (220 * hostH) / Math.max(1, viewHeightUnits) >= SPRITE_SEEN_PX) {
                ms = Math.min(ms, SPRITE_FRAME_MS);
            }
            return ms;
        };
        const stepDue = (t: number): boolean => {
            const st = stateRef.current;
            if (
                input ||
                capturing ||
                !presented ||
                propsRef.current.visible === false ||
                propsRef.current !== steppedProps ||
                st.entitiesRev !== steppedRev ||
                litKeys() !== steppedLit ||
                st.observedRev !== steppedObservedRev ||
                st.wantFloor !== st.floor ||
                gateFloor !== null ||
                cameraMovedAt >= steppedAt ||
                viewHeightUnits !== steppedZoom ||
                cameraEases.size > 0 ||
                freeKeys.size > 0 ||
                flightRef.current != null ||
                projectilesDrawn > 0 ||
                projFlightsRef.current.some((f) => performance.now() - f.start < PROJECTILE_FLIGHT_MS + 200) ||
                overlayDueAt <= t + 8 ||
                entityLayer.overheadsPending ||
                sceneRev !== steppedSceneRev ||
                // Animated scenery swaps its frames on the clock; once a tile spans a few pixels, the swaps are seen.
                (sceneryAnimating &&
                    (128 * hostH) / Math.max(1, viewHeightUnits) >= SPRITE_SEEN_PX &&
                    Math.floor(t / ANIM_STEP_MS) !== Math.floor(steppedAt / ANIM_STEP_MS)) ||
                pendingHover != null ||
                hoverWanted ||
                hoverPendingRead ||
                propsRef.current.followTile != null ||
                followName() != null
            ) {
                return true;
            }
            const since = t - steppedAt;
            if (since >= IDLE_STEP_MS) return true;
            const manifest = stateRef.current.manifest;
            const inView = manifest
                ? viewTest(spriteViewProj(camera, stepViewProj), manifest.botXTiles * 128)
                : () => true;
            // The water's scroll moves a tile per 1280 ms.
            let unitsPerMs = 128 / 1280;
            if (windmillMeshes.size > 0 && sailBlendU.value < 1) {
                unitsPerMs = Math.max(unitsPerMs, (sailRadius * 2 * Math.PI) / WINDMILL_PERIOD_MS);
            }
            const interval = Math.min(entityMotionMs(t, inView), halfPixelMs(unitsPerMs));
            // Within half a frame: a due frame is not put off by the display's own jitter.
            return since + 8 >= interval;
        };
        const loop = (t: number) => {
            raf = requestAnimationFrame(loop);
            if (!stepDue(t)) return;
            input = false;
            steppedAt = t;
            steppedProps = propsRef.current;
            steppedRev = stateRef.current.entitiesRev;
            steppedObservedRev = stateRef.current.observedRev;
            steppedZoom = viewHeightUnits;
            steppedLit = litKeys();
            steppedSceneRev = sceneRev;
            step(t);
        };

        // Records the flyby as PNG frames exactly 1/fps apart on a virtual clock, into a folder the user
        // picks, then restores the real clock. Call it straight from a click: the folder picker needs the
        // user gesture, so nothing awaits before it.
        async function runCapture(size: {w: number; h: number} | null): Promise<void> {
            if (capturing) return;
            capturing = true;
            cancelAnimationFrame(raf);
            let dir: FileSystemDirectoryHandle;
            try {
                dir = await pickCaptureDir();
            } catch (e) {
                console.error("[capture] no output folder — aborting.", e);
                capturing = false;
                raf = requestAnimationFrame(loop);
                return;
            }
            setFree(false);
            captureSize = size;
            resize();
            const canvas = renderer.domElement;
            const clock = new VirtualClock(captureFps);
            flightRef.current = {start: clock.now()};
            setFlying(true);
            requestAnimationFrame(loop);
            // One period, [0, flyTotal): the tour is cyclic, so the frame at flyTotal would repeat frame 0.
            const total = Math.max(1, Math.round(flyTotal * captureFps));
            let frame = 0;
            try {
                for (; frame < total; frame++) {
                    clock.tick();
                    await clock.yieldMacrotask();
                    await writeFrame(dir, frame, await canvasPng(canvas));
                }
            } finally {
                flightRef.current = null;
                setFlying(false);
                clock.uninstall();
                capturing = false;
                captureSize = null;
                // The capture stepped on its own clock: what was stepped and placed then is dated on it.
                steppedAt = -Infinity;
                placed.at = -Infinity;
                resize();
                raf = requestAnimationFrame(loop);
            }
            console.info(
                `[capture] wrote ${frame} frames @ ${captureFps}fps. Encode e.g.:\n` +
                    `  ffmpeg -framerate ${captureFps} -i %06d.png -c:v libwebp ` +
                    "-loop 0 -lossless 0 -q:v 75 -fps_mode passthrough flyby.webp",
            );
        }
        startCaptureRef.current = runCapture;

        // The static world's bake (realm cards): `__w3dBake` shows a view of `w` by `h` px looking at the three-space point
        // `tx`, 0, `tz` from `yaw` and `pitch` (degrees, as the URL names them), `viewUnits` engine units high; waits until
        // every part of it is in and has drawn a few frames; and answers that frame without its sprites, as the canvas
        // shows it (`type`, `quality` as toDataURL takes them): whole as `image`, or with `slice`, as `parts`, its
        // `slice` px squares rows first; and the height of the surface behind each pixel, rows top first, as 16-bit
        // (height + 4096) * 8, 0 where nothing was drawn.
        let bakeWanted: {
            w: number;
            h: number;
            type: string;
            quality: number | undefined;
            slice: number | undefined;
            quiet: number;
            resolve: (shot: {image?: string; parts?: string[]; heights: string; botXTiles: number}) => void;
        } | null = null;
        const bakeDepthTarget = {
            rt: null as THREE.WebGLRenderTarget | null,
            out: null as THREE.WebGLRenderTarget | null,
        };
        const bakeCopy = new THREE.Mesh(
            new THREE.PlaneGeometry(2, 2),
            new THREE.ShaderMaterial({
                uniforms: {depth: {value: null}},
                vertexShader: "varying vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }",
                fragmentShader:
                    "uniform sampler2D depth; varying vec2 vUv; void main() { gl_FragColor = vec4(texture2D(depth, vUv).r, 0.0, 0.0, 1.0); }",
                depthTest: false,
                depthWrite: false,
            }),
        );
        const bakeCopyScene = new THREE.Scene();
        bakeCopyScene.add(bakeCopy);
        const bakeCopyCamera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
        const stepBake = (t: number) => {
            const want = bakeWanted;
            const mf = stateRef.current.manifest;
            if (!want || !mf) return;
            const p = viewProgress(stateRef.current.floor);
            want.quiet = p.done === p.total ? want.quiet + 1 : 0;
            if (want.quiet < 4) return;
            bakeWanted = null;
            const toWorld = lastToWorld ?? ((x: number, z: number) => new THREE.Vector3(x, 0, z));
            const none = new THREE.Vector3();
            const vp = new THREE.Matrix4();
            npcSprites.frame(t, [], toWorld, none, none, yaw, none, 0, vp, 1);
            playerSprites.frame(t, [], toWorld, none, none, yaw, none, 0, vp, 1);
            groundItems.frame([], toWorld, none, none, none, 0, 1);
            scene.updateMatrixWorld();
            drawFrame();
            const {w, h, slice} = want;
            let image: string | undefined;
            let parts: string[] | undefined;
            if (slice) {
                const piece = document.createElement("canvas");
                piece.width = slice;
                piece.height = slice;
                const g = piece.getContext("2d");
                if (!g) throw new Error("no 2D canvas");
                parts = [];
                for (let y = 0; y < h; y += slice) {
                    for (let x = 0; x < w; x += slice) {
                        g.drawImage(renderer.domElement, x, y, slice, slice, 0, 0, slice, slice);
                        parts.push(piece.toDataURL(want.type, want.quality));
                    }
                }
            } else {
                image = renderer.domElement.toDataURL(want.type, want.quality);
            }
            const rt = (bakeDepthTarget.rt ??= new THREE.WebGLRenderTarget(w, h, {
                depthTexture: new THREE.DepthTexture(w, h, THREE.FloatType),
            }));
            const out = (bakeDepthTarget.out ??= new THREE.WebGLRenderTarget(w, h, {type: THREE.FloatType}));
            rt.setSize(w, h);
            out.setSize(w, h);
            renderer.setRenderTarget(rt);
            renderer.render(scene, camera);
            (bakeCopy.material.uniforms.depth as {value: unknown}).value = rt.depthTexture;
            renderer.setRenderTarget(out);
            renderer.render(bakeCopyScene, bakeCopyCamera);
            const raw = new Float32Array(w * h * 4);
            renderer.readRenderTargetPixels(out, 0, 0, w, h, raw);
            renderer.setRenderTarget(null);
            // Rows top first. An orthographic depth is linear from near to far. A pixel's surface lies D toward the
            // camera along f (screenBasis's right and up completed) on the image plane's row V, so its height is
            // D sin(pitch) + V cos(pitch): f and up rise sin(pitch) and cos(pitch).
            const heights = new Uint16Array(w * h);
            const near = camera.near;
            const far = camera.far;
            const sp = Math.sin(pitch);
            const cp = Math.cos(pitch);
            const sy = Math.sin(yaw);
            const cy = Math.cos(yaw);
            const dCentre = target.x * cp * sy + target.y * sp + target.z * cp * cy;
            const vCentre = -target.x * sp * sy + target.y * cp - target.z * sp * cy;
            const unitsPerPx = viewHeightUnits / h;
            for (let y = 0; y < h; y++) {
                const v = vCentre - (y + 0.5 - h / 2) * unitsPerPx;
                for (let x = 0; x < w; x++) {
                    const d = raw[((h - 1 - y) * w + x) * 4];
                    if (d >= 1) continue;
                    const height = (dCentre + DIST - (near + d * (far - near))) * sp + v * cp;
                    heights[y * w + x] = Math.max(1, Math.min(65535, Math.round((height + 4096) * 8)));
                }
            }
            const bytes = new Uint8Array(heights.buffer);
            let bin = "";
            for (let i = 0; i < bytes.length; i += 0x8000) {
                bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
            }
            want.resolve({image, parts, heights: btoa(bin), botXTiles: mf.botXTiles});
        };
        (window as unknown as Record<string, unknown>).__w3dBake = (o: {
            tx: number;
            tz: number;
            viewUnits: number;
            yaw: number;
            pitch: number;
            w: number;
            h: number;
            type?: string;
            quality?: number;
            slice?: number;
        }) =>
            new Promise((resolve) => {
                if (!stateRef.current.manifest) throw new Error("no manifest yet");
                setFree(false);
                captureSize = {w: o.w, h: o.h};
                viewHeightUnits = o.viewUnits;
                yaw = (o.yaw * Math.PI) / 180;
                pitch = (o.pitch * Math.PI) / 180;
                resize();
                target.set(o.tx, 0, o.tz);
                applyCamera();
                bakeWanted = {
                    w: o.w,
                    h: o.h,
                    type: o.type ?? "image/png",
                    quality: o.quality,
                    slice: o.slice,
                    quiet: 0,
                    resolve,
                };
            });
        // Where a sprite stands on the floor shown, as the view places it: tile x0..x1 by z0..z1 (floor-local), x fastest.
        (window as unknown as Record<string, unknown>).__w3dStandHeights = (
            x0: number,
            z0: number,
            x1: number,
            z1: number,
        ) => {
            const out = new Float32Array((x1 - x0 + 1) * (z1 - z0 + 1));
            let i = 0;
            for (let z = z0; z <= z1; z++) for (let x = x0; x <= x1; x++) out[i++] = heightAt(x, z);
            return Array.from(out);
        };

        revealRef.current = () => {
            if (!stateRef.current.manifest) return;
            readLayout();
            adoptShared();
            pendingSnap = true;
            // Shown again only once what is now in view is in; usually it is, and this very frame shows it.
            presented = false;
            // A view kept warm has compiled what it draws in its hidden renders; one never drawn compiles first.
            compiled = rendered ? "yes" : "no";
            host.style.visibility = "hidden";
            step(performance.now());
        };
        zoomByRef.current = (factor: number) => {
            const r = renderer.domElement.getBoundingClientRect();
            const start = performance.now();
            let applied = 1;
            cameraEases.add((now) => {
                const k = Math.min(1, (now - start) / 180);
                const want = Math.pow(factor, k * k * (3 - 2 * k));
                zoomAbout(r.left + r.width / 2, r.top + r.height / 2, want / applied);
                applied = want;
                return k < 1;
            });
        };
        host.style.visibility = "hidden";
        raf = requestAnimationFrame(loop);
        resize();
        applyCamera();

        return () => {
            disposed = true;
            listening.abort();
            cancelLongPress();
            document.removeEventListener("pointerlockchange", onLockChange);
            document.removeEventListener("pointerlockerror", onLockError);
            if (document.pointerLockElement === host) document.exitPointerLock();
            adoptUrlRef.current = null;
            startCaptureRef.current = null;
            for (const key of [...windmillMeshes.keys()]) disposeSceneryCell(key);
            sceneryInstances.dispose();
            for (const key of [...doorMeshes.keys()]) disposeDoorCell(key);
            sightLayer.dispose();
            watchedSight.dispose();
            wildernessLayer.dispose();
            areaRibbon.dispose();
            projectileLayer.dispose();
            overlayHost.dispose();
            for (const pool of [respawnTags, transportChipTag]) pool.dispose();
            for (const g of transportGlows) {
                scene.remove(g);
                g.traverse((m) => {
                    if (m instanceof THREE.Mesh || m instanceof THREE.Line)
                        (m.geometry as THREE.BufferGeometry).dispose();
                });
            }
            transportOutlineMat.dispose();
            entryRibbon.dispose();
            for (const d of gripDivs.values()) d.remove();
            gripDivs.clear();
            npcSprites.dispose(scene);
            playerSprites.dispose();
            groundItems.dispose(scene);
            entityLayer.dispose(scene);
            entityHost.remove();
            if (urlTimer) clearTimeout(urlTimer);
            clearTimeout(pumpTimer);
            for (const t of retryTimers) clearTimeout(t);
            bundles.dispose();
            clearInterval(retry);
            cancelAnimationFrame(raf);
            ro.disconnect();
            clearInterval(watchTimer);
            batches.dispose();
            for (const [, m] of materials) m.dispose();
            texArrayU.value?.dispose();
            groundHeightsTex.dispose();
            pickRT.dispose();
            compass.dispose();
            revealRef.current = null;
            zoomByRef.current = null;
            freeCameraRef.current = null;
            renderer.dispose();
            // The context's GPU memory goes now rather than whenever the canvas is collected.
            renderer.forceContextLoss();
            host.removeChild(renderer.domElement);
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    const startCapture = () => {
        if (flying) return;
        let size: {w: number; h: number} | null;
        try {
            size = parseCaptureSize(captureRes);
        } catch (err) {
            alert(String(err instanceof Error ? err.message : err));
            return;
        }
        void startCaptureRef.current?.(size);
    };
    const toggleSetters = {
        roofs: setRoofs,
        sight: setSight,
        tags: setTags,
        clusters: setClusters,
        components: setComponents,
        below: setBelow,
    };
    const layersPanel =
        ownRail && layersOpen && props.toolbar !== false ? (
            <Panel title="Layers" onClose={() => setLayersOpen(false)} control="layers-panel">
                <ViewSwitches
                    view="world"
                    w3d={all}
                    onW3d={(next) => {
                        for (const k of Object.keys(toggleSetters) as (keyof World3DToggles)[]) {
                            if (next[k] !== all[k]) toggleSetters[k](next[k]);
                        }
                    }}
                    flying={flying}
                    // Recording takes the flyby: its Record button starts it.
                    onFly={captureFps > 0 ? undefined : toggleFly}
                    hideSight={props.hideSight}
                />
                {props.layerSwitches}
            </Panel>
        ) : null;

    const statusShown = status !== "" && !props.onLoading;
    // The Record controls with the status: at the view's corner, or atop its own grid.
    const toolbarBar =
        captureFps > 0 || statusShown ? (
            <div className="w3d-toolbar">
                {captureFps > 0 && (
                    <>
                        {!flying && (
                            <input
                                aria-label="recording resolution"
                                type="text"
                                value={captureRes}
                                onChange={(e) => setCaptureRes(e.target.value)}
                                placeholder={`${window.innerWidth}x${window.innerHeight} (blank = window)`}
                                style={{width: 150, padding: "2px 6px", font: "inherit"}}
                            />
                        )}
                        <button type="button" onClick={startCapture}>
                            {flying ? `● Recording ${captureFps}fps…` : "● Record flyby"}
                        </button>
                    </>
                )}
                {statusShown && <span className="w3d-status">{status}</span>}
            </div>
        ) : null;

    return (
        <div
            ref={setTipRoot}
            style={{position: "relative", width: "100%", height: "100%", isolation: "isolate"}}
            // Over everything the view draws: on Windows the browser's menu comes after the button is released,
            // by when the game's menu is open under the pointer.
            onContextMenu={(e) => e.preventDefault()}
        >
            {/* Its own stacking context: the view's tiers (tags up to 905000, toolbar, compass and rail 1000000,
                the menu 2000000) stay inside it, so whatever the page floats over the view paints above. */}
            <div ref={hostRef} style={{position: "absolute", inset: 0, overflow: "hidden"}} />
            <DataTips root={tipRoot} />
            {!ownRail && toolbarBar}
            {ownRail && (
                <div className="ov ov-grid w3d-rail" data-layout={layout}>
                    {captureFps > 0 ? (
                        <div className="r-center" data-region="center">
                            {toolbarBar}
                        </div>
                    ) : (
                        statusShown && (
                            <div className="r-center" data-region="center">
                                <span className="chip surface w3d-status" role="status">
                                    {status}
                                </span>
                            </div>
                        )
                    )}
                    {layersPanel && layout !== "narrow" && (
                        <div className="r-end" data-region="end">
                            {layersPanel}
                        </div>
                    )}
                    <CameraRail
                        view="world"
                        compassHost={setOwnCompassHost}
                        layersOpen={layersOpen}
                        onLayers={props.toolbar === false ? undefined : () => setLayersOpen((o) => !o)}
                        buttons={
                            <>
                                <FreeCameraButton
                                    on={freeCamera}
                                    onToggle={() => freeCameraRef.current?.(!freeCamera)}
                                />
                                {props.railButtons}
                            </>
                        }
                        floor={floorIndex}
                        onFloor={setFloorIndex}
                        onZoom={canHover ? (f) => zoomByRef.current?.(f) : undefined}
                    />
                    {hover && !props.onHoverText && (
                        <footer className="r-foot foot" data-region="foot">
                            <span className="spacer" />
                            <span className="chip surface mono" data-control="coords">
                                {hover}
                            </span>
                        </footer>
                    )}
                    {layersPanel && layout === "narrow" && (
                        <BottomSheet onClose={() => setLayersOpen(false)}>{layersPanel}</BottomSheet>
                    )}
                </div>
            )}
            {compassSlot ? (
                createPortal(
                    <Tooltip content="North up">
                        <div ref={holdCompass} onClick={clickCompass} className="w3d-compass-hosted" />
                    </Tooltip>,
                    compassSlot,
                )
            ) : hostRail || ownRail ? null : (
                <Tooltip content="North up">
                    <div ref={holdCompass} onClick={clickCompass} className="w3d-compass" />
                </Tooltip>
            )}
            {loading && !props.onLoading && props.visible !== false && (
                <div className="w3d-loading" role="status" aria-label="loading the world">
                    <div
                        className="w3d-loading-bar"
                        style={{width: `${Math.round((100 * loading.done) / loading.total)}%`}}
                    />
                </div>
            )}
            {ctxMenu && (
                <div
                    // A new place mounts it afresh, so the ref runs and clamps it there too.
                    key={`${ctxMenu.x},${ctxMenu.y}`}
                    ref={keepInsideParent}
                    style={{
                        position: "absolute",
                        left: Math.max(0, ctxMenu.x - 4),
                        top: Math.max(0, ctxMenu.y - 8),
                        zIndex: 2000000,
                        ...MENU_STYLE,
                    }}
                    onPointerDown={(e) => e.stopPropagation()}
                >
                    <div style={{color: "#0ff", textShadow: MENU_TEXT_SHADOW}}>Choose option</div>
                    {ctxMenu.entries.map((en, i) => (
                        <div
                            key={i}
                            className="w3d-menu-entry"
                            style={{textShadow: MENU_TEXT_SHADOW}}
                            onMouseEnter={(e) => {
                                const v = e.currentTarget.querySelector<HTMLElement>("[data-verb]");
                                if (v) v.style.color = "#ff0";
                            }}
                            onMouseLeave={(e) => {
                                const v = e.currentTarget.querySelector<HTMLElement>("[data-verb]");
                                if (v) v.style.color = "#fff";
                            }}
                            onClick={() => {
                                en.run?.();
                                setCtxMenu(null);
                            }}
                        >
                            <span data-verb style={{color: "#fff"}}>
                                {en.verb}
                            </span>
                            {en.target && (
                                <span style={{color: en.tcolor ?? "#fff"}}>
                                    {" "}
                                    {en.target}
                                    {en.count != null && en.count > 1 ? ` x ${en.count}` : ""}
                                </span>
                            )}
                            {en.suffix && <span style={{color: en.scolor ?? "#fff"}}>{en.suffix}</span>}
                        </div>
                    ))}
                </div>
            )}
            {hover && !props.onHoverText && !ownRail && (
                <div
                    style={{
                        position: "absolute",
                        bottom: 8,
                        right: 8,
                        background: "rgba(16,16,26,.85)",
                        padding: "4px 10px",
                        borderRadius: 6,
                        fontSize: 13,
                        fontFamily: "monospace",
                        pointerEvents: "none",
                    }}
                >
                    {hover}
                </div>
            )}
        </div>
    );
}

import type {TileBox} from "./search/worldSearch";
import type {SharedCamera} from "./World3DView";

/** The yaw and pitch the map opens at, in degrees: north up, looking down at 45°. */
export const HOME_YAW = 0;
export const HOME_PITCH = 45;
// The room left round the world, as a share of the view.
const FIT_MARGIN = 1.06;

/**
 * The camera that shows all of `box` centred in a view of `width` by `height` pixels, `covered` pixels of whose height
 * the page's bars cover, kept inside a world `worldWidth` tiles across where one is given. The 2D view sees the ground
 * square on, the 3D view at {@link HOME_PITCH} from the south, where a tile's depth takes sin(pitch) of its height.
 */
export function fitCamera(
    box: TileBox,
    view: "map" | "world",
    width: number,
    height: number,
    covered = 0,
    worldWidth = Infinity,
): SharedCamera {
    const across = box.x1 - box.x0 + 1;
    const deep = box.z1 - box.z0 + 1;
    const w = width > 0 ? width : 1600;
    const h = height > 0 ? height : 1000;
    const clear = Math.max(1, h - covered);
    const onScreen = view === "world" ? deep * Math.sin((HOME_PITCH * Math.PI) / 180) : deep;
    // The view's height in tiles: the box's depth in the height the bars leave, its width in the whole width.
    const zoom = Math.max((onScreen * h) / clear, (across * h) / w) * FIT_MARGIN;
    // Where the box reaches the world's edge, the view slides inward rather than show past it, while it can.
    const shownAcross = (zoom * w) / h;
    const centre = (box.x0 + box.x1 + 1) / 2;
    const x = !Number.isFinite(worldWidth)
        ? centre
        : worldWidth > shownAcross
          ? Math.min(worldWidth - shownAcross / 2, Math.max(shownAcross / 2, centre))
          : worldWidth / 2;
    return {x, z: (box.z0 + box.z1 + 1) / 2, zoom, yaw: HOME_YAW, pitch: HOME_PITCH};
}

/**
 * A view whose shorter side is under this many pixels, a phone's either way up, is filled with the world rather than
 * shown all of it: the whole world fitted would leave bars of nothing beside it. A laptop's shorter side is over it, a
 * tablet's far over it.
 */
export const PHONE_SIDE_PX = 600;

/**
 * The camera a map opens on and its compass returns to. On a phone ({@link PHONE_SIDE_PX}), as much of `box` as fills
 * the view below the `top` pixels a bar covers, to the view's foot, with no edge showing past it, centred there on the
 * box; elsewhere {@link fitCamera}'s, `covered` pixels of the height covered.
 */
export function compassCamera(
    box: TileBox,
    view: "map" | "world",
    width: number,
    height: number,
    covered = 0,
    worldWidth = Infinity,
    top = covered,
): SharedCamera {
    const fit = fitCamera(box, view, width, height, covered, worldWidth);
    const w = width > 0 ? width : 1600;
    const h = height > 0 ? height : 1000;
    if (Math.min(w, h) >= PHONE_SIDE_PX) return fit;
    const across = Math.min(box.x1 - box.x0 + 1, Number.isFinite(worldWidth) ? worldWidth : Infinity);
    const deep = box.z1 - box.z0 + 1;
    const clear = Math.max(1, h - top);
    const rise = view === "world" ? Math.sin((HOME_PITCH * Math.PI) / 180) : 1;
    // The fit's larger of the two spans shows a bar beside the box; the smaller fills the view and crops the rest.
    const zoom = Math.min((deep * rise * h) / clear, (across * h) / w);
    // The box's centre sits mid-way down the clear part, half the bar's height below the view's centre.
    const tilesPerPx = zoom / h / rise;
    return {...fit, x: (box.x0 + box.x1 + 1) / 2, z: (box.z0 + box.z1 + 1) / 2 - (top / 2) * tilesPerPx, zoom};
}

/**
 * Where the 3D view aims, at height 0, to show what stands `y` units up at (`x`, `z`) at its centre: where the view's
 * line through it meets that plane, for a camera `pitch` over the ground and at `yaw` round it (radians), which sits
 * towards (sin yaw, cos yaw) of its target. A pitch near flat counts as one whose sine is 0.05, so the aim stays near.
 */
export function groundAim(x: number, y: number, z: number, pitch: number, yaw: number): {x: number; z: number} {
    const ahead = (Math.cos(pitch) * y) / Math.max(0.05, Math.sin(pitch));
    return {x: x - Math.sin(yaw) * ahead, z: z - Math.cos(yaw) * ahead};
}

/**
 * The camera the URL names, as the page writes it, north up at {@link HOME_PITCH} where it names no yaw or pitch; null
 * without x and z, or without a zoom when no `defaultZoom` (tiles) is given.
 */
export function cameraFromUrl(defaultZoom?: number): SharedCamera | null {
    const q = new URLSearchParams(location.search);
    const [x, z, urlZoom, yaw, pitch] = ["x", "z", "zoom", "yaw", "pitch"].map((k) => parseFloat(q.get(k) ?? ""));
    const zoom = urlZoom > 0 ? urlZoom : defaultZoom;
    if (!Number.isFinite(x) || !Number.isFinite(z) || zoom == null || !(zoom > 0)) return null;
    return {
        x,
        z,
        zoom,
        yaw: Number.isFinite(yaw) ? yaw : HOME_YAW,
        pitch: Number.isFinite(pitch) ? pitch : HOME_PITCH,
    };
}

/** Whether two cameras show the same view, to a tenth of a tile and a degree. */
export function sameCamera(a: SharedCamera | null, b: SharedCamera | null): boolean {
    if (!a || !b) return a === b;
    const near = (p: number | undefined, q: number | undefined) => Math.abs((p ?? 0) - (q ?? 0)) < 0.05;
    return near(a.x, b.x) && near(a.z, b.z) && near(a.zoom, b.zoom) && near(a.yaw, b.yaw) && near(a.pitch, b.pitch);
}

/** Writes `cam` into `p` as the URL carries a camera. */
export function writeCamera(p: URLSearchParams, cam: SharedCamera): void {
    p.set("x", cam.x.toFixed(1));
    p.set("z", cam.z.toFixed(1));
    p.set("zoom", cam.zoom.toFixed(1));
    if (cam.yaw != null) p.set("yaw", cam.yaw.toFixed(1));
    if (cam.pitch != null) p.set("pitch", cam.pitch.toFixed(1));
}

/** Drops the camera from `p`. */
export function clearCamera(p: URLSearchParams): void {
    for (const k of ["x", "z", "zoom", "yaw", "pitch"]) p.delete(k);
}

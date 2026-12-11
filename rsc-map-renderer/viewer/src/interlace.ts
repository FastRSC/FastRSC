import type {InView} from "./viewCull";

// The client's game canvas width, in its pixels, and its camera zoom outdoors, by default.
// https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L462
// https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L314
const GAME_WIDTH = 512;
const CAMERA_ZOOM = 750;

/**
 * How deep the interlaced client draws the scene and the sprites in it, in its depth along its line of sight. Only with
 * its "Fog" option on (`C_HIDE_FOG` true, despite its name; off by default) does interlacing move its fog and draw
 * distance at all, 200 units nearer than its 2400 at the default width and zoom: the stock client's numbers.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L5223-L5234
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/Config.java#L42 C_HIDE_FOG
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L9705-L9711 its "Fog" option
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/graphics/three/Scene.java#L2610-L2616 a face drawn if any vertex is nearer
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/graphics/three/Scene.java#L2698 a sprite drawn if it is nearer
 * @see https://gitlab.com/openrsc/rsc-c/-/blob/717c0dc93/src/mudclient.c#L4742-L4752 the stock client's
 */
export const INTERLACE_DRAW_DISTANCE = GAME_WIDTH * 2 + CAMERA_ZOOM * 2 - 324;

/**
 * Where the interlaced client's fog starts, in its depth: each unit further adds one to a vertex's shade. The stock
 * client's 2100 at the default width and zoom.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L5229-L5233
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/graphics/three/Scene.java#L2782-L2783
 */
export const INTERLACE_FOG_START = GAME_WIDTH * 2 + CAMERA_ZOOM * 2 - 424;

/**
 * How far the client's camera stands from what it looks at outdoors, in engine units: its zoom doubled. The point it
 * looks at ({@link clientLookAlong}) has this depth.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L5246
 */
export const CLIENT_EYE_UNITS = CAMERA_ZOOM * 2;

/**
 * How high over the ground under the player the client's camera looks, in engine units.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L5245
 */
export const CLIENT_LOOK_RISE = 180;

/** A point or a direction in three space. */
export interface Vec3 {
    x: number;
    y: number;
    z: number;
}

/**
 * The client's depth of `p`, a point in three space, for a view centred on `target` and looking along `-toward` (a
 * unit vector, from the target toward the camera): {@link CLIENT_EYE_UNITS} at the target, more beyond it.
 */
export function clientDepth(p: Vec3, target: Vec3, toward: Vec3): number {
    return CLIENT_EYE_UNITS - ((p.x - target.x) * toward.x + (p.y - target.y) * toward.y + (p.z - target.z) * toward.z);
}

/**
 * `inView`, narrowed to the tiles whose ground, `at` in three space, lies nearer than the interlaced draw distance:
 * the client draws a sprite only when the point it stands on does.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/graphics/three/Scene.java#L2698
 */
export function withinDrawDistance(
    inView: InView,
    at: (x: number, z: number) => Vec3,
    target: Vec3,
    toward: Vec3,
): InView {
    return (x, z) => inView(x, z) && clientDepth(at(x, z), target, toward) < INTERLACE_DRAW_DISTANCE;
}

/**
 * How far along `toward` from `target` the view's centre line, coming from the camera, first passes
 * {@link CLIENT_LOOK_RISE} over the ground: where the client would be looking, centred on a player standing there.
 * `groundAt` gives the ground's height under a point of three space (x, z), within `reach` of 0. `toward` is a unit
 * vector rising from the target toward the camera.
 */
export function clientLookAlong(
    target: Vec3,
    toward: Vec3,
    groundAt: (x: number, z: number) => number,
    reach = 1500,
): number {
    const rise = Math.max(1e-3, toward.y);
    const over = (t: number) =>
        target.y + t * toward.y - groundAt(target.x + t * toward.x, target.z + t * toward.z) - CLIENT_LOOK_RISE;
    let hi = (reach + CLIENT_LOOK_RISE - target.y) / rise;
    const lo = (-reach + CLIENT_LOOK_RISE - target.y) / rise;
    // Quarter-tile strides across the ground, at most 256 of them, from above the highest ground down.
    const strides = Math.min(256, Math.max(1, Math.ceil(((hi - lo) * Math.hypot(toward.x, toward.z)) / 32)));
    const stride = (hi - lo) / strides;
    for (let i = 1; i <= strides; i++) {
        let below = hi - stride;
        if (over(below) > 0) {
            hi = below;
            continue;
        }
        for (let j = 0; j < 12; j++) {
            const mid = (hi + below) / 2;
            if (over(mid) > 0) hi = mid;
            else below = mid;
        }
        return (hi + below) / 2;
    }
    return lo;
}

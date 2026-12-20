import type * as THREE from "three";

/** Whether anything an entity or item standing on tile (x, z), floor-local, puts on the 3D view could be on screen. */
export type InView = (x: number, z: number) => boolean;

/** Ground heights reach no further than this from y = 0, in engine units. */
const GROUND_REACH = 1500;
/** How far above its tile's ground what stands there reaches: the tallest sprite, lifted toward the camera. */
const STANDING_REACH = 600;
/**
 * How far beyond the canvas's edge a tile's things may still show, as a share of its half-size, and in engine units:
 * enough for the widest sprites' reach sideways, half their width and their shift in a fight.
 */
const EDGE_SHARE = 0.2;
const EDGE_UNITS = 512;

/**
 * The test for `viewProj`, an orthographic camera's projection times its view, over a world `worldWidthUnits` wide
 * that is `viewWidthUnits` by `viewHeightUnits` on screen, widened on every side by `extraShare` of the canvas's
 * half-size. Conservative: true for anything that might show.
 */
export function inViewOf(
    viewProj: THREE.Matrix4,
    worldWidthUnits: number,
    viewWidthUnits: number,
    viewHeightUnits: number,
    extraShare = 0,
): InView {
    const e = viewProj.elements;
    const limitX = 1 + EDGE_SHARE + extraShare + (2 * EDGE_UNITS) / Math.max(1, viewWidthUnits);
    const limitY = 1 + EDGE_SHARE + extraShare + (2 * EDGE_UNITS) / Math.max(1, viewHeightUnits);
    const yLo = -GROUND_REACH;
    const yHi = GROUND_REACH + STANDING_REACH;
    // A height moves a point along the screen by a fixed step a unit, in an orthographic view.
    const dxLo = Math.min(e[4] * yLo, e[4] * yHi);
    const dxHi = Math.max(e[4] * yLo, e[4] * yHi);
    const dyLo = Math.min(e[5] * yLo, e[5] * yHi);
    const dyHi = Math.max(e[5] * yLo, e[5] * yHi);
    return (x, z) => {
        const wx = worldWidthUnits - (x * 128 + 64);
        const wz = z * 128 + 64;
        const sx = e[0] * wx + e[8] * wz + e[12];
        const sy = e[1] * wx + e[9] * wz + e[13];
        return sx + dxHi >= -limitX && sx + dxLo <= limitX && sy + dyHi >= -limitY && sy + dyLo <= limitY;
    };
}

/**
 * {@link inViewOf} for a perspective camera's `viewProj`: what lies wholly behind the eye, past the far plane or more
 * than `reach` engine units ahead of the eye is out, what straddles the eye's plane is in, and the edge's reach in
 * engine units shrinks with distance.
 */
export function inPerspectiveViewOf(
    viewProj: THREE.Matrix4,
    worldWidthUnits: number,
    extraShare = 0,
    reach = Infinity,
): InView {
    const e = viewProj.elements;
    const limit = 1 + EDGE_SHARE + extraShare;
    // A unit sideways or up at depth w spans this much of NDC times 1/w: the view's rows are unit vectors.
    const scaleX = Math.hypot(e[0], e[4], e[8]);
    const scaleY = Math.hypot(e[1], e[5], e[9]);
    const yLo = -GROUND_REACH;
    const yHi = GROUND_REACH + STANDING_REACH;
    return (x, z) => {
        const wx = worldWidthUnits - (x * 128 + 64);
        const wz = z * 128 + 64;
        const bx = e[0] * wx + e[8] * wz + e[12];
        const by = e[1] * wx + e[9] * wz + e[13];
        const bz = e[2] * wx + e[10] * wz + e[14];
        const bw = e[3] * wx + e[11] * wz + e[15];
        const w0 = bw + e[7] * yLo;
        const w1 = bw + e[7] * yHi;
        if (w0 <= 0 && w1 <= 0) return false;
        if (w0 <= 0 || w1 <= 0) return true;
        if (w0 > reach && w1 > reach) return false;
        if (bz + e[6] * yLo > w0 && bz + e[6] * yHi > w1) return false;
        const x0 = (bx + e[4] * yLo) / w0;
        const x1 = (bx + e[4] * yHi) / w1;
        const y0 = (by + e[5] * yLo) / w0;
        const y1 = (by + e[5] * yHi) / w1;
        const padX = (EDGE_UNITS * scaleX) / Math.min(w0, w1);
        const padY = (EDGE_UNITS * scaleY) / Math.min(w0, w1);
        return (
            Math.max(x0, x1) + padX >= -limit &&
            Math.min(x0, x1) - padX <= limit &&
            Math.max(y0, y1) + padY >= -limit &&
            Math.min(y0, y1) - padY <= limit
        );
    };
}

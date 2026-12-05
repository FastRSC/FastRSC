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

// The stock GUI's size (docs/2026-12-09-map-client.md §13.2), and the PC client's F10, F11 and F12 on it
// (Client_Base orsc/mudclient.java:11530-11578, PC_Client orsc/ScaledWindow.java:134-160).

/**
 * The GUI's size: Auto, or device pixels a client pixel per CSS pixel's worth: the picker's 1×, 2×, 3×, and the steps
 * F11 and F12 take, whole from 1 to 6, or by halves from 1 to 4 while the client interpolates.
 */
export type StockScale = "auto" | number;

const SCALE_KEY = "map.stockScale";
const SCALING_KEY = "map.stockScaling";
export const STOCK_SCALES: readonly StockScale[] = ["auto", 1, 2, 3];

/** ScaledWindow.ScalingAlgorithm: whole steps drawn pixel for pixel, or half steps smoothed. */
export type StockScaling = "integer" | "bilinear" | "bicubic";

/** The GUI's size as last chosen on this browser. */
export function readStockScale(): StockScale {
    const v = Number(localStorage.getItem(SCALE_KEY));
    return v >= 1 && v <= 6 && Number.isInteger(v * 2) ? v : "auto";
}

export function writeStockScale(scale: StockScale): void {
    if (scale === "auto") localStorage.removeItem(SCALE_KEY);
    else localStorage.setItem(SCALE_KEY, String(scale));
}

export function readStockScaling(): StockScaling {
    const v = localStorage.getItem(SCALING_KEY);
    return v === "bilinear" || v === "bicubic" ? v : "integer";
}

export function writeStockScaling(scaling: StockScaling): void {
    if (scaling === "integer") localStorage.removeItem(SCALING_KEY);
    else localStorage.setItem(SCALING_KEY, scaling);
}

/**
 * The canvas's CSS image-rendering for a scaling: the client's integer scaling keeps each pixel square; its bilinear
 * and bicubic interpolation are the browser's smoothing, which chooses its own filter.
 */
export function imageRendering(scaling: StockScaling): string {
    if (scaling === "integer") return "pixelated";
    return scaling === "bilinear" ? "auto" : "smooth";
}

/** The client's own screen (mudclient.java's 512 × 334 and its 12-px chat tabs), which Auto keeps whole. */
const CLIENT_WIDTH = 512;
const CLIENT_HEIGHT = 346;

/**
 * Device pixels per client pixel: Auto the largest whole number at which the region still holds the client's whole
 * screen, else 1; a chosen scale that many CSS pixels' worth, whole device pixels where the scale is whole.
 */
export function scaleFor(setting: StockScale, deviceWidth: number, deviceHeight: number, dpr: number): number {
    if (setting !== "auto") return setting * Math.max(1, Math.round(dpr));
    let k = 1;
    while (Math.floor(deviceWidth / (k + 1)) >= CLIENT_WIDTH && Math.floor(deviceHeight / (k + 1)) >= CLIENT_HEIGHT) {
        k++;
    }
    return k;
}

/**
 * The scales F11 and F12 step through (ScaledWindow.java:134-160): up to one past the largest whole one at which the
 * region, in CSS pixels, holds the client's screen; whole to 6 with integer scaling, by halves to 4 otherwise.
 */
export function stockScales(scaling: StockScaling, cssWidth: number, cssHeight: number): number[] {
    let max = 1;
    for (let i = 6; i >= 1; i--) {
        if (CLIENT_WIDTH * i <= cssWidth && CLIENT_HEIGHT * i <= cssHeight) {
            max = i + 1;
            break;
        }
    }
    const out: number[] = [];
    const step = scaling === "integer" ? 1 : 0.5;
    const cap = scaling === "integer" ? 6 : 4;
    for (let i = 1; i <= max && i <= cap; i += step) out.push(i);
    return out;
}

/**
 * changeRenderingScalar (mudclient.java:11538-11558): the next scale up or down the list, staying at its ends; a scale
 * off the list (Auto's, or one the window no longer fits) goes to the list's first.
 */
export function stepStockScale(current: number, up: boolean, scales: readonly number[]): number {
    let i = scales.indexOf(current);
    if (i === -1) return scales[0];
    if (up && i + 1 < scales.length) i++;
    if (!up && i > 0) i--;
    return scales[i];
}

/**
 * cycleScalingType (mudclient.java:11560-11576): integer, bilinear, bicubic and round again, a half scale floored as it
 * goes back to integer.
 */
export function cycleStockScaling(scaling: StockScaling, scale: number): {scaling: StockScaling; scale: number} {
    if (scaling === "integer") return {scaling: "bilinear", scale};
    if (scaling === "bilinear") return {scaling: "bicubic", scale};
    return {scaling: "integer", scale: Math.trunc(scale)};
}

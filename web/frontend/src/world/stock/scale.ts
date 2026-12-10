// The stock GUI's size (docs/2026-12-09-map-client.md §13.2).

/** The GUI's size: Auto, or device pixels a client pixel per CSS pixel's worth (1×, 2×, 3×). */
export type StockScale = "auto" | 1 | 2 | 3;

const SCALE_KEY = "map.stockScale";
export const STOCK_SCALES: readonly StockScale[] = ["auto", 1, 2, 3];

/** The GUI's size as last chosen on this browser. */
export function readStockScale(): StockScale {
    const v = localStorage.getItem(SCALE_KEY);
    return v === "1" || v === "2" || v === "3" ? (Number(v) as 1 | 2 | 3) : "auto";
}

export function writeStockScale(scale: StockScale): void {
    if (scale === "auto") localStorage.removeItem(SCALE_KEY);
    else localStorage.setItem(SCALE_KEY, String(scale));
}

/** The client's own screen (mudclient.java's 512 × 334 and its 12-px chat tabs), which Auto keeps whole. */
const CLIENT_WIDTH = 512;
const CLIENT_HEIGHT = 346;

/**
 * Device pixels per client pixel, a whole number so the fonts stay crisp: Auto the largest at which the region still
 * holds the client's whole screen, else 1; a chosen 1×, 2× or 3× that many CSS pixels' worth.
 */
export function scaleFor(setting: StockScale, deviceWidth: number, deviceHeight: number, dpr: number): number {
    if (setting !== "auto") return setting * Math.max(1, Math.round(dpr));
    let k = 1;
    while (Math.floor(deviceWidth / (k + 1)) >= CLIENT_WIDTH && Math.floor(deviceHeight / (k + 1)) >= CLIENT_HEIGHT) {
        k++;
    }
    return k;
}

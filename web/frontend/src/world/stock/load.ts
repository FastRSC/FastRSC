// The stock GUI's assets as the page loads them: fetched on the first use of the GUI, from the files :stock-ui bakes.
import uiPngUrl from "@stock/ui.png?url";
import uiJsonUrl from "@stock/ui.json?url";
import itemsPngUrl from "@stock/items.png?url";
import itemsJsonUrl from "@stock/items.json?url";
import fontsJsonUrl from "@stock/fonts.json?url";
import defsJsonUrl from "@stock/defs.json?url";
import {assetsOf, spritesOf} from "./assets.ts";
import type {AtlasJson, DefsJson, FontsJson, ItemsJson, StockAssets} from "./assets.ts";

async function pixelsOf(url: string): Promise<Uint8ClampedArray> {
    const blob = await (await fetch(url)).blob();
    const bitmap = await createImageBitmap(blob, {premultiplyAlpha: "none", colorSpaceConversion: "none"});
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const ctx = canvas.getContext("2d");
    if (ctx === null) throw new Error("no 2D context");
    ctx.drawImage(bitmap, 0, 0);
    return ctx.getImageData(0, 0, bitmap.width, bitmap.height).data;
}

async function json<T>(url: string): Promise<T> {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${url} → ${r.status}`);
    return (await r.json()) as T;
}

let loading: Promise<StockAssets> | null = null;

/** The assets, fetched once; a failed fetch is tried again at the next call. */
export function loadStockAssets(): Promise<StockAssets> {
    loading ??= (async () => {
        const [ui, items, fonts, defs, uiPixels, itemPixels] = await Promise.all([
            json<AtlasJson>(uiJsonUrl),
            json<ItemsJson>(itemsJsonUrl),
            json<FontsJson>(fontsJsonUrl),
            json<DefsJson>(defsJsonUrl),
            pixelsOf(uiPngUrl),
            pixelsOf(itemsPngUrl),
        ]);
        return assetsOf(spritesOf(ui, uiPixels), spritesOf(items, itemPixels), items, fonts, defs);
    })().catch((e: unknown) => {
        loading = null;
        throw e;
    });
    return loading;
}

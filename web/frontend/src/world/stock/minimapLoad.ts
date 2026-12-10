// The minimap's floor images as the page loads them: each fetched on the first ask for its floor, from the files
// :stock-ui bakes (Minimap.java).
import minimapJsonUrl from "@stock/minimap.json?url";
import authentic0 from "@stock/minimap-authentic-0.png?url";
import authentic1 from "@stock/minimap-authentic-1.png?url";
import authentic2 from "@stock/minimap-authentic-2.png?url";
import authentic3 from "@stock/minimap-authentic-3.png?url";
import custom0 from "@stock/minimap-custom-0.png?url";
import custom1 from "@stock/minimap-custom-1.png?url";
import custom2 from "@stock/minimap-custom-2.png?url";
import custom3 from "@stock/minimap-custom-3.png?url";
import type {MinimapTerrain} from "./model.ts";
import {coloursOf, type FloorRead, layoutOf, type MinimapJson, minimapTerrain} from "./minimapTerrain.ts";

export type Landscape = "authentic" | "custom";

const FLOORS: Record<Landscape, string[]> = {
    authentic: [authentic0, authentic1, authentic2, authentic3],
    custom: [custom0, custom1, custom2, custom3],
};

let layouts: Promise<MinimapJson> | null = null;

function minimapJson(): Promise<MinimapJson> {
    layouts ??= fetch(minimapJsonUrl)
        .then((r) => {
            if (!r.ok) throw new Error(`${minimapJsonUrl} → ${r.status}`);
            return r.json() as Promise<MinimapJson>;
        })
        .catch((e: unknown) => {
            layouts = null;
            throw e;
        });
    return layouts;
}

/** A floor image's pixels, read a rectangle at a time through a canvas the rectangle's size. */
async function floorRead(url: string): Promise<FloorRead> {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${url} → ${r.status}`);
    const bitmap = await createImageBitmap(await r.blob(), {premultiplyAlpha: "none", colorSpaceConversion: "none"});
    const canvas = new OffscreenCanvas(1, 1);
    const ctx = canvas.getContext("2d", {willReadFrequently: true});
    if (ctx === null) throw new Error("no 2D context");
    return (x, y, w, h) => {
        canvas.width = w;
        canvas.height = h;
        ctx.drawImage(bitmap, x, y, w, h, 0, 0, w, h);
        return coloursOf(ctx.getImageData(0, 0, w, h).data);
    };
}

/**
 * The landscape's terrain, null until its layout is in; each floor's image is fetched on the first ask for it, and
 * `loaded` told when it is in, for a redraw. A failed fetch is tried again at the next ask.
 */
export async function loadMinimapTerrain(landscape: Landscape, loaded: () => void): Promise<MinimapTerrain> {
    const layout = layoutOf(await minimapJson(), landscape);
    const ready = new Map<number, FloorRead>();
    const asked = new Set<number>();
    return minimapTerrain(layout, (plane) => {
        const hit = ready.get(plane);
        if (hit) return hit;
        const url = FLOORS[landscape].at(plane);
        if (plane < 0 || url === undefined || asked.has(plane)) return null;
        asked.add(plane);
        floorRead(url).then(
            (read) => {
                ready.set(plane, read);
                loaded();
            },
            (e: unknown) => {
                asked.delete(plane);
                console.warn("minimap terrain", e);
            },
        );
        return null;
    });
}

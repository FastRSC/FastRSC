import {asset, onAssetsChange, versioned} from "./api";
import {getItemAtlas} from "./ItemIcon";
import npcPortraits from "./npc-portraits.json";
import {classOfSlot, cropIndex, loadPlayerLayerAtlas, palClamp} from "./playerLayerAtlas";

/** What an inspector's portrait shows: an NPC, a player (`bust`: its head and head gear), an item or a scenery object. */
export type PortraitSource =
    | {kind: "npc"; id: number}
    | {kind: "player"; appearance: string; bust: boolean}
    | {kind: "item"; id: number}
    | {kind: "object"; id: number; dir: number};

/** A sprite's pixels cropped to what is opaque in them. */
export interface PortraitImage {
    canvas: HTMLCanvasElement;
    w: number;
    h: number;
}

// The facing of a mob turned toward the viewer, as the sprite orders number them: 0, the client's south.
const FACING_VIEWER = 0;
const SLOTS = 12;
// Appearance slots a bust leaves out: what is held (the off and main hands), whose reach is no part of the upper body.
const HELD_SLOTS = new Set([3, 4]);
// The body's slot: a bust ends this share of the way down its frame, about mid-chest, whatever is worn on it.
const BODY_SLOT = 1;
const BUST_OF_BODY = 0.5;

const images = new Map<string, Promise<HTMLImageElement | null>>();
const jsons = new Map<string, Promise<unknown>>();
const portraits = new Map<string, Promise<PortraitImage | null>>();
onAssetsChange(() => {
    images.clear();
    jsons.clear();
    portraits.clear();
});

function image(url: string): Promise<HTMLImageElement | null> {
    let p = images.get(url);
    if (!p) {
        p = new Promise((resolve) => {
            const img = new Image();
            img.onload = () => resolve(img);
            img.onerror = () => resolve(null);
            img.src = url;
        });
        images.set(url, p);
    }
    return p;
}

function json<T>(path: string): Promise<T | null> {
    let p = jsons.get(path);
    if (!p) {
        p = versioned(path)
            .then((u) => fetch(u))
            .then((r) => (r.ok ? (r.json() as Promise<unknown>) : null))
            .catch(() => null);
        jsons.set(path, p);
    }
    return p as Promise<T | null>;
}

function canvasOf(w: number, h: number): HTMLCanvasElement {
    const c = document.createElement("canvas");
    c.width = Math.max(1, w);
    c.height = Math.max(1, h);
    return c;
}

// A canvas whose pixels are read back is kept in memory: read from the GPU, each read costs milliseconds.
const READ_BACK: CanvasRenderingContext2DSettings = {willReadFrequently: true};

/** `c`'s pixels cut to their opaque bounds; null when none is opaque. */
function cropped(c: HTMLCanvasElement): PortraitImage | null {
    const g = c.getContext("2d", READ_BACK);
    if (!g) return null;
    const {data, width, height} = g.getImageData(0, 0, c.width, c.height);
    let x0 = width,
        y0 = height,
        x1 = -1,
        y1 = -1;
    for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
            if (data[(y * width + x) * 4 + 3] > 8) {
                if (x < x0) x0 = x;
                if (x > x1) x1 = x;
                if (y < y0) y0 = y;
                if (y > y1) y1 = y;
            }
        }
    }
    if (x1 < 0) return null;
    const w = x1 - x0 + 1;
    const h = y1 - y0 + 1;
    const out = canvasOf(w, h);
    out.getContext("2d")?.drawImage(c, x0, y0, w, h, 0, 0, w, h);
    return {canvas: out, w, h};
}

/** A rectangle of an atlas image as its own cropped image. */
function region(img: HTMLImageElement, x: number, y: number, w: number, h: number): PortraitImage | null {
    if (w <= 0 || h <= 0) return null;
    const c = canvasOf(w, h);
    c.getContext("2d", READ_BACK)?.drawImage(img, x, y, w, h, 0, 0, w, h);
    return cropped(c);
}

interface NpcAtlasJson {
    baked: number;
    frames: {id: number; o: number; f: number; x: number; y: number; w: number; h: number}[];
}

/**
 * Which atlas frame each NPC's portrait shows: its order `o` (0 to 7 the facings, 0 toward the viewer; 8 and 9 the
 * combat stances) and frame `f`, and its crop, the whole figure or a bust. An NPC without a row has no portrait.
 */
const NPC_PORTRAITS = new Map(npcPortraits.map((r) => [r.id, r]));

async function npcPortrait(id: number): Promise<PortraitImage | null> {
    const row = NPC_PORTRAITS.get(id);
    if (!row) return null;
    const idx = await json<NpcAtlasJson>("/api/world3d/npc-atlas.json");
    const f = idx?.frames.find((m) => m.id === id && m.o === row.o && m.f === row.f);
    if (!idx || !f) return null;
    const img = await image(asset(`/api/world3d/npc-atlas.png?v=${idx.baked}`));
    if (!img) return null;
    const whole = region(img, f.x, f.y, f.w, f.h);
    return whole && row.crop === "bust" ? top(whole, Math.round(whole.h * BUST)) : whole;
}

// A bust is the top of a figure this share of its height: its head and shoulders, whatever it wears.
const BUST = 0.52;

/** The top `h` rows of `img`, cropped again to what is opaque in them. */
function top(img: PortraitImage, h: number): PortraitImage | null {
    const c = canvasOf(img.w, Math.min(h, img.h));
    c.getContext("2d", READ_BACK)?.drawImage(img.canvas, 0, 0);
    return cropped(c);
}

async function itemPortrait(id: number): Promise<PortraitImage | null> {
    const atlas = await getItemAtlas();
    const f = atlas?.frames.get(id);
    if (!atlas || !f) return null;
    const img = await image(asset(`/api/world3d/item-atlas.png?v=${atlas.baked}`));
    if (img) itemSheet = {frames: atlas.frames, img};
    return img ? region(img, f.x, f.y, f.w, f.h) : null;
}

// The item atlas once one item's sprite has been cut from it: every other item's is cut at once, in the same frame.
let itemSheet: {frames: Map<number, {x: number; y: number; w: number; h: number}>; img: HTMLImageElement} | null = null;
onAssetsChange(() => {
    itemSheet = null;
});

interface ObjectPreviewsJson {
    entries: {id: number; x: number; y: number; w: number; h: number}[];
}

/** The bake's preview of object `id`, drawn from the view its table names; null for an object without one. */
async function objectPortrait(id: number): Promise<PortraitImage | null> {
    const idx = await json<ObjectPreviewsJson>("/api/world3d/object-previews.json");
    const e = idx?.entries.find((m) => m.id === id);
    if (!e) return null;
    const img = await image(await versioned("/api/world3d/object-previews.png"));
    return img ? region(img, e.x, e.y, e.w, e.h) : null;
}

// The player layer atlas's pixels, read once: its alpha byte is a tag, so it is read back as it was written.
let layerPixels: Promise<ImageData | null> | null = null;
onAssetsChange(() => {
    layerPixels = null;
});

function pixelsOf(atlas: Awaited<ReturnType<typeof loadPlayerLayerAtlas>>): Promise<ImageData | null> {
    layerPixels ??= Promise.resolve().then(() => {
        const bmp = atlas.tex.image as ImageBitmap | HTMLImageElement | undefined;
        if (!bmp) return null;
        const c = canvasOf(atlas.atlasW, atlas.atlasH);
        const g = c.getContext("2d", READ_BACK);
        if (!g) return null;
        g.drawImage(bmp, 0, 0);
        return g.getImageData(0, 0, c.width, c.height);
    });
    return layerPixels;
}

/**
 * Fetches and reads what players' portraits are drawn from, when the browser is next idle, so the first card opened on
 * a player spends none of its time on it.
 */
export function preloadPlayerPortraits(): void {
    const go = () => void loadPlayerLayerAtlas().then(pixelsOf, () => null);
    if (typeof requestIdleCallback === "function") requestIdleCallback(go, {timeout: 2000});
    else setTimeout(go, 0);
}

/**
 * A player drawn as the client draws one standing toward the viewer, its layers recoloured from the appearance's
 * palettes as the 3D view's shader does; `bust` keeps the upper body, from the top of whatever is on its head down to
 * mid-chest (by the body layer's own frame), so what is worn at the neck and on the chest shows too.
 */
async function playerPortrait(appearance: string, bust: boolean): Promise<PortraitImage | null> {
    const atlas = await loadPlayerLayerAtlas().catch(() => null);
    if (!atlas) return null;
    const src = await pixelsOf(atlas);
    if (!src) return null;
    const [sprites = "", colours = ""] = appearance.split("|");
    const layers = sprites.split(",").map((n) => parseInt(n, 10) || 0);
    const cs = colours.split(",").map((n) => parseInt(n, 10) || 0);
    const rgb = (c: number) => [(c >> 16) & 255, (c >> 8) & 255, c & 255];
    const hair = rgb(atlas.palettes.hair[palClamp(atlas.palettes.hair, cs[0] ?? 0)]);
    const top = rgb(atlas.palettes.clothing[palClamp(atlas.palettes.clothing, cs[1] ?? 0)]);
    const bottom = rgb(atlas.palettes.clothing[palClamp(atlas.palettes.clothing, cs[2] ?? 0)]);
    const skin = rgb(atlas.palettes.skin[palClamp(atlas.palettes.skin, cs[3] ?? 0)]);
    const anchorX = atlas.originX + (atlas.width1 >> 1);
    const anchorY = atlas.originY + atlas.height;
    const W = anchorX * 2 + 64;
    const H = anchorY + 32;
    const out = new ImageData(W, H);
    // Where a bust ends: mid-way down the body's frame; with no body drawn, the whole figure.
    let cutY = H;
    if (bust) {
        const bodyAnim = (layers[BODY_SLOT] ?? 0) - 1;
        const at =
            bodyAnim >= 0 && bodyAnim <= atlas.maxAnim
                ? cropIndex(bodyAnim, classOfSlot(BODY_SLOT), FACING_VIEWER, 0)
                : -1;
        if (at >= 0 && atlas.crops[at] >= 0) {
            cutY = Math.round(atlas.crops[at + 5] + 16 + atlas.crops[at + 3] * BUST_OF_BODY);
        }
    }
    for (const slot of atlas.layerOrder[FACING_VIEWER]) {
        if (slot >= SLOTS || (bust && HELD_SLOTS.has(slot))) continue;
        const animId = (layers[slot] ?? 0) - 1;
        if (animId < 0 || animId > atlas.maxAnim) continue;
        const at = cropIndex(animId, classOfSlot(slot), FACING_VIEWER, 0);
        const ax = atlas.crops[at];
        if (ax < 0) continue;
        const ay = atlas.crops[at + 1],
            w = atlas.crops[at + 2],
            h = atlas.crops[at + 3],
            dx = atlas.crops[at + 4],
            dy = atlas.crops[at + 5];
        for (let y = 0; y < h; y++) {
            for (let x = 0; x < w; x++) {
                const si = ((ay + y) * src.width + ax + x) * 4;
                const tag = src.data[si + 3];
                if (tag === 0) continue;
                const shade = src.data[si] / 255;
                let r: number, g: number, b: number;
                if (tag === 255 || tag < 251) {
                    r = src.data[si];
                    g = src.data[si + 1];
                    b = src.data[si + 2];
                } else if (tag === 251) {
                    r = (skin[0] * 255) / 256;
                    g = skin[1] * shade;
                    b = skin[2] * shade;
                } else {
                    const p = tag === 254 ? hair : tag === 253 ? top : bottom;
                    r = p[0] * shade;
                    g = p[1] * shade;
                    b = p[2] * shade;
                }
                const ox = dx + x + 32,
                    oy = dy + y + 16;
                if (ox < 0 || oy < 0 || ox >= W || oy >= cutY) continue;
                const di = (oy * W + ox) * 4;
                out.data[di] = r;
                out.data[di + 1] = g;
                out.data[di + 2] = b;
                out.data[di + 3] = 255;
            }
        }
    }
    const c = canvasOf(W, H);
    c.getContext("2d", READ_BACK)?.putImageData(out, 0, 0);
    return cropped(c);
}

/** The source's sprite cropped to its opaque pixels; null when it has none. Cached per source and bake. */
export function portrait(source: PortraitSource): Promise<PortraitImage | null> {
    const key = JSON.stringify(source);
    let p = portraits.get(key);
    if (!p) {
        p = (
            source.kind === "npc"
                ? npcPortrait(source.id)
                : source.kind === "item"
                  ? itemPortrait(source.id)
                  : source.kind === "object"
                    ? objectPortrait(source.id)
                    : playerPortrait(source.appearance, source.bust)
        )
            .catch(() => null)
            .then((img) => {
                // Kept only while the promise is the cache's, so a change of assets drops it with the promise.
                if (portraits.get(key) === p) ready.set(key, img);
                return img;
            });
        portraits.set(key, p);
    }
    return p;
}

// Portraits already made, by their source's key: read at once, so a view shows a cached one in its first frame.
const ready = new Map<string, PortraitImage | null>();
onAssetsChange(() => {
    ready.clear();
});

/** The source's portrait if it is made already: an image, null for none, or undefined while it is not made. */
export function portraitNow(source: PortraitSource): PortraitImage | null | undefined {
    const key = JSON.stringify(source);
    const made = ready.get(key);
    if (made !== undefined || source.kind !== "item" || !itemSheet) return made;
    // An item newly worn: cut from the atlas already in hand, so its slot is never a frame empty.
    const f = itemSheet.frames.get(source.id);
    const img = f ? region(itemSheet.img, f.x, f.y, f.w, f.h) : null;
    ready.set(key, img);
    portraits.set(key, Promise.resolve(img));
    return img;
}

/**
 * Draws `img` into `canvas`, a `box` CSS pixels square at `dpr`, centred and keeping its aspect: scaled up by a whole
 * number, nearest neighbour, while that fills most of the box; else to fit, from the next whole number down smoothly,
 * as it is when it is larger than the box. `headroom`, a share of the box, is kept clear above it, as a portrait
 * leaves space over the head: a figure as tall as the box goes down by it, its foot cut off, and one shorter is
 * centred no higher than that.
 */
export function drawPortrait(
    canvas: HTMLCanvasElement,
    img: PortraitImage,
    box: number,
    dpr: number,
    headroom = 0,
): void {
    const px = Math.round(box * dpr);
    canvas.width = px;
    canvas.height = px;
    const g = canvas.getContext("2d");
    if (!g) return;
    g.clearRect(0, 0, px, px);
    const fit = Math.min(px / img.w, px / img.h);
    const crisp = Math.floor(fit) >= Math.max(1, fit * CRISP);
    const s = crisp ? Math.floor(fit) : fit;
    let src = img.canvas;
    if (!crisp && fit > 1) {
        const k = Math.ceil(fit);
        src = canvasOf(img.w * k, img.h * k);
        const sg = src.getContext("2d");
        if (sg) {
            sg.imageSmoothingEnabled = false;
            sg.drawImage(img.canvas, 0, 0, img.w, img.h, 0, 0, src.width, src.height);
        }
    }
    g.imageSmoothingEnabled = !crisp;
    g.imageSmoothingQuality = "high";
    const w = Math.round(img.w * s);
    const h = Math.round(img.h * s);
    const top = Math.max(Math.floor((px - h) / 2), Math.round(px * headroom));
    g.drawImage(src, 0, 0, src.width, src.height, Math.floor((px - w) / 2), top, w, h);
}

// The least share of the box a whole-number scale may fill before a portrait is scaled to fit instead.
const CRISP = 0.85;

// A headless check draws portraits of sources of its own choosing.
window.__mapPortrait = async (source: PortraitSource, box = 64) => {
    const img = await portrait(source);
    if (!img) return null;
    const c = canvasOf(1, 1);
    drawPortrait(c, img, box, 2);
    return c.toDataURL();
};

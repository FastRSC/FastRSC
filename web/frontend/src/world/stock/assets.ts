// The stock GUI's assets, baked from the client's cache (:stock-ui, docs/2026-12-09-map-client.md §13.3).
import type {Sprite} from "./surface.ts";

/** A sprite's box in its atlas: x, y, width, height, requiresShift, xShift, yShift, box width, box height. */
export type AtlasBox = [number, number, number, number, number, number, number, number, number];

export interface AtlasJson {
    width: number;
    height: number;
    sprites: Record<string, AtlasBox>;
}

export interface ItemsJson extends AtlasJson {
    note: string;
    certificate: string;
    /** By item id: its sprite's location, picture mask and blue mask. */
    items: ([string, number, number] | null)[];
}

export interface SpellDef {
    name: string;
    description: string;
    level: number;
    type: number;
    /** Each rune's item id and count. */
    runes: [number, number][];
}

export interface PrayerDef {
    name: string;
    description: string;
    level: number;
    drain: number;
}

export interface DefsJson {
    spells: SpellDef[];
    /** The spells as a client with the equipment tab names them. */
    spellsEquipmentTab: SpellDef[];
    prayers: PrayerDef[];
    /** By item id: its description. */
    itemDescriptions: string[];
    /** By item id: ItemDef.hasNoteType, whether a noted one is its note (ItemDef.java:153-155). */
    itemNoteTypes: boolean[];
}

export interface FontsJson {
    fonts: {name: string; data: string}[];
}

/** An item as the client draws it: its sprite and masks. */
export interface ItemArt {
    sprite: Sprite;
    mask: number;
    blueMask: number;
}

export interface StockAssets {
    gui(location: string): Sprite;
    /** An item's art, or null for an id the client has none for. */
    item(id: number): ItemArt | null;
    /**
     * An item's description, "" for none: a noted slot's that of its note or certificate, where it has one
     * (getItemDef of the slot's negative id, EntityHandler.java:63-74 and :83-95, ItemDef.asNote, ItemDef.java:87-99).
     */
    description(id: number, noted: boolean, certAsNotes: boolean): string;
    note: ItemArt;
    certificate: ItemArt;
    fonts: Int8Array[];
    defs: DefsJson;
}

/** The sprites of an atlas, from its pixels as RGBA: a transparent pixel is the client's 0. */
export function spritesOf(json: AtlasJson, rgba: Uint8ClampedArray): Map<string, Sprite> {
    const out = new Map<string, Sprite>();
    for (const [location, [x, y, w, h, shift, xs, ys, bw, bh]] of Object.entries(json.sprites)) {
        const pixels = new Int32Array(w * h);
        for (let row = 0; row < h; row++) {
            for (let col = 0; col < w; col++) {
                const o = ((y + row) * json.width + x + col) * 4;
                pixels[row * w + col] =
                    rgba[o + 3] === 0 ? 0 : 0xff000000 | (rgba[o] << 16) | (rgba[o + 1] << 8) | rgba[o + 2];
            }
        }
        out.set(location, {
            width: w,
            height: h,
            requiresShift: shift === 1,
            xShift: xs,
            yShift: ys,
            boxWidth: bw,
            boxHeight: bh,
            pixels,
        });
    }
    return out;
}

/** A font's bytes, signed as the client reads them. */
/** EntityHandler.crowns (com/openrsc/client/entityhandling/EntityHandler.java:506-510): the five a line can name. */
export function crownsOf(a: StockAssets): Sprite[] {
    return [0, 1, 2, 3, 4].map((i) => a.gui(`crowns:${i}`));
}

export function fontOf(base64: string): Int8Array {
    const bin = atob(base64);
    const out = new Int8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
}

/** The assets from their parts, as the page or a test holds them. */
export function assetsOf(
    ui: Map<string, Sprite>,
    itemSprites: Map<string, Sprite>,
    items: ItemsJson,
    fonts: FontsJson,
    defs: DefsJson,
): StockAssets {
    const art = (location: string, mask: number, blueMask: number): ItemArt => {
        const sprite = itemSprites.get(location);
        if (sprite === undefined) throw new Error(`the item atlas has no ${location}`);
        return {sprite, mask, blueMask};
    };
    const byId = items.items.map((e) => (e === null ? null : art(e[0], e[1], e[2])));
    return {
        gui(location) {
            const s = ui.get(location);
            if (s === undefined) throw new Error(`the GUI atlas has no ${location}`);
            return s;
        },
        item: (id) => byId[id] ?? null,
        description: (id, noted, certAsNotes) => {
            if (!noted || !defs.itemNoteTypes[id]) return defs.itemDescriptions[id] ?? "";
            return certAsNotes
                ? "Swap this note at any bank for the equivalent item."
                : "Each certificate exchangable at any bank for the equivalent item";
        },
        note: art(items.note, 0, 0),
        certificate: art(items.certificate, 0, 0),
        fonts: fonts.fonts.map((f) => fontOf(f.data)),
        defs,
    };
}

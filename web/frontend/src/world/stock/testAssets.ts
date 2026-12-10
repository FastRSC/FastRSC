// The baked assets (target/stock) read in node, for the tests: the PNGs the bake writes decoded by hand (8-bit RGB or
// RGBA, not interlaced, as ImageIO writes them).
import {readFileSync} from "node:fs";
import {inflateSync} from "node:zlib";
import {assetsOf, spritesOf, type AtlasJson, type DefsJson, type FontsJson, type ItemsJson} from "./assets.ts";
import type {StockAssets} from "./assets.ts";

export const STOCK_DIR = new URL("../../../target/stock/", import.meta.url);

export interface Png {
    width: number;
    height: number;
    rgba: Uint8ClampedArray;
}

export function readPng(file: URL): Png {
    const buf = readFileSync(file);
    let width = 0;
    let height = 0;
    let channels = 0;
    const data: Buffer[] = [];
    for (let o = 8; o < buf.length;) {
        const len = buf.readUInt32BE(o);
        const type = buf.toString("latin1", o + 4, o + 8);
        const body = buf.subarray(o + 8, o + 8 + len);
        if (type === "IHDR") {
            width = body.readUInt32BE(0);
            height = body.readUInt32BE(4);
            if (body[8] !== 8 || body[12] !== 0) throw new Error(`${file.pathname}: not 8-bit, not interlaced`);
            channels = {2: 3, 6: 4}[body[9]] ?? 0;
            if (channels === 0) throw new Error(`${file.pathname}: colour type ${body[9]}`);
        } else if (type === "IDAT") {
            data.push(body);
        }
        o += 12 + len;
    }
    const raw = inflateSync(Buffer.concat(data));
    const stride = width * channels;
    const rows = new Uint8Array(height * stride);
    for (let y = 0; y < height; y++) {
        const filter = raw[y * (stride + 1)];
        const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
        for (let x = 0; x < stride; x++) {
            const a = x >= channels ? rows[y * stride + x - channels] : 0;
            const b = y > 0 ? rows[(y - 1) * stride + x] : 0;
            const c = x >= channels && y > 0 ? rows[(y - 1) * stride + x - channels] : 0;
            let v = line[x];
            if (filter === 1) v += a;
            else if (filter === 2) v += b;
            else if (filter === 3) v += (a + b) >> 1;
            else if (filter === 4) {
                const p = a + b - c;
                const pa = Math.abs(p - a);
                const pb = Math.abs(p - b);
                const pc = Math.abs(p - c);
                v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
            }
            rows[y * stride + x] = v & 255;
        }
    }
    const rgba = new Uint8ClampedArray(width * height * 4);
    for (let i = 0; i < width * height; i++) {
        rgba[i * 4] = rows[i * channels];
        rgba[i * 4 + 1] = rows[i * channels + 1];
        rgba[i * 4 + 2] = rows[i * channels + 2];
        rgba[i * 4 + 3] = channels === 4 ? rows[i * channels + 3] : 255;
    }
    return {width, height, rgba};
}

function json(name: string): unknown {
    return JSON.parse(readFileSync(new URL(name, STOCK_DIR), "utf8"));
}

let loaded: StockAssets | null = null;

/** The baked assets, as the page's loader (load.ts) makes them. */
export function stockAssets(): StockAssets {
    if (loaded) return loaded;
    const ui = json("ui.json") as AtlasJson;
    const items = json("items.json") as ItemsJson;
    loaded = assetsOf(
        spritesOf(ui, readPng(new URL("ui.png", STOCK_DIR)).rgba),
        spritesOf(items, readPng(new URL("items.png", STOCK_DIR)).rgba),
        items,
        json("fonts.json") as FontsJson,
        json("defs.json") as DefsJson,
    );
    return loaded;
}

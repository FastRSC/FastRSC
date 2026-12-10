// The minimap's terrain (docs/2026-12-09-map-client.md §13.4), from the 2D map's floor image, which the page already
// loads for the realm: `/api/map/floor/<n>[.public].png` (live-map-web's terrainPngUrl), rsc-map-renderer's
// TerrainRenderer at 3 px a tile, undimmed, x mirrored (TerrainRenderer.java:56-58), each tile one solid colour.
//
// The client colours a minimap tile (World.java:294-300) with resourceToColor (Scene.java:393-407) halved. A ground
// colour reaches it through colorToResource's 5 bits a channel (GenUtil.java:36-41, World.java:63-77), so the floor
// image's ground and packed overlay colours give the client's exactly: `(p & 0xF8F8F8) >> 1`. What the image cannot give:
// - a textured overlay (water, planks, lava) is TerrainRenderer's flat ToonScape colour, where the client takes the
//   texture's first texel (Scene.java:401, :2510);
// - each tile is whole, where the client splits a tile on its diagonal by its neighbours' decorations
//   (World.java:585-630) and widens a bridge's deck onto its neighbours (World.java:706-812);
// - walls, which the client draws in 0x606060 (World.java:826-887), are left out: the map's wall images are the
//   server's collision set at 6 px a tile, not the landscape's walls;
// - on floors 1 and 2 the client's ground is transparent, drawn black (World.java:561-565): here any pixel of a ground
//   colour (TerrainRenderer.java:136-151) is, and an overlay of the same colour with it.
import type {MinimapTerrain} from "./model.ts";

/** A floor image as RGBA: `worldWidth` × 3 px wide, `floorHeight` × 3 px tall. */
export interface FloorImage {
    width: number;
    height: number;
    rgba: Uint8ClampedArray;
}

const PX_PER_TILE = 3;

/** TerrainRenderer.buildBiomePalette (:136-151), the client's ground ramps (World.java:63-77) at 8 bits a channel. */
const GROUND: ReadonlySet<number> = (() => {
    const p = new Set<number>();
    const rgb = (r: number, g: number, b: number) => (r << 16) | (g << 8) | b;
    for (let i = 0; i < 64; i++) {
        p.add(rgb(255 - i * 4, 255 - Math.trunc(i * 1.75), 255 - i * 4));
        p.add(rgb(i * 3, 144, 0));
        p.add(rgb(192 - Math.trunc(i * 1.5), 144 - Math.trunc(i * 1.5), 0));
        p.add(rgb(96 - Math.trunc(i * 1.5), Math.trunc(i * 1.5) + 48, 0));
    }
    return p;
})();

/**
 * Each tile's minimap colour on `floor`, by `zLocal * worldWidth + x`: 0 (black) for a tile the image leaves empty, and
 * for ground on floors 1 and 2.
 */
export function tileColours(img: FloorImage, floor: number, worldWidth: number, floorHeight: number): Int32Array {
    const out = new Int32Array(worldWidth * floorHeight);
    const transparentGround = floor === 1 || floor === 2;
    for (let z = 0; z < floorHeight; z++) {
        const py = z * PX_PER_TILE + 1;
        if (py >= img.height) break;
        for (let x = 0; x < worldWidth; x++) {
            const px = (worldWidth - 1 - x) * PX_PER_TILE + 1;
            if (px >= img.width) continue;
            const o = (py * img.width + px) * 4;
            if (img.rgba[o + 3] === 0) continue;
            const p = (img.rgba[o] << 16) | (img.rgba[o + 1] << 8) | img.rgba[o + 2];
            if (transparentGround && GROUND.has(p)) continue;
            out[z * worldWidth + x] = (p & 0xf8f8f8) >> 1;
        }
    }
    return out;
}

/**
 * The minimap's terrain from each floor's tile colours (tileColours), null until a floor's are loaded. The sprite is laid
 * out as the client's minimapSprite (copyPixelDataToSurface, GraphicsController.java:1137-1146, reads its surface
 * column by column): a row runs along z and the rows go along x, the tile `x`, `z` in rows and columns `(n >> 1) - 1`
 * to `(n >> 1) + 1`. A tile off the floor is black. The last sprites made are kept.
 */
export function minimapTerrain(
    tiles: (floor: number) => Int32Array | null,
    worldWidth: number,
    floorHeight: number,
): MinimapTerrain {
    const kept = new Map<string, Int32Array>();
    return (x, z, width, height) => {
        const floor = Math.floor(z / floorHeight);
        const key = `${x},${z},${width},${height}`;
        const hit = kept.get(key);
        if (hit) return hit;
        const colours = tiles(floor);
        if (colours === null) return null;
        const out = new Int32Array(width * height);
        const zLocal = z - floor * floorHeight;
        const rowOrigin = (height >> 1) - 1;
        const colOrigin = (width >> 1) - 1;
        for (let r = 0; r < height; r++) {
            const tx = x + Math.floor((r - rowOrigin) / PX_PER_TILE);
            if (tx < 0 || tx >= worldWidth) continue;
            for (let c = 0; c < width; c++) {
                const tz = zLocal + Math.floor((c - colOrigin) / PX_PER_TILE);
                if (tz < 0 || tz >= floorHeight) continue;
                out[r * width + c] = colours[tz * worldWidth + tx];
            }
        }
        for (const oldest of kept.keys()) {
            if (kept.size < 4) break;
            kept.delete(oldest);
        }
        kept.set(key, out);
        return out;
    };
}

/**
 * Each floor's tile colours from its image at `url(floor)`, fetched on the first ask and decoded once; null until then.
 * `loaded` is told when a floor's are ready, for a redraw.
 */
export function floorTiles(
    url: (floor: number) => string,
    worldWidth: number,
    floorHeight: number,
    loaded: () => void,
): (floor: number) => Int32Array | null {
    const ready = new Map<number, Int32Array>();
    const asked = new Set<number>();
    return (floor) => {
        const hit = ready.get(floor);
        if (hit) return hit;
        if (asked.has(floor)) return null;
        asked.add(floor);
        void (async () => {
            try {
                const r = await fetch(url(floor));
                if (!r.ok) throw new Error(`${url(floor)} → ${r.status}`);
                const bitmap = await createImageBitmap(await r.blob());
                const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
                const ctx = canvas.getContext("2d");
                if (ctx === null) throw new Error("no 2D context");
                ctx.drawImage(bitmap, 0, 0);
                const data = ctx.getImageData(0, 0, bitmap.width, bitmap.height);
                bitmap.close();
                ready.set(
                    floor,
                    tileColours(
                        {width: data.width, height: data.height, rgba: data.data},
                        floor,
                        worldWidth,
                        floorHeight,
                    ),
                );
                loaded();
            } catch (e) {
                asked.delete(floor);
                console.warn("minimap terrain", e);
            }
        })();
        return null;
    };
}

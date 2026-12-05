import L from "leaflet";
import {useEffect} from "react";
import {ImageOverlay, useMap} from "react-leaflet";
import type {FloorTiles, FloorTilesPart} from "./api";

/** The device pixels per CSS pixel a floor's tiles are picked for, at most: past 2, finer tiles look the same. */
const MAX_TILE_DPR = 2;
/** How far past the view, as a share of it, tiles are kept and loaded ahead of a pan. */
const VIEW_PAD = 0.15;
/** How long a level's tiles stay under the next one's while those load, at most, in ms. */
const LEVEL_SWAP_MS = 3000;

/** One floor image, drawn over the whole floor: as its tiles when the floors have them, else the whole image. */
export function FloorImageLayer({
    url,
    part,
    tiles,
    bounds,
    pane,
}: {
    /** The whole image's URL; its tiles are beside it, under its name with `.tiles` for `.png`. */
    url: string;
    part: FloorTilesPart;
    tiles: FloorTiles | undefined;
    /** The floor, `[[0, 0], [floorHeight, width]]`, in map tiles. */
    bounds: [[number, number], [number, number]];
    pane: string;
}) {
    if (!tiles) return <ImageOverlay url={url} bounds={bounds} pane={pane} opacity={1} />;
    return <TiledImage url={url} part={part} tiles={tiles} bounds={bounds} pane={pane} />;
}

/**
 * The image's tiles in view, from the level nearest its pixels to the screen's: what a page decodes is about the
 * screen's own size, however much of the floor it shows. A level's tiles stay until the next level's in view have
 * loaded, so a zoom never shows the floor bare.
 */
function TiledImage({
    url,
    part,
    tiles,
    bounds,
    pane,
}: {
    url: string;
    part: FloorTilesPart;
    tiles: FloorTiles;
    bounds: [[number, number], [number, number]];
    pane: string;
}) {
    const map = useMap();
    const height = bounds[1][0];
    const width = bounds[1][1];
    useEffect(() => {
        const s = tiles.pxPerTile[part];
        const levels = tiles.levels[part];
        const T = tiles.px;
        const base = url.replace(/\.png$/, ".tiles");
        const shown = new Map<string, {overlay: L.ImageOverlay; level: number; loaded: boolean}>();
        let level = -1;
        let swapTimer: ReturnType<typeof setTimeout> | undefined;
        let wanted = new Set<string>();
        // Another level's tiles, kept under the current one's until those in view are in, or `force`d out.
        const dropStale = (force: boolean) => {
            if (!force) {
                for (const [key, t] of shown) if (t.level === level && wanted.has(key) && !t.loaded) return;
            }
            clearTimeout(swapTimer);
            for (const [key, t] of shown) {
                if (t.level !== level) {
                    t.overlay.remove();
                    shown.delete(key);
                }
            }
        };
        const update = () => {
            const dpr = Math.min(window.devicePixelRatio || 1, MAX_TILE_DPR);
            // Map tiles are 2^zoom CSS pixels across in this CRS.
            const devicePxPerTile = map.getZoomScale(map.getZoom(), 0) * dpr;
            const k = Math.min(levels - 1, Math.max(0, Math.round(Math.log2(s / devicePxPerTile))));
            if (k !== level) {
                level = k;
                clearTimeout(swapTimer);
                swapTimer = setTimeout(() => dropStale(true), LEVEL_SWAP_MS);
            }
            // A pixel of level k is 2^k / s map tiles across.
            const tilesPerPx = 2 ** k / s;
            const levelW = Math.ceil((width * s) / 2 ** k);
            const levelH = Math.ceil((height * s) / 2 ** k);
            const view = map.getBounds().pad(VIEW_PAD);
            const x0 = Math.max(0, Math.floor(view.getWest() / tilesPerPx / T));
            const x1 = Math.min(Math.ceil(levelW / T) - 1, Math.floor(view.getEast() / tilesPerPx / T));
            const y0 = Math.max(0, Math.floor(Math.min(view.getNorth(), view.getSouth()) / tilesPerPx / T));
            const y1 = Math.min(
                Math.ceil(levelH / T) - 1,
                Math.floor(Math.max(view.getNorth(), view.getSouth()) / tilesPerPx / T),
            );
            wanted = new Set();
            for (let row = y0; row <= y1; row++) {
                for (let col = x0; col <= x1; col++) {
                    const name = `${col}_${row}`;
                    const key = `${k}/${name}`;
                    wanted.add(key);
                    if (shown.has(key)) continue;
                    const lng0 = col * T * tilesPerPx;
                    const lat0 = row * T * tilesPerPx;
                    const lng1 = Math.min(width, Math.min(levelW, (col + 1) * T) * tilesPerPx);
                    const lat1 = Math.min(height, Math.min(levelH, (row + 1) * T) * tilesPerPx);
                    const overlay = L.imageOverlay(
                        `${base}/${key}.png`,
                        [
                            [lat0, lng0],
                            [lat1, lng1],
                        ],
                        {pane, interactive: false},
                    );
                    const entry = {overlay, level: k, loaded: false};
                    const settle = () => {
                        entry.loaded = true;
                        if (k === level) dropStale(false);
                    };
                    overlay.once("load", settle);
                    overlay.once("error", settle);
                    shown.set(key, entry);
                    overlay.addTo(map);
                }
            }
            // Out of view, at this level: dropped at once. Another level's wait for this one's to load.
            for (const [key, t] of shown) {
                if (t.level === level && !wanted.has(key)) {
                    t.overlay.remove();
                    shown.delete(key);
                }
            }
            dropStale(false);
        };
        update();
        map.on("moveend zoomend", update);
        return () => {
            map.off("moveend zoomend", update);
            clearTimeout(swapTimer);
            for (const t of shown.values()) t.overlay.remove();
            shown.clear();
        };
    }, [map, url, part, tiles, width, height, pane]);
    return null;
}

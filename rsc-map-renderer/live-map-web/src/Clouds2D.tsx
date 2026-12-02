import {useEffect, useMemo, useRef, useSyncExternalStore} from "react";
import L from "leaflet";
import {Pane, useMap} from "react-leaflet";
import {
    FOG_CLOUD_SIZE,
    FOG_MAX_LAYERS,
    fogClearings,
    fogCloud,
    fogLook,
    fogLookRevision,
    watchFogLook,
    type FogClearing,
    type FogLook,
    type HiddenTiles,
} from "@world3d";

/** The fog's look now, the component drawn again each time it changes. */
export function useFogLook(): Readonly<FogLook> {
    useSyncExternalStore(watchFogLook, fogLookRevision);
    return fogLook();
}

/** How far past the hidden tiles the clouds reach, in tiles: room for half the widest outer fade. */
const OUTER_TILES = 8;
/** How far a sheet's shade falls from it on the ground, in tiles, east and south as the map draws them. */
const SHADE_TILES = 2.5;
/** Each sheet's drift, in whole repeats of its clouds, so a loop of it is seamless. */
const DRIFT_REPEATS: readonly (readonly [number, number])[] = [
    [1, 0],
    [1, 1],
    [0, 1],
    [-1, 1],
    [1, -1],
    [-1, 0],
];
const DRIFT_SPEEDS = [1, 1.35, 0.8, 1.6, 1.1, 1.9];

const reducedMotion = (): boolean =>
    typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/** The overlay's box on the map: the hidden tiles and {@link OUTER_TILES} about them, as the map draws x mirrored. */
function boxOf(width: number, tiles: HiddenTiles): {box: HiddenTiles; bounds: L.LatLngBounds} {
    const box = {
        x0: tiles.x0 - OUTER_TILES,
        x1: tiles.x1 + OUTER_TILES,
        z0: tiles.z0 - OUTER_TILES,
        z1: tiles.z1 + OUTER_TILES,
    };
    return {box, bounds: L.latLngBounds([box.z0, width - box.x1 - 1], [box.z1 + 1, width - box.x0])};
}

const images = new Map<string, {cloud: string; shade: string}>();

/**
 * Sheet `index`'s clouds as images of one repeat ({@link FOG_CLOUD_SIZE} pixels a side, seamless): the billows of the
 * 3D view's sheet (two scales of {@link fogCloud} cut at the coverage), lit the same way, and their shade, dark and
 * blurred. Made once per look and sheet.
 */
function sheetImages(look: FogLook, index: number, layers: number): {cloud: string; shade: string} {
    const key = [look.color, look.density, look.coverage, look.softness, look.light, look.shadow, index, layers].join();
    const known = images.get(key);
    if (known) return known;
    const n = FOG_CLOUD_SIZE;
    const noise = fogCloud();
    const at = (x: number, y: number) => noise[(((y % n) + n) % n) * n + (((x % n) + n) % n)] / 255;
    const shift = Math.round(n * 0.137 * index);
    const billow = (x: number, y: number) => at(x + shift, y + shift) * 0.68 + at(2 * x + 40, 2 * y + 22) * 0.32;
    const smooth = (e0: number, e1: number, v: number) => {
        const t = Math.min(1, Math.max(0, (v - e0) / (e1 - e0)));
        return t * t * (3 - 2 * t);
    };
    const cut = 1 - look.coverage;
    const soft = Math.max(0.01, look.softness);
    const layer = layers > 1 ? index / (layers - 1) : 1;
    const c = parseInt(look.color.slice(1), 16);
    const rgb = [c >> 16, (c >> 8) & 255, c & 255];
    const cloud = new ImageData(n, n);
    const shade = new ImageData(n, n);
    for (let y = 0; y < n; y++) {
        for (let x = 0; x < n; x++) {
            const v = billow(x, y);
            const a = smooth(cut - soft, cut + soft, v) * look.density;
            const lit = Math.min(1, Math.max(0, 0.5 + (v - billow(x + 4, y - 4)) * 5));
            const k = Math.min(1, Math.max(0, 0.55 * lit + 0.65 * layer - 0.1));
            const f = 1 + (-look.shadow + (look.light + look.shadow) * k);
            const i = (y * n + x) * 4;
            cloud.data.set([...rgb.map((ch) => Math.min(255, Math.round(ch * f))), Math.round(255 * a)], i);
            shade.data.set([10, 14, 22, Math.round(255 * a * look.shadow * 0.55)], i);
        }
    }
    const made = {cloud: imageUrl(cloud), shade: blurredUrl(shade, 3)};
    images.set(key, made);
    return made;
}

function imageUrl(img: ImageData): string {
    const canvas = Object.assign(document.createElement("canvas"), {width: img.width, height: img.height});
    canvas.getContext("2d")?.putImageData(img, 0, 0);
    return canvas.toDataURL("image/png");
}

/** `img` blurred by `px`, seamless: blurred among copies of itself, then cut back out. */
function blurredUrl(img: ImageData, px: number): string {
    const n = img.width;
    const src = Object.assign(document.createElement("canvas"), {width: n, height: n});
    src.getContext("2d")?.putImageData(img, 0, 0);
    const big = Object.assign(document.createElement("canvas"), {width: 3 * n, height: 3 * n});
    const ctx = big.getContext("2d");
    if (!ctx) return imageUrl(img);
    const far = 6 * n;
    // A shadow's blur, which every browser draws, where a filter is not everywhere yet.
    ctx.shadowColor = "#000";
    ctx.shadowBlur = 2 * px;
    ctx.shadowOffsetX = far;
    for (let j = 0; j < 3; j++) for (let i = 0; i < 3; i++) ctx.drawImage(src, i * n - far, j * n);
    const out = Object.assign(document.createElement("canvas"), {width: n, height: n});
    out.getContext("2d")?.drawImage(big, n, n, n, n, 0, 0, n, n);
    return out.toDataURL("image/png");
}

/**
 * Where the clouds may be, a pixel a tile over `box`: the hidden tiles faded across their edge, half outside, and each
 * clearing's box grown by the parting's reach and faded over its softness, where the deck parts.
 */
function maskUrl(box: HiddenTiles, tiles: HiddenTiles, clearings: readonly FogClearing[], look: FogLook): string {
    const w = box.x1 - box.x0 + 1;
    const h = box.z1 - box.z0 + 1;
    const canvas = Object.assign(document.createElement("canvas"), {width: w, height: h});
    const ctx = canvas.getContext("2d");
    if (!ctx) return "";
    const far = 4 * (w + h);
    // x runs east to west on the map, as the overlay's pixels do.
    const u = (x: number) => box.x1 + 0.5 - x;
    ctx.shadowOffsetX = far;
    ctx.shadowColor = "#fff";
    ctx.shadowBlur = Math.max(0.01, look.edgeTiles);
    ctx.fillStyle = "#fff";
    ctx.fillRect(
        u(tiles.x1 + 0.5) - far,
        tiles.z0 - 0.5 - box.z0 + 0.5,
        tiles.x1 - tiles.x0 + 1,
        tiles.z1 - tiles.z0 + 1,
    );
    ctx.globalCompositeOperation = "destination-out";
    ctx.shadowColor = "#000";
    ctx.shadowBlur = Math.max(0.01, look.partSoftTiles);
    const grow = look.partTiles + look.partSoftTiles / 2;
    for (const c of clearings) {
        ctx.fillRect(u(c.x1) - grow - far, c.z0 + 0.5 - box.z0 - grow, c.x1 - c.x0 + 2 * grow, c.z1 - c.z0 + 2 * grow);
    }
    return canvas.toDataURL("image/png");
}

/** An overlay layer holding an HTML element over bounds, placed and scaled with the map as an image overlay is. */
function boxLayer(el: HTMLElement, bounds: L.LatLngBounds, pane: string): L.SVGOverlay {
    // SVGOverlay places whatever element it is given; it need not be an SVG one.
    return L.svgOverlay(el as unknown as SVGElement, bounds, {pane, interactive: false});
}

/**
 * Low cloud ({@link FogLook}) over `tiles` on the 2D map, seen from straight above: the 3D view's sheets as images,
 * each drifting its own way (on the compositor, still for a reader asking for reduced motion) over its shade cast a
 * little east and south on the ground, the deck fading in across the hidden tiles' edge and parting over the view of
 * the ground of each character of `sight` on the floor shown (absolute tiles), with a soft edge.
 */
export function WildernessFog({
    width,
    tiles,
    floor,
    sight,
}: {
    width: number;
    tiles: HiddenTiles;
    floor: number;
    sight: readonly {x: number; z: number}[];
}) {
    const look = useFogLook();
    const map = useMap();
    const {box, bounds} = useMemo(() => boxOf(width, tiles), [width, tiles]);
    const hostRef = useRef<HTMLDivElement | null>(null);
    const layers = Math.max(1, Math.min(FOG_MAX_LAYERS, Math.round(look.layers)));
    const clearKey = fogClearings(sight, floor)
        .map((c) => `${c.x0},${c.z0}`)
        .join(";");

    useEffect(() => {
        const el = document.createElement("div");
        el.className = "wilderness-clouds";
        hostRef.current = el;
        const layer = boxLayer(el, bounds, "wildernessBlankPane").addTo(map);
        return () => {
            layer.remove();
            hostRef.current = null;
        };
    }, [map, bounds]);

    useEffect(() => {
        const el = hostRef.current;
        if (!el) return;
        const url = maskUrl(box, tiles, fogClearings(sight, floor), look);
        el.style.setProperty("mask-image", `url(${url})`);
        el.style.setProperty("-webkit-mask-image", `url(${url})`);
        // The sight is read through its key: a character's step within its cell moves no clearing.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [box, tiles, clearKey, floor, look]);

    useEffect(() => {
        const el = hostRef.current;
        if (!el) return;
        const animations: Animation[] = [];
        const lay = () => {
            animations.forEach((a) => a.cancel());
            animations.length = 0;
            el.replaceChildren();
            const px = map.getZoomScale(map.getZoom(), 0);
            const still = reducedMotion();
            for (let i = 0; i < layers; i++) {
                const img = sheetImages(look, i, layers);
                const period = look.scale * (1 + 0.31 * i) * px;
                const [dx, dy] = DRIFT_REPEATS[i % DRIFT_REPEATS.length];
                const seconds =
                    (look.scale * (1 + 0.31 * i) * Math.hypot(dx, dy)) / Math.max(1e-3, look.drift * DRIFT_SPEEDS[i]);
                for (const [kind, offset] of [
                    ["shade", SHADE_TILES * (1 + 0.5 * i) * px],
                    ["cloud", 0],
                ] as const) {
                    const sheet = document.createElement("div");
                    sheet.className = `wilderness-cloud-sheet ${kind}`;
                    Object.assign(sheet.style, {
                        left: `${-period + offset}px`,
                        top: `${-period + offset}px`,
                        right: `${-period - offset}px`,
                        bottom: `${-period - offset}px`,
                        backgroundImage: `url(${kind === "cloud" ? img.cloud : img.shade})`,
                        backgroundSize: `${period}px ${period}px`,
                    });
                    el.append(sheet);
                    if (!still && look.drift > 0) {
                        animations.push(
                            sheet.animate(
                                [
                                    {transform: "translate(0, 0)"},
                                    {transform: `translate(${-dx * period}px, ${dy * period}px)`},
                                ],
                                {duration: seconds * 1000, iterations: Infinity, easing: "linear"},
                            ),
                        );
                    }
                }
            }
        };
        lay();
        map.on("zoomend", lay);
        return () => {
            map.off("zoomend", lay);
            animations.forEach((a) => a.cancel());
        };
    }, [map, bounds, look, layers]);

    return <Pane name="wildernessBlankPane" style={{zIndex: 300, pointerEvents: "none"}} />;
}

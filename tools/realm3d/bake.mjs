#!/usr/bin/env node
// Bakes a realm's static 3D world as the 3D map shows it, for the realm cards' composite (fastrsc.web.map.card3d): per
// camera angle (a yaw and a pitch, orthographic), floor and zoom level, square tiles of the image plane, each a colour
// image of the world's 3D view of that square without its sprites and a depth tile, the height of the surface every
// pixel shows; and per floor, the height a sprite stands at on each tile. card3d.json says how a point lands on a
// level's pixels. In three space (x mirrored: x3 = botXTiles * 128 - X, z3 = Z, both engine units, floor-local; Y up):
//
//   U = x3 cos(yaw) - z3 sin(yaw)
//   V = -x3 sin(pitch) sin(yaw) + Y cos(pitch) - z3 sin(pitch) cos(yaw)
//   D = x3 cos(pitch) sin(yaw) + Y sin(pitch) + z3 cos(pitch) cos(yaw)     (toward the camera)
//   px = U * s,  py = -V * s                                               (s pixels a unit; tile i, j holds px i*T.., py j*T..)
//
// so a pixel's height Y = D sin(pitch) + V cos(pitch) gives its D. Only the tiles whose view reaches within --margin
// tiles of land are baked: land is what the floor's 2D terrain image does not draw in its commonest colour (the sea and
// the void), as the website's RealmShot.Land judges it. Files:
//
//   card3d.json                       the bake's facts (CardBake reads it)
//   stand-<floor>.f32.gz              a float a tile, little-endian, x fastest, NaN where no land is near, gzipped
//   <angle>/<floor>/<px>/<i>_<j>.jpg  colour, the backdrop where nothing is
//   <angle>/<floor>/<px>/<i>_<j>.q    the heights as 16-bit Y + 8192 (whole units), 0 for nothing, each row's first raw
//                                     and the rest less the one before it (mod 2^16), little-endian, deflated
//
// usage: bake.mjs --url http://127.0.0.1:5391/ --out DIR --floors 0,3 --angles 0/45,90/45 [--levels 16,32] [--tile 512]
//                 [--render 2048] [--quality 0.9] [--margin 56] [--box x0,z0,x1,z1] [--map-hash HASH] [--tabs 3]
//   --url is the standalone viewer (rsc-map-renderer/viewer, npm run dev) over the realm's map bake; --box bakes only
//   the tiles of that box (a test's); --map-hash names the map bake it was made from, which the website checks against
//   the realm's own. --tabs bakes that many angles at once, each in a browser of its own.

import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";
import {launch, Page} from "../../rsc-map-renderer/live-map-web/e2e/cdp.mjs";

const args = Object.fromEntries(
    process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith("--") ? [...acc, [a.slice(2), all[i + 1]]] : acc), []),
);
const url = args.url ?? "http://127.0.0.1:5391/";
const out = args.out;
const floors = (args.floors ?? "0").split(",").map(Number);
const angles = (args.angles ?? "0/45").split(",").map((a) => {
    const [yaw, pitch] = a.split("/").map(Number);
    return {yaw, pitch, id: `y${yaw}p${pitch}`};
});
const levels = (args.levels ?? "16,32").split(",").map(Number);
const T = Number(args.tile ?? 512);
const R = Number(args.render ?? 2048);
const quality = Number(args.quality ?? 0.9);
const margin = Number(args.margin ?? 56);
const box = args.box ? args.box.split(",").map(Number) : null;
const tabs = Number(args.tabs ?? 3);
if (!out || R % T !== 0 || angles.some((a) => !Number.isFinite(a.yaw + a.pitch))) {
    console.error("usage: bake.mjs --url URL --out DIR --floors 0,3 --angles 0/45,90/45 [--levels 16,32] [--tile 512]");
    process.exit(2);
}
// The highest and lowest surface a view may show, engine units: a tile's rows reach this far up and down the image.
const Y_TOP = 3072;
const Y_BOTTOM = -1024;
const FLOOR_HEIGHT = 944;
const PER = R / T;

/** The image plane of an angle: U, V of a three-space point, and the ground point (Y 0) under U, V. */
function plane(a) {
    const y = (a.yaw * Math.PI) / 180;
    const p = (a.pitch * Math.PI) / 180;
    const sy = Math.sin(y);
    const cy = Math.cos(y);
    const sp = Math.sin(p);
    const cp = Math.cos(p);
    return {
        u: (x3, z3) => x3 * cy - z3 * sy,
        v: (x3, Y, z3) => -x3 * sp * sy + Y * cp - z3 * sp * cy,
        ground: (U, V) => {
            const t = (-V * cp) / sp;
            return {x3: U * cy - V * sp * sy + t * cp * sy, z3: -U * sy - V * sp * cy + t * cp * cy};
        },
    };
}

/** The view's heights ((Y + 4096) * 8, 0 for nothing) as a .q file: per row, the first raw and the rest as differences, deflated. */
function packHeights(q, w, h) {
    const d = new Uint16Array(w * h);
    for (let y = 0; y < h; y++) {
        let last = 0;
        for (let x = 0; x < w; x++) {
            const v = q[y * w + x] === 0 ? 0 : Math.round(q[y * w + x] / 8) + 4096;
            d[y * w + x] = (v - last) & 0xffff;
            last = v;
        }
    }
    const le = Buffer.alloc(w * h * 2);
    for (let i = 0; i < d.length; i++) le.writeUInt16LE(d[i], i * 2);
    return zlib.deflateSync(le, {level: 6});
}

const t0 = performance.now();
const browsers = [];
const consoleLines = [];
const origin = new URL(url).origin;
const meta = {
    format: 1,
    mapHash: args["map-hash"] ?? "",
    tilePx: T,
    levels,
    backdrop: "10101a",
    floorHeight: FLOOR_HEIGHT,
    angles: angles.map((a) => ({id: a.id, yaw: a.yaw, pitch: a.pitch})),
    floors: {},
    bytes: 0,
};

/** A tab of the viewer on `floor`, checked to draw on the GPU. */
async function open(page, floor) {
    await page.navigate(`${origin}/?sim=0&roofs=0&tags=0&floor=${floor}`);
    await page.waitFor("window.__mapPresented > 0 && typeof window.__w3dBake === 'function'", {timeoutMs: 180000});
    const gpu = await page.eval(`(() => {
        const gl = document.createElement("canvas").getContext("webgl2");
        return gl.getParameter(gl.getExtension("WEBGL_debug_renderer_info").UNMASKED_RENDERER_WEBGL);
    })()`);
    if (!/nvidia/i.test(gpu)) throw new Error(`not on the GPU: ${gpu}`);
    return gpu;
}

/** The floor's tiles within the margin of land (a byte a tile, z * W + x), from its 2D terrain image. */
async function nearLand(page, floor, W) {
    const landB64 = await page.eval(`(async () => {
        const img = new Image();
        img.src = "/api/map/floor/${floor}.png";
        await img.decode();
        const c = document.createElement("canvas");
        c.width = img.width; c.height = img.height;
        const g = c.getContext("2d", {willReadFrequently: true});
        g.drawImage(img, 0, 0);
        const px = img.width / ${W};
        const d = g.getImageData(0, 0, img.width, img.height).data;
        const n = ${W} * ${FLOOR_HEIGHT};
        const colour = new Uint32Array(n);
        const counts = new Map();
        for (let z = 0; z < ${FLOOR_HEIGHT}; z++) for (let x = 0; x < ${W}; x++) {
            const ix = Math.floor((${W} - 1 - x) * px + px / 2), iy = Math.floor(z * px + px / 2);
            const o = (iy * img.width + ix) * 4;
            const c = (d[o] << 16) | (d[o + 1] << 8) | d[o + 2];
            colour[z * ${W} + x] = c;
            counts.set(c, (counts.get(c) ?? 0) + 1);
        }
        const sea = [...counts.entries()].sort((a, b) => b[1] - a[1])[0][0];
        const land = new Uint8Array(n);
        for (let i = 0; i < n; i++) land[i] = colour[i] !== sea ? 1 : 0;
        let bin = "";
        for (let i = 0; i < n; i += 0x8000) bin += String.fromCharCode(...land.subarray(i, i + 0x8000));
        return btoa(bin);
    })()`);
    const land = Buffer.from(landB64, "base64");
    const near = new Uint8Array(W * FLOOR_HEIGHT);
    const rows = new Int32Array(W * FLOOR_HEIGHT).fill(1 << 30);
    for (let z = 0; z < FLOOR_HEIGHT; z++) {
        let last = -(1 << 30);
        for (let x = 0; x < W; x++) {
            if (land[z * W + x]) last = x;
            rows[z * W + x] = x - last;
        }
        last = 1 << 30;
        for (let x = W - 1; x >= 0; x--) {
            if (land[z * W + x]) last = x;
            rows[z * W + x] = Math.min(rows[z * W + x], last - x);
        }
    }
    for (let z = 0; z < FLOOR_HEIGHT; z++) {
        for (let x = 0; x < W; x++) {
            if (box && (x < box[0] || x > box[2] || z < box[1] || z > box[3])) continue;
            for (let dz = -margin; dz <= margin && !near[z * W + x]; dz++) {
                const zz = z + dz;
                if (zz >= 0 && zz < FLOOR_HEIGHT && rows[zz * W + x] <= margin) near[z * W + x] = 1;
            }
        }
    }
    return near;
}

/**
 * Bakes `floor` at angle `a` in `page`: every level's tiles that see a tile `near` land. With `stand`, fills it from
 * the coarsest level's views (the cells each drew are loaded then) where it has no height yet.
 */
async function bakeAngle(page, floor, a, W, near, stand) {
    const pl = plane(a);
    const byLevel = {};
    for (const pxPerTile of levels) {
        const s = pxPerTile / 128;
        const want = new Set();
        for (let z = 0; z < FLOOR_HEIGHT; z++) {
            for (let x = 0; x < W; x++) {
                if (!near[z * W + x]) continue;
                const x3 = W * 128 - (x * 128 + 64);
                const z3 = z * 128 + 64;
                const u = pl.u(x3, z3);
                const vt = pl.v(x3, Y_TOP, z3);
                const vb = pl.v(x3, Y_BOTTOM, z3);
                const i0 = Math.floor(((u - 128) * s) / R);
                const i1 = Math.floor(((u + 128) * s) / R);
                const j0 = Math.floor((-(vt + 128) * s) / R);
                const j1 = Math.floor((-(vb - 128) * s) / R);
                for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) want.add(`${i},${j}`);
            }
        }
        const dir = path.join(out, a.id, String(floor), String(pxPerTile));
        fs.mkdirSync(dir, {recursive: true});
        const tiles = [];
        const tl = performance.now();
        const sorted = [...want].map((k) => k.split(",").map(Number)).sort((p, q) => p[1] - q[1] || p[0] - q[0]);
        for (const [i, j] of sorted) {
            const g = pl.ground(((i + 0.5) * R) / s, -((j + 0.5) * R) / s);
            const shot = await page.eval(
                `window.__w3dBake({tx: ${g.x3}, tz: ${g.z3}, viewUnits: ${R / s}, yaw: ${a.yaw}, pitch: ${a.pitch}, ` +
                    `w: ${R}, h: ${R}, type: "image/jpeg", quality: ${quality}, slice: ${T}})`,
            );
            if (shot.botXTiles !== W) throw new Error(`world ${shot.botXTiles} tiles across, not ${W}`);
            const q = new Uint16Array(Buffer.from(shot.heights, "base64").buffer.slice(0));
            for (let b = 0; b < PER; b++) {
                for (let c = 0; c < PER; c++) {
                    const sub = new Uint16Array(T * T);
                    let any = false;
                    for (let y = 0; y < T; y++) {
                        const row = q.subarray((b * T + y) * R + c * T, (b * T + y) * R + c * T + T);
                        sub.set(row, y * T);
                        if (!any && row.some((v) => v !== 0)) any = true;
                    }
                    if (!any) continue;
                    const oi = i * PER + c;
                    const oj = j * PER + b;
                    const jpg = Buffer.from(shot.parts[b * PER + c].split(",")[1], "base64");
                    const depth = packHeights(sub, T, T);
                    fs.writeFileSync(path.join(dir, `${oi}_${oj}.jpg`), jpg);
                    fs.writeFileSync(path.join(dir, `${oi}_${oj}.q`), depth);
                    meta.bytes += jpg.length + depth.length;
                    tiles.push([oi, oj]);
                }
            }
            if (stand && pxPerTile === levels[0]) {
                const xs = [];
                const zs = [];
                for (const [cu, cv] of [
                    [i * R, j * R],
                    [(i + 1) * R, j * R],
                    [i * R, (j + 1) * R],
                    [(i + 1) * R, (j + 1) * R],
                ]) {
                    const gp = pl.ground(cu / s, -cv / s);
                    xs.push((W * 128 - gp.x3) / 128);
                    zs.push(gp.z3 / 128);
                }
                // Inside the view's ground footprint, a few tiles in from its edges.
                const x0 = Math.max(0, Math.ceil(Math.min(...xs)) + 2);
                const x1 = Math.min(W - 1, Math.floor(Math.max(...xs)) - 2);
                const z0 = Math.max(0, Math.ceil(Math.min(...zs)) + 2);
                const z1 = Math.min(FLOOR_HEIGHT - 1, Math.floor(Math.max(...zs)) - 2);
                if (x1 >= x0 && z1 >= z0) {
                    const hs = await page.eval(`window.__w3dStandHeights(${x0}, ${z0}, ${x1}, ${z1})`);
                    let k = 0;
                    for (let z = z0; z <= z1; z++) {
                        for (let x = x0; x <= x1; x++, k++) {
                            if (Number.isNaN(stand[z * W + x])) stand[z * W + x] = hs[k];
                        }
                    }
                }
            }
        }
        byLevel[pxPerTile] = tiles;
        console.log(`floor ${floor} ${a.id} ${pxPerTile} px: ${tiles.length} tiles in ${Math.round(performance.now() - tl)} ms`);
    }
    return byLevel;
}

const pages = [];
try {
    fs.mkdirSync(out, {recursive: true});
    for (let k = 0; k < Math.max(1, Math.min(tabs, angles.length)); k++) {
        // A browser each: a tab in the background draws no frames.
        const browser = await launch();
        browsers.push(browser);
        const page = await Page.open(browser);
        page.on("Runtime.consoleAPICalled", (e) =>
            consoleLines.push(e.args.map((x) => x.value ?? x.description).join(" ")),
        );
        await page.emulate({width: 1280, height: 800, deviceScaleFactor: 1, mobile: false});
        pages.push(page);
    }
    for (const floor of floors) {
        console.log(`floor ${floor}: renderer ${await open(pages[0], floor)}`);
        const W = (await pages[0].eval("fetch('/api/world3d/manifest.json').then((r) => r.json())")).botXTiles;
        meta.botXTiles = W;
        const near = await nearLand(pages[0], floor, W);
        const stand = new Float32Array(W * FLOOR_HEIGHT).fill(NaN);
        meta.floors[floor] = {};
        const queue = [...angles];
        await Promise.all(
            pages.map(async (page, k) => {
                if (k > 0) await open(page, floor);
                for (let a = queue.shift(); a; a = queue.shift()) {
                    meta.floors[floor][a.id] = await bakeAngle(page, floor, a, W, near, a === angles[0] ? stand : null);
                }
            }),
        );
        for (let i = 0; i < stand.length; i++) if (!near[i]) stand[i] = NaN;
        fs.writeFileSync(path.join(out, `stand-${floor}.f32.gz`), zlib.gzipSync(Buffer.from(stand.buffer), {level: 9}));
    }
    meta.ms = Math.round(performance.now() - t0);
    fs.writeFileSync(path.join(out, "card3d.json"), JSON.stringify(meta));
    console.log(`baked in ${Math.round(meta.ms / 1000)} s, ${(meta.bytes / 1048576).toFixed(1)} MiB`);
} catch (e) {
    console.error(consoleLines.slice(-30).join("\n"));
    throw e;
} finally {
    for (const b of browsers) b.close();
}

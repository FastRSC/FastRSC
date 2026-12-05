#!/usr/bin/env node
// Opens a realm's 3D map on the live site at a camera, as a visitor's browser would, and keeps what it shows: a
// screenshot of a `size` box at the canvas's middle, and the world the page was sent by then (players with their
// looks, NPCs, ground items), decoded as the page decodes it, for the composite of the same view to draw.
//
// usage: snapshot.mjs --site https://example --world 1001 --x X --z Z --zoom TILES --size 1200x630 --out DIR [--yaw 0]
//                     [--pitch 45] [--viewport 1600x1000]
//   --zoom is the view's height in tiles at the box's height: the page's own zoom is scaled to its canvas, so a pixel
//   of the screenshot is the same part of the world.

import fs from "node:fs";
import path from "node:path";
import {launch, Page, sleep} from "../../rsc-map-renderer/live-map-web/e2e/cdp.mjs";
import {WorldSocket, applyWorldFrame} from "../../rsc-map-renderer/live-map-web/src/worldWire.ts";
import {emptyPoolMaps} from "../../rsc-map-renderer/live-map-web/src/worldPools.ts";

const args = Object.fromEntries(
    process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith("--") ? [...acc, [a.slice(2), all[i + 1]]] : acc), []),
);
const site = args.site.replace(/\/$/, "");
const [bw, bh] = args.size.split("x").map(Number);
const [vw, vh] = (args.viewport ?? "1600x1000").split("x").map(Number);
const x = Number(args.x);
const z = Number(args.z);
const zoom = Number(args.zoom);
const yaw = Number(args.yaw ?? 0);
const pitch = Number(args.pitch ?? 45);
const out = args.out;
fs.mkdirSync(out, {recursive: true});

const browser = await launch();
const page = await Page.open(browser);
const wire = new WorldSocket();
const pools = emptyPoolMaps();
let frames = 0;
let chain = Promise.resolve();
try {
    await page.emulate({width: vw, height: vh, deviceScaleFactor: 1, mobile: false});
    await page.send("Network.enable");
    page.on("Network.webSocketFrameReceived", (e) => {
        if (e.response.opcode !== 2) return;
        const data = Buffer.from(e.response.payloadData, "base64");
        // A new socket's hello: its seed is the whole world again.
        if (data[0] === 1) {
            chain = chain.then(() => {
                for (const p of Object.values(pools)) {
                    p.entities.clear();
                    p.rows.clear();
                    delete p.keys;
                }
            });
        }
        chain = chain
            .then(() => wire.frame(new Uint8Array(data)))
            .then((f) => {
                if (f === null) return;
                applyWorldFrame(pools, f, wire.format);
                frames++;
            });
    });
    // The canvas's height is known once the page is up: open it once at a guess, then at the zoom that matches.
    const open = (z0) =>
        page.navigate(
            `${site}/map?world=${args.world}&x=${x.toFixed(1)}&z=${z.toFixed(1)}&zoom=${z0.toFixed(1)}&yaw=${yaw.toFixed(1)}&pitch=${pitch.toFixed(1)}&tags=0`,
        );
    await open(zoom);
    await page.waitFor("window.__mapPresented > 0", {timeoutMs: 120000});
    const rect = await page.eval(`(() => {
        const c = [...document.querySelectorAll("canvas")].sort((a, b) => b.clientWidth * b.clientHeight - a.clientWidth * a.clientHeight)[0];
        const r = c.getBoundingClientRect();
        return {left: r.left, top: r.top, width: r.width, height: r.height};
    })()`);
    const pageZoom = (zoom * rect.height) / bh;
    // The zoom the URL carries is rounded to a tenth: the box's height is the canvas's share of that.
    const shownZoom = Math.round(pageZoom * 10) / 10;
    await open(shownZoom);
    await page.waitFor("window.__mapPresented > 0", {timeoutMs: 120000});
    const gpu = await page.eval(`(() => {
        const gl = document.createElement("canvas").getContext("webgl2");
        return gl.getParameter(gl.getExtension("WEBGL_debug_renderer_info").UNMASKED_RENDERER_WEBGL);
    })()`);
    if (!/nvidia/i.test(gpu)) throw new Error(`not on the GPU: ${gpu}`);
    // The sprites glide in and the late cells settle; a world whose players are still logging in fills up.
    await sleep(6000);
    for (let was = -1, i = 0; i < 10; i++) {
        await chain;
        const now = pools.players.entities.size;
        if (now > 0 && Math.abs(now - was) <= now * 0.02) break;
        was = now;
        await sleep(2000);
    }
    const cam = await page.eval("window.__w3d");
    const clip = {x: rect.left + (rect.width - bw) / 2, y: rect.top + (rect.height - bh) / 2, width: bw, height: bh, scale: 1};
    const shot = await page.send("Page.captureScreenshot", {format: "png", clip});
    await chain;
    const at = Date.now();
    fs.writeFileSync(path.join(out, "browser.png"), Buffer.from(shot.data, "base64"));
    const rows = (k) => [...pools[k].entities.values()];
    const snapshot = {
        at,
        world: wire.world,
        frames,
        camera: {x, z, zoom: (shownZoom * bh) / rect.height, boxHeight: bh, pageZoom: shownZoom, canvas: rect, w3d: cam},
        gpu,
        players: rows("players").map((p) => ({x: p.x, z: p.z, dir: p.dir, look: p.appearance, inCombat: p.inCombat})),
        npcs: rows("npcs").map((n) => ({id: n.id, x: n.x, z: n.z, dir: n.dir, inCombat: n.inCombat})),
        groundItems: rows("groundItems").map((g) => ({id: g.id, x: g.x, z: g.z})),
    };
    fs.writeFileSync(path.join(out, "snapshot.json"), JSON.stringify(snapshot));
    console.log(
        `${frames} frames; ${snapshot.players.length} players, ${snapshot.npcs.length} NPCs, ` +
            `${snapshot.groundItems.length} ground items; canvas ${rect.width}x${rect.height}, zoom ${shownZoom}`,
    );
} finally {
    browser.close();
}

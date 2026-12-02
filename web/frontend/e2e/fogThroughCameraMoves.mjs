// The wilderness fog stays drawn through every camera move: the compass's reset (from over the wilderness, and again
// from the view it resets to, where nothing moves), the zoom keys, a drag and a floor change. Each move plays in
// headless Chromium while every frame the 3D canvas shows is read back, and the move fails if any of its frames shows
// much less fog than the frames before and after it.
//
// The fog is tuned to a flat magenta for the run (the fog tuner's stored look, `?fog-tune`, which a page served from
// 127.0.0.1 honours), so a fog pixel cannot be mistaken for the ground.
//
//   PAGE=world BASE=/map/ WEB=http://127.0.0.1:<the website's port> npm run dev   # the world map's page, against it
//   node e2e/fogThroughCameraMoves.mjs [page url] [--at x,z] [--only compass,zoom-out,...]
//
// The page url may be the website's own, http://127.0.0.1:<port>/map.
//
// `--at` is a tile in the wilderness to start over. The browser is as `cdp.mjs` says.

import {pathToFileURL} from "node:url";
import {RENDERER} from "../renderer.ts";

// The libraries' browser helper, from the rsc-map-renderer checkout (renderer.ts).
const {browser, connect, endOfFrame, HEIGHT, openMap, option, sleep, WIDTH} = await import(
    pathToFileURL(`${RENDERER}/live-map-web/e2e/cdp.mjs`).href
);

const args = process.argv.slice(2);
const at = option(args, "--at", "190,250").split(",").map(Number);
const only = option(args, "--only", null)?.split(",") ?? null;
const pageUrl = args[0] ?? "http://127.0.0.1:5175/map/";

/** A frame fails with less fog than this share of the fewer of the frames before the move and after it. */
const DROP = 0.25;
/** Fog pixels, as a share of the canvas, below which a frame fails whatever came before. */
const FLOOR = 0.002;
const PROBE_LOOK = {
    color: "#ff00ff",
    layers: 1,
    baseHeight: 200,
    density: 1,
    coverage: 1,
    softness: 0.02,
    drift: 0,
    light: 0,
    shadow: 0,
    edgeTiles: 0,
    depthSoft: 1,
};

// Each frame's share of probe-fog pixels, read at a quarter size.
const PROBE = endOfFrame(`(canvas) => {
    const scaled = new OffscreenCanvas(Math.ceil(canvas.width / 4), Math.ceil(canvas.height / 4));
    const g = scaled.getContext("2d", {willReadFrequently: true});
    const probe = {frames: [], stop: false};
    window.__fogProbe = probe;
    return () => {
        if (probe.stop) return;
        g.drawImage(canvas, 0, 0, scaled.width, scaled.height);
        const px = g.getImageData(0, 0, scaled.width, scaled.height).data;
        let fog = 0;
        for (let i = 0; i < px.length; i += 4) {
            if (px[i] > 200 && px[i + 1] < 90 && px[i + 2] > 200) fog++;
        }
        probe.frames.push({t: performance.now(), fog: fog / (px.length / 4)});
    };
}`);

const key = (code, keyName, vk) => async (page) => {
    await page.send("Input.dispatchKeyEvent", {type: "keyDown", key: keyName, code, windowsVirtualKeyCode: vk});
    await page.send("Input.dispatchKeyEvent", {type: "keyUp", key: keyName, code, windowsVirtualKeyCode: vk});
};
const mouse = (page, type, x, y, buttons = 0) =>
    page.send("Input.dispatchMouseEvent", {type, x, y, button: "left", buttons, clickCount: 1});

async function doubleClickCompass(page) {
    const c = await page.evaluate(`(() => {
        const r = document.querySelector(".w3d-compass, .w3d-compass-hosted").getBoundingClientRect();
        return {x: r.left + r.width / 2, y: r.top + r.height / 2};
    })()`);
    for (let i = 0; i < 2; i++) {
        await mouse(page, "mousePressed", c.x, c.y);
        await mouse(page, "mouseReleased", c.x, c.y);
        await sleep(80);
    }
}

/** Each move: what it does, whether it starts over the wilderness or at the view the page opens on, and whether the camera moves. */
const MOVES = {
    compass: {act: doubleClickCompass},
    "compass-in-place": {act: doubleClickCompass, home: true, still: true},
    "zoom-out": {act: key("Minus", "-", 189)},
    "zoom-in": {act: key("Equal", "=", 187)},
    drag: {
        async act(page) {
            const x0 = WIDTH / 2;
            const y0 = HEIGHT / 2;
            await mouse(page, "mousePressed", x0, y0, 1);
            for (let i = 1; i <= 30; i++) {
                await mouse(page, "mouseMoved", x0 + i * 8, y0 + i * 3, 1);
                await sleep(16);
            }
            await mouse(page, "mouseReleased", x0 + 240, y0 + 90);
        },
    },
    // Up a floor and back down: the camera stays put while each floor loads and shows.
    floor: {
        async act(page) {
            await key("PageUp", "PageUp", 33)(page);
            await sleep(2500);
            await key("PageDown", "PageDown", 34)(page);
            await sleep(2500);
        },
        still: true,
    },
};

const camera = (page) => page.evaluate("JSON.stringify(window.__w3d)");

async function run(port, name) {
    const move = MOVES[name];
    const page = await connect(port);
    try {
        const url = new URL(pageUrl);
        if (!move.home) {
            url.searchParams.set("x", String(at[0]));
            url.searchParams.set("z", String(at[1]));
            url.searchParams.set("zoom", "80");
            url.searchParams.set("yaw", "35");
            url.searchParams.set("pitch", "55");
        }
        url.searchParams.set("fog-tune", "");
        if (!(await openMap(page, url.href, {"fog-tune": JSON.stringify(PROBE_LOOK)}))) {
            console.log(`FAIL ${name}: the map never showed`);
            return false;
        }
        await page.evaluate(PROBE);
        await sleep(500);
        const movedFrom = performance.now();
        const before = await camera(page);
        await move.act(page);
        // Until the camera has been still for a while.
        let last = await camera(page);
        let stillSince = performance.now();
        while (performance.now() - stillSince < 800 && performance.now() - movedFrom < 15000) {
            await sleep(50);
            const now = await camera(page);
            if (now !== last) {
                last = now;
                stillSince = performance.now();
            }
        }
        await sleep(300);
        const frames = await page.evaluate(
            "(() => { window.__fogProbe.stop = true; return window.__fogProbe.frames; })()",
        );
        // The page's clock: the move began this long before the probe stopped.
        const moveAt = (await page.evaluate("performance.now()")) - (performance.now() - movedFrom);
        const pre = frames.filter((f) => f.t < moveAt);
        const during = frames.filter((f) => f.t >= moveAt);
        const settled = during.slice(-5);
        const baseline = Math.min(
            ...[pre, settled].filter((fs) => fs.length).map((fs) => fs.reduce((a, f) => a + f.fog, 0) / fs.length),
        );
        const bar = Math.max(FLOOR, DROP * baseline);
        const bad = during.filter((f) => f.fog < bar);
        const moved = before !== last || move.still === true;
        const min = Math.min(...during.map((f) => f.fog));
        const ok = moved && settled.length > 0 && baseline > FLOOR && bad.length === 0;
        console.log(
            `${ok ? "ok  " : "FAIL"} ${name}: ${during.length} frames during the move, fog ${(100 * min).toFixed(1)}% at` +
                ` least, ${(100 * baseline).toFixed(1)}% before/after, ${bad.length} frames under ${(100 * bar).toFixed(1)}%` +
                (moved ? "" : "; the camera never moved") +
                (baseline > FLOOR ? "" : "; no fog in view before or after"),
        );
        return ok;
    } finally {
        await page.close();
    }
}

const b = await browser();
let failed = 0;
try {
    for (const name of Object.keys(MOVES)) {
        if (only && !only.includes(name)) continue;
        if (!(await run(b.port, name))) failed++;
    }
} finally {
    b.close();
}
process.exit(failed ? 1 : 0);

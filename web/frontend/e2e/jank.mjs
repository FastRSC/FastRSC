// The world map's jank check: every interaction of the page scripted in headless Chromium, each one's layout shifts
// (the Layout Instability API's, with their sources) and every panel's, popover's and header's box tracked frame by
// frame. A shift or a box that moves or resizes once the interaction's response frame is past fails it: something
// arrived late and did not have its room kept.
//
// usage: node e2e/jank.mjs [--dist <built world page>] [--upstream <the website>] [--out <dir>] [--only <step,…>]
//            [--vp desktop|phone|both] [--views map,world] [--strips] [--shots] [--no-gpu] [--asset-delay <ms>] [--keep]
//            [--staff <the staff account>]
//
// The website is the web JVM over a bake of the Coleslaw conf (the deploy's kimchi), fed by e2e/fakes.py, as the web
// module's E2eHost runs it (its staff account Kestrel, signed in with its Discord), from web/:
//   python3 -I frontend/e2e/fakes.py 48372 1001 kimchi 640 &
//   java --enable-native-access=ALL-UNNAMED -cp "$(cat build/e2e/classpath.txt)" fastrsc.web.E2eHost --dir <scratch> \
//       --bake <bake dir> --serve
// (Gradle's :web:e2eClasspath and :web:frontend:bundleWorld build what these read, locally: BUILD_POOL=off). The page is served from --dist
// (bundleWorld's target/pages/world/) at /map, with /api, /c and the websocket proxied to --upstream, which is only
// ever sent reads (and the logout's post); --dist live serves the upstream's own page.
// Exits 1 when a step fails; a report (report.json) and, with --strips, frame strips of failing steps go to --out, and
// with --shots each step's page once it has settled.
import http from "node:http";
import https from "node:https";
import net from "node:net";
import tls from "node:tls";
import {createReadStream, existsSync, mkdirSync, statSync, writeFileSync} from "node:fs";
import {execFileSync} from "node:child_process";
import {extname, join, normalize, resolve} from "node:path";
import {pathToFileURL} from "node:url";
import {RENDERER} from "../renderer.ts";

// The libraries' browser helper, from the rsc-map-renderer checkout (renderer.ts).
const {launch, Page, sleep, VIEWPORTS} = await import(pathToFileURL(`${RENDERER}/live-map-web/e2e/cdp.mjs`).href);

const args = process.argv.slice(2);
const opt = (name, dflt) => {
    const i = args.indexOf(name);
    return i >= 0 ? args[i + 1] : dflt;
};
const flag = (name) => args.includes(name);
// "live": the upstream's own page, everything proxied, and nothing but reads sent (no login, no staff steps).
const LIVE = opt("--dist", "target/pages/world") === "live";
const DIST = resolve(opt("--dist", "target/pages/world"));
// Where the website serves the world map's page (WebMain.PAGES).
const PAGE = "/map";
const UPSTREAM = new URL(opt("--upstream", "http://127.0.0.1:48371"));
const OUT = resolve(opt("--out", "target/jank"));
const ONLY = opt("--only", null)?.split(",") ?? null;
// The staff account E2eHost's Discord grants as.
const STAFF = opt("--staff", "Kestrel");
const VPS = {both: ["desktop", "phone"], desktop: ["desktop"], phone: ["phone"]}[opt("--vp", "both")];
const STRIPS = flag("--strips");
const SHOTS = flag("--shots");
// Strips of the steps that pass too, of the start panel's column (a card's).
const KEEP = flag("--keep");
// The sprite atlases held back this long, as a far service's are: a portrait or an icon then comes after its card.
const ASSET_DELAY_MS = Number(opt("--asset-delay", "0"));
const SLOW_ASSETS = /\/(npc-atlas|item-atlas|object-previews|player-layers\/)/;
const VIEWS = opt("--views", "map,world").split(",");
// The world the page is opened on; 0 for none named (a live service's own first).
const WORLD = Number(opt("--world", "1001"));
// The tile the camera starts on, and what the fake feed keeps still about it (fakes.py).
const HOME = {x: 122, z: 648};
const NPC_A = {x: 124, z: 644};
const NPC_B = {x: 118, z: 642};
const PLAYER = {x: 128, z: 646};
const ITEM = {x: 127, z: 652};
// The fakes' row of NPCs whose sprites and texts differ most.
const SWITCH_NPCS = [
    ["rat", {x: 118, z: 639}],
    ["chicken", {x: 116, z: 639}],
    ["king-black-dragon", {x: 120, z: 639}],
    ["giant", {x: 124, z: 639}],
    ["long-examine", {x: 128, z: 639}],
    ["long-name", {x: 134, z: 639}],
    ["rat-again", {x: 118, z: 639}],
];
const PILE = {x: 121, z: 646};
// The fakes' live scenery (fakes.py): a fire south-west of the square, away from the tiles the other steps pick, lit and
// burnt out, the baked doorframe north-east of it closed and opened again, each half of a 12-tick cycle, and a fire in
// the wilderness that only staff are sent.
const FIRE = [110, 660];
const WILD_FIRE = [221, 301];
const DOOR_EDGE = [132, 641];
const SCENERY_CYCLE_MS = 12 * 640;
const OBJECT_A = {x: 125, z: 646};
const OBJECT_B = {x: 116, z: 641};
const BOUNDARY = {x: 120, z: 655};
// A ladder up from the ground floor, and an NPC the fakes keep still beside it.
const LADDER = {x: 118, z: 655, id: 5, dir: 0};
const NPC_BY_LADDER = {x: 119, z: 650};
// The Legends' Guild hall: its doors, crossed from either side, and the stairs beside them.
const HALL_DOOR = {x: 512, z: 540};
const HALL_STAIRS = {x: 515, z: 538};
const HALL_VIEW = {x: 514, z: 542};
// What a run against a live service leaves out: what needs a login, and cards of what the fakes put on the map.
const LIVE_SKIPS =
    /^(card|load-card|staff|login|chat|players|account|logout|load-staff|load-fog|fog-tune|follow-(npc|player|pile))/;
// How long after its input an interaction's own response may take: its first frames. Past it, a change is late.
const RESPONSE_MS = 150;
// A step passes with no late shift at all, or one under this whose reason is given in ALLOWED.
const TOLERANCE = 0.01;
const ALLOWED = {};
// Motion that is the content's own, not a late arrival: a chat line coming in scrolls the lines before it up the log.
// Reported apart, never failing a step.
const OWN_MOTION = [/\.rsc-chat-rows( > |$)/];

mkdirSync(OUT, {recursive: true});

// --- The page and its proxy -----------------------------------------------------------------------------------------

const TYPES = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript",
    ".css": "text/css",
    ".json": "application/json",
    ".png": "image/png",
    ".webp": "image/webp",
    ".svg": "image/svg+xml",
    ".wasm": "application/wasm",
    ".woff2": "font/woff2",
    ".ttf": "font/ttf",
};

function serve() {
    const forward = (req, res) => {
        if (ASSET_DELAY_MS > 0 && SLOW_ASSETS.test(req.url)) {
            setTimeout(() => send(req, res), ASSET_DELAY_MS);
            return;
        }
        send(req, res);
    };
    const send = (req, res) => {
        const writes = LIVE ? [] : ["/api/auth/logout"];
        if (req.method !== "GET" && req.method !== "HEAD" && !writes.some((w) => req.url.startsWith(w))) {
            res.writeHead(403).end("reads only");
            return;
        }
        const secure = UPSTREAM.protocol === "https:";
        const up = (secure ? https : http).request(
            {
                hostname: UPSTREAM.hostname,
                port: UPSTREAM.port || (secure ? 443 : 80),
                path: req.url,
                method: req.method,
                headers: {
                    ...req.headers,
                    host: UPSTREAM.host,
                    ...(req.headers.origin ? {origin: UPSTREAM.origin} : {}),
                },
            },
            (ur) => {
                res.writeHead(ur.statusCode ?? 502, ur.headers);
                ur.pipe(res);
            },
        );
        up.on("error", (e) => res.writeHead(502).end(String(e)));
        req.pipe(up);
    };
    const server = http.createServer((req, res) => {
        const path = new URL(req.url, "http://x").pathname;
        if (LIVE || (path !== PAGE && !path.startsWith(`${PAGE}/`))) return forward(req, res);
        const rel = normalize(decodeURIComponent(path.slice(PAGE.length))).replace(/^(\.\.[/\\])+/, "");
        let file = join(DIST, rel);
        if (rel === "" || rel === "/" || !existsSync(file) || !statSync(file).isFile()) {
            if (extname(rel) !== "") return forward(req, res);
            file = join(DIST, "index.html");
        }
        res.writeHead(200, {"content-type": TYPES[extname(file)] ?? "application/octet-stream"});
        createReadStream(file).pipe(res);
    });
    server.on("upgrade", (req, socket, head) => {
        const secure = UPSTREAM.protocol === "https:";
        const port = Number(UPSTREAM.port || (secure ? 443 : 80));
        const connect = (ready) =>
            secure
                ? tls.connect({host: UPSTREAM.hostname, port, servername: UPSTREAM.hostname}, ready)
                : net.connect(port, UPSTREAM.hostname, ready);
        const up = connect(() => {
            const lines = [`${req.method} ${req.url} HTTP/1.1`];
            for (let i = 0; i < req.rawHeaders.length; i += 2) {
                const k = req.rawHeaders[i].toLowerCase();
                const v = k === "host" ? UPSTREAM.host : k === "origin" ? UPSTREAM.origin : req.rawHeaders[i + 1];
                lines.push(`${req.rawHeaders[i]}: ${v}`);
            }
            up.write(lines.join("\r\n") + "\r\n\r\n");
            if (head?.length) up.write(head);
            up.pipe(socket);
            socket.pipe(up);
        });
        const end = () => {
            up.destroy();
            socket.destroy();
        };
        up.on("error", end);
        socket.on("error", end);
    });
    return new Promise((res) => server.listen(0, "127.0.0.1", () => res(server)));
}

// --- What runs in the page ------------------------------------------------------------------------------------------

// The boxes followed frame by frame: panels, popovers, headers, the bars and what sits in them.
const WATCH = [
    "[data-control]",
    ".panel",
    ".panel-head",
    ".insp-hero",
    ".insp-hero .portrait",
    ".insp-tabs",
    ".ov-tip",
    ".topbar > *",
    ".r-bottom > *",
    ".rail-group",
    ".rsc-chat-bar",
    ".rsc-chat-tabs > *",
    ".tick-graph header",
    ".tick-graph-read",
    ".sheet",
    ".toast",
].join(",");

const RECORDER = `(() => {
    if (window.__jank) return;
    const J = {shifts: [], boxes: [], seen: new Map()};
    window.__jank = J;
    const describe = (n) => {
        let el = n && n.nodeType === 3 ? n.parentElement : n;
        if (!el || !el.tagName) return "?";
        const parts = [];
        for (let e = el, i = 0; e && e !== document.body && i < 4; e = e.parentElement, i++) {
            let s = e.tagName.toLowerCase();
            const dc = e.getAttribute("data-control");
            if (dc) s += "[data-control=" + dc + "]";
            else if (e.id) s += "#" + e.id;
            else if (e.classList.length) s += "." + [...e.classList].slice(0, 2).join(".");
            parts.unshift(s);
            if (dc || e.id) break;
        }
        return parts.join(" > ");
    };
    const R = (r) => [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)];
    new PerformanceObserver((l) => {
        for (const e of l.getEntries()) {
            J.shifts.push({t: e.startTime, value: e.value, recent: e.hadRecentInput,
                sources: (e.sources || []).map((s) => ({node: describe(s.node), from: R(s.previousRect), to: R(s.currentRect)}))});
        }
    }).observe({type: "layout-shift", buffered: true});
    const loop = () => {
        requestAnimationFrame(loop);
        const now = performance.now();
        const moving = document.getAnimations().filter((a) => a.playState === "running")
            .map((a) => a.effect && a.effect.target).filter(Boolean);
        for (const el of document.querySelectorAll(${JSON.stringify(WATCH)})) {
            const r = el.getBoundingClientRect();
            // Unseen (laid out, not shown) is not yet there: its box counts from when it shows.
            if ((r.width === 0 && r.height === 0) || getComputedStyle(el).visibility === "hidden") {
                J.seen.delete(el);
                continue;
            }
            // Moves of a whole pixel or more: a box's size rounded up to the pixel is not a move.
            const box = [r.left, r.top, r.width, r.height];
            const prev = J.seen.get(el);
            if (!prev) {
                J.seen.set(el, {box, first: now, key: describe(el)});
                continue;
            }
            const animating = moving.some((t) => t === el || (t.contains && t.contains(el)));
            if (box.some((v, i) => Math.abs(v - prev.box[i]) >= 1)) {
                if (!animating) {
                    J.boxes.push({t: now, key: prev.key, from: prev.box.map(Math.round), to: box.map(Math.round),
                        age: now - prev.first});
                }
                prev.box = box;
            }
        }
        for (const el of J.seen.keys()) if (!el.isConnected) J.seen.delete(el);
    };
    requestAnimationFrame(loop);
    // When the page last handled an input: its own response is measured from there, however long the main thread
    // took to get to it.
    // A busy main thread (the 3D view's frames) may draw the response some frames on: its second frame after the input
    // is the response's still.
    // A drag is input for as long as it moves.
    addEventListener("pointermove", (e) => {
        if (e.buttons) J.input = performance.now();
    }, true);
    for (const type of ["pointerdown", "click", "keydown", "input", "touchstart"]) {
        addEventListener(type, () => {
            const at = (J.input = performance.now());
            requestAnimationFrame(() => requestAnimationFrame(() => {
                if (J.input === at) J.drawn = performance.now();
            }));
        }, true);
    }
})();`;

// --- Steps ----------------------------------------------------------------------------------------------------------

const results = [];

/** The page's tile under (x, y), by the pointer's readout; null off the map. */
async function tileAt(page, x, y) {
    await page.move(x, y);
    await sleep(70);
    const t = await page.eval(`document.querySelector('[data-control=coords]')?.textContent ?? ''`);
    // The 2D map's "x 122 z 648 · …", the 3D view's "tile 122,648 · …".
    const m = /x (\d+) z (\d+)|tile (\d+),(\d+)/.exec(t);
    return m ? {x: Number(m[1] ?? m[3]), z: Number(m[2] ?? m[4])} : null;
}

/** A page point over tile `t`, found by the pointer's readout, near the middle of the tile. */
async function pointOf(page, t) {
    const vp = await page.eval(`[innerWidth, innerHeight]`);
    let p = {x: vp[0] / 2, y: vp[1] / 2};
    let good = p;
    for (let i = 0; i < 16; i++) {
        let at = await tileAt(page, p.x, p.y);
        // Over a panel, off the map: back halfway to the last point on it.
        for (let k = 0; !at && k < 6; k++) {
            p = {x: (p.x + good.x) / 2, y: (p.y + good.y) / 2};
            at = await tileAt(page, p.x, p.y);
        }
        if (!at) throw new Error(`no tile under ${p.x},${p.y}`);
        good = p;
        if (at.x === t.x && at.z === t.z) break;
        // Wider than a tile, so each probe lands on another, however near the camera.
        const d = 100;
        const ax = await tileAt(page, p.x + d, p.y);
        const ay = await tileAt(page, p.x, p.y + d);
        if (!ax || !ay) {
            p = {x: p.x + (ax ? 0 : -d), y: p.y + (ay ? 0 : -d)};
            continue;
        }
        // Tiles per pixel, both ways; then the pixel step to the target, solved.
        const a = (ax.x - at.x) / d,
            b = (ay.x - at.x) / d,
            c = (ax.z - at.z) / d,
            e = (ay.z - at.z) / d;
        const det = a * e - b * c;
        const dx = t.x - at.x,
            dz = t.z - at.z;
        if (Math.abs(det) < 1e-6) {
            p = {x: p.x + Math.sign(dx) * 10, y: p.y + Math.sign(dz) * 10};
            continue;
        }
        p = {x: p.x + (e * dx - b * dz) / det, y: p.y + (a * dz - c * dx) / det};
    }
    const found = await tileAt(page, p.x, p.y);
    if (found?.x !== t.x || found?.z !== t.z) throw new Error(`tile ${t.x},${t.z} not found: ${JSON.stringify(found)}`);
    // The tile's middle: halfway between where it ends, both ways.
    const edge = async (sx, sy) => {
        let k = 0;
        for (; k < 80; k += 3) {
            const at = await tileAt(page, p.x + sx * k, p.y + sy * k);
            if (!at || at.x !== t.x || at.z !== t.z) break;
        }
        return k;
    };
    const [l, r, u, d] = [await edge(-1, 0), await edge(1, 0), await edge(0, -1), await edge(0, 1)];
    return {x: p.x + (r - l) / 2, y: p.y + (d - u) / 2};
}

/**
 * Runs one step: `act`, then `settle` ms of the page left alone; what moved, and when, is recorded. Its response is
 * what changes within RESPONSE_MS of the page handling its input, or, for `network`, of its first change (the answer
 * to a request it sent); a load's is nothing: everything after it starts counts. With `sameBox`, the element it names
 * must also keep its box through the step, response and all (a card's tab switch never resizes the card).
 */
async function step(
    page,
    ctx,
    name,
    act,
    {settle = 2500, load = false, prep = null, network = false, sameBox = null} = {},
) {
    const id = `${ctx.vp}-${ctx.view}-${name}`;
    if ((ONLY && !ONLY.some((o) => id.includes(o))) || (LIVE && LIVE_SKIPS.test(name))) {
        // A load left out still loads: the steps after it start from it.
        if (load) await act(null);
        return;
    }
    let input;
    try {
        input = prep ? await prep() : null;
    } catch (e) {
        console.log(`${id}: the step could not run: ${e.message}`);
        results.push({id, error: e.message});
        return;
    }
    const t0 = load ? 0 : await page.eval(`performance.now()`);
    // Its box, and its content's height: a card held at the window's height by its scroller still must not change.
    const boxOf = (sel) =>
        page.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); const b = e?.getBoundingClientRect();
            return b ? [b.left, b.top, b.width, b.height, e.scrollHeight].map(Math.round) : null; })()`);
    const boxBefore = sameBox ? await boxOf(sameBox) : null;
    const shots = [];
    // A load's frames are its page's once it is up, not the one it navigates from.
    let shooting = STRIPS && !load;
    const shooter = (async () => {
        const at = [0, 80, 160, 320, 640, 1200, 2000];
        const start = Date.now();
        for (const ms of at) {
            if (!shooting) break;
            const wait = ms - (Date.now() - start);
            if (wait > 0) await sleep(wait);
            const f = join(OUT, `${id}-${ms}.png`);
            await page.screenshot(f).catch(() => null);
            shots.push({ms, f});
        }
    })();
    try {
        await act(input);
    } catch (e) {
        console.log(`${id}: the step could not run: ${e.message}`);
        await page.screenshot(join(OUT, `${id}-error.png`)).catch(() => null);
        shooting = false;
        await shooter;
        results.push({id, error: e.message});
        return;
    }
    await sleep(settle);
    shooting = false;
    await shooter;
    if (SHOTS) await page.screenshot(join(OUT, `${id}.png`)).catch(() => null);
    const got = await page.eval(`(() => {
        const t0 = ${t0};
        return {shifts: __jank.shifts.filter((s) => s.t >= t0), boxes: __jank.boxes.filter((b) => b.t >= t0),
            input: Math.max(t0, __jank.input ?? 0), drawn: __jank.drawn ?? 0};
    })()`);
    const card = await page.eval(
        `document.querySelector('[data-control=inspector]')?.innerText.slice(0, 60).replace(/\\n/g, " / ") ?? ""`,
    );
    const first = Math.min(...got.shifts.map((x) => x.t), ...got.boxes.map((b) => b.t), Infinity);
    const lateAt = load
        ? t0
        : network && first < Infinity
          ? first + RESPONSE_MS
          : Math.max(got.input + RESPONSE_MS, got.drawn >= got.input ? got.drawn : 0);
    const own = (s) => s.sources.length > 0 && s.sources.every((q) => OWN_MOTION.some((m) => m.test(q.node)));
    const log = got.shifts.filter((s) => s.t > lateAt && own(s));
    const late = got.shifts.filter((s) => s.t > lateAt && !own(s));
    const response = got.shifts.filter((s) => s.t <= lateAt);
    const lateBoxes = got.boxes.filter((b) => b.t > lateAt && b.age > RESPONSE_MS);
    const score = late.reduce((a, s) => a + s.value, 0);
    const boxAfter = sameBox ? await boxOf(sameBox) : null;
    const boxKept = !sameBox || (boxBefore != null && JSON.stringify(boxBefore) === JSON.stringify(boxAfter));
    // The card is one width whatever it shows: from one pick to the next, as from its first frame to its last.
    const cardW = await page.eval(
        `document.querySelector('[data-control=inspector]')?.getBoundingClientRect().width ?? null`,
    );
    const resized = got.boxes.filter((b) => b.key === "section[data-control=inspector]" && b.from[2] !== b.to[2]);
    if (cardW != null) ctx.cardWidth ??= cardW;
    const widthOff = cardW != null && Math.abs(cardW - ctx.cardWidth) >= 1;
    const pass =
        boxKept &&
        !widthOff &&
        resized.length === 0 &&
        (score === 0 ? lateBoxes.length === 0 : score < TOLERANCE && ALLOWED[name] != null);
    const r = {
        id,
        pass,
        card,
        late: +score.toFixed(4),
        response: +response.reduce((a, s) => a + s.value, 0).toFixed(4),
        log: +log.reduce((a, s) => a + s.value, 0).toFixed(4),
        sources: [...new Set(late.flatMap((s) => s.sources.map((q) => q.node)))].slice(0, 8),
        boxes: dedupe(lateBoxes),
        shifts: late,
        resized: boxKept ? null : {from: boxBefore, to: boxAfter},
        cardWidth: cardW,
        widened: dedupe(resized),
    };
    results.push(r);
    console.log(
        `${pass ? "ok  " : "FAIL"} ${id.padEnd(34)} late ${r.late.toFixed(4)}  response ${r.response.toFixed(4)}  [${card}]` +
            (r.sources.length ? `\n       shifted: ${r.sources.join(" | ")}` : "") +
            (r.boxes.length
                ? `\n       moved:   ${r.boxes.map((b) => `${b.key} ${b.from}→${b.to}`).join(" | ")}`
                : "") +
            (boxKept ? "" : `\n       resized: ${sameBox} ${boxBefore}→${boxAfter}`) +
            (widthOff ? `\n       card ${Math.round(cardW)} px wide, the first ${Math.round(ctx.cardWidth)}` : "") +
            (resized.length ? `\n       card width: ${resized.map((b) => `${b.from[2]}→${b.to[2]}`).join(", ")}` : ""),
    );
    if ((!pass || KEEP) && STRIPS && shots.length > 0) strip(id, shots, late, lateBoxes);
    else for (const s of shots) execFileSync("rm", ["-f", s.f]);
}

function dedupe(boxes) {
    const by = new Map();
    for (const b of boxes) {
        const k = b.key;
        if (!by.has(k)) by.set(k, {key: k, from: b.from, to: b.to, n: 0, at: Math.round(b.age), via: []});
        const e = by.get(k);
        e.to = b.to;
        e.n++;
        if (e.via.length < 6) e.via.push(b.to);
    }
    return [...by.values()].slice(0, 10);
}

/** The step's frames side by side, cropped to where it moved. */
function strip(id, shots, late, boxes) {
    const rects = [
        ...late.flatMap((s) => s.sources.flatMap((q) => [q.from, q.to])),
        ...boxes.flatMap((b) => [b.from, b.to]),
    ].filter((r) => r && r[2] > 0 && r[3] > 0);
    if (rects.length === 0) rects.push([0, 48, 420, 600]);
    const x0 = Math.max(0, Math.min(...rects.map((r) => r[0])) - 24);
    const y0 = Math.max(0, Math.min(...rects.map((r) => r[1])) - 24);
    const x1 = Math.max(...rects.map((r) => r[0] + r[2])) + 24;
    const y1 = Math.max(...rects.map((r) => r[1] + r[3])) + 24;
    const py = `
import sys
from PIL import Image, ImageDraw
files = sys.argv[3:]
scale = float(sys.argv[2])
box = [int(v) for v in sys.argv[1].split(",")]
crops = []
for f in files:
    im = Image.open(f.split("@")[0])
    c = im.crop(tuple(int(v * scale) for v in box))
    d = ImageDraw.Draw(c)
    d.rectangle((0, 0, 70, 16), fill=(0, 0, 0))
    d.text((3, 2), f.split("@")[1] + " ms", fill=(255, 255, 0))
    crops.append(c)
w = sum(c.width for c in crops) + 4 * (len(crops) - 1)
out = Image.new("RGB", (w, max(c.height for c in crops)), (255, 0, 255))
x = 0
for c in crops:
    out.paste(c, (x, 0))
    x += c.width + 4
out.save(sys.argv[3].split("@")[0].rsplit("-", 1)[0] + "-strip.png")
`;
    const scale = id.startsWith("phone") ? VIEWPORTS.phone.deviceScaleFactor : VIEWPORTS.desktop.deviceScaleFactor;
    try {
        execFileSync("python3", [
            "-I",
            "-c",
            py,
            `${x0},${y0},${x1},${y1}`,
            String(scale),
            ...shots.map((s) => `${s.f}@${s.ms}`),
        ]);
        for (const s of shots) execFileSync("rm", ["-f", s.f]);
    } catch (e) {
        console.log(`${id}: no strip: ${e.message}`);
    }
}

const click = (page, sel) =>
    page.eval(
        `(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) throw new Error("no ${sel.replace(/"/g, "")}"); e.click(); })()`,
    );
const centre = async (page, sel) => {
    const r = await page.eval(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null;
        const b = e.getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2]; })()`);
    if (!r) throw new Error(`no ${sel}`);
    return {x: r[0], y: r[1]};
};
const hover = async (page, sel) => {
    const p = await centre(page, sel);
    await page.move(p.x, p.y);
};

// Signs in as `user` with E2eHost's Discord: the sign-in begun on the page's address, the provider's authorization page
// granting as them and answering the callback's path (its `path` form), which the page then takes on its own address.
async function login(page, user) {
    if (LIVE) return;
    const base = await page.eval("location.origin");
    const at = async (to, ready) => {
        await page.navigate(to);
        for (let i = 0; i < 120 && !(await page.eval(ready).catch(() => false)); i++) await sleep(250);
    };
    await at(
        `${base}/api/auth/oauth/discord/start?return=/`,
        "location.pathname === '/authorize' && document.readyState === 'complete'",
    );
    const authorize = await page.eval("location.href");
    await at(`${authorize}&as=${encodeURIComponent(user)}&path`, "document.body?.innerText.startsWith('/') === true");
    const back = (await page.eval("document.body.innerText")).trim();
    await at(`${base}${back}`, `location.origin === ${JSON.stringify(base)}`);
    if (!(await page.eval("fetch('/api/auth/status').then((r) => r.json()).then((j) => j.authed)"))) {
        throw new Error(`login ${user}: not signed in`);
    }
}
async function logout(page) {
    if (LIVE) return;
    await page.eval(`fetch('/api/auth/logout', {method: 'POST'}).then((r) => r.status)`).catch(() => null);
    await page.send("Network.clearBrowserCookies");
}

function url(base, view, extra = "", at = HOME) {
    const cam = view === "world" ? `&zoom=14&yaw=0&pitch=55` : `&zoom=24`;
    return `${base}${PAGE}?${WORLD ? `world=${WORLD}&` : ""}tab=${view === "world" ? "world" : "map"}&floor=ground&x=${at.x + 0.5}&z=${at.z + 0.5}${cam}${extra}`;
}

async function ready(page, view) {
    await page.waitFor(
        view === "world" ? "window.__mapReady != null" : "document.querySelector('.leaflet-container') != null",
        {
            timeoutMs: 90000,
        },
    );
    // The fakes' players are in; a live world's may all be out of the public's sight.
    await page.waitFor(`window.__mapPlaces != null && (${LIVE} || window.__mapPlaces().players.length > 0)`, {
        timeoutMs: 30000,
    });
    if (LIVE) await sleep(3000);
}

/** An expression for the search's group of results of `kind` (npc, object…). */
const GROUP_OF = (kind) => `[...document.querySelectorAll('[data-control=search-results] .wsearch-group')]
    .find((e) => e.querySelector('.wsearch-kind')?.textContent.toLowerCase() === ${JSON.stringify(kind)})`;

/** The search's results for `query`, its group of `kind` unfolded. */
async function searchFor(page, query, kind) {
    await page.eval(
        `(() => { const i = document.querySelector('[data-control=search-field] input'); i.focus(); i.select(); })()`,
    );
    await page.key("Backspace", "Backspace", 8);
    await page.type(query);
    await sleep(1500);
    const found = await page.eval(`(() => {
        const g = ${GROUP_OF(kind)};
        if (g && g.querySelector('.wsearch-caret')?.textContent === '▸') g.click();
        return g != null;
    })()`);
    if (!found) throw new Error(`no ${kind} for "${query}"`);
    await sleep(500);
}

/** A step's options to click tile `t`: where is found before the step's clock starts. */
function at(page, t, settle = 2500) {
    return {
        prep: async () => {
            try {
                return await pointOf(page, t);
            } catch {
                // Under the open card: closed, and looked for again.
                await page.key("Escape", "Escape", 27);
                await sleep(600);
                return pointOf(page, t);
            }
        },
        settle,
    };
}
const clickAt = (page) => (p) => page.click(p.x, p.y);

/** Where the camera looks and the floor it shows, as the page writes them into its address. */
const cameraNow = (page) =>
    page.eval(`(() => {
        dispatchEvent(new Event("map:flush-url"));
        const p = new URLSearchParams(location.search);
        return {x: Number(p.get("x")), z: Number(p.get("z")), floor: p.get("floor")};
    })()`);

/**
 * Turns on the card's follow, then waits for the camera to come to `t` (a tile, the floor's own z) on `floor`, the
 * control to say it follows, and both to stay so; throws when they do not.
 */
async function followTo(page, t, floor) {
    // With the pointer, as a person's goes to the control: off the map, where it would hover what the camera moves.
    const at = await centre(page, "[data-control=inspector] .follow-toggle");
    await page.click(at.x, at.y);
    const on = async () => {
        const c = await cameraNow(page);
        const pressed = await page.eval(
            `document.querySelector("[data-control=inspector] .follow-toggle")?.getAttribute("aria-pressed")`,
        );
        const near = Math.abs(c.x - (t.x + 0.5)) <= 1.5 && Math.abs(c.z - (t.z + 0.5)) <= 1.5;
        return {ok: near && c.floor === floor && pressed === "true", c, pressed};
    };
    const end = Date.now() + 6000;
    let s = await on();
    while (!s.ok && Date.now() < end) {
        await sleep(200);
        s = await on();
    }
    if (s.ok) {
        await sleep(1500);
        s = await on();
        if (!s.ok) throw new Error(`the follow let go: ${JSON.stringify(s)}`);
        return;
    }
    throw new Error(`no follow to ${t.x},${t.z} on ${floor}: ${JSON.stringify(s)}`);
}

/** The card of a thing's ways on that floats over the map, as [left, top, right, bottom]; null while none shows. */
const routeCardBox = (page) =>
    page.eval(`(() => {
        const e = document.querySelector("[data-control=route-card]");
        const b = e?.getBoundingClientRect();
        return b && b.width > 0 && getComputedStyle(e).visibility !== "hidden" ? [b.left, b.top, b.right, b.bottom] : null;
    })()`);

/**
 * Clicks `p`, on a thing with ways on, then checks their card opens beside it and clear of it, and stays where it is
 * as the pointer goes away over the map; throws when it does not.
 */
async function routeCardAt(page, p) {
    await page.click(p.x, p.y);
    let box = null;
    for (let i = 0; i < 20 && !box; i++) {
        await sleep(50);
        box = await routeCardBox(page);
    }
    if (!box) throw new Error("no card of ways on");
    const [l, t, r, b] = box;
    if (p.x >= l && p.x <= r && p.y >= t && p.y <= b) throw new Error(`the card covers what was clicked: ${box}`);
    const gap = Math.max(l - p.x, p.x - r, t - p.y, p.y - b);
    if (gap > 160) throw new Error(`the card is ${Math.round(gap)} px from the click`);
    // Away from the card, a step at a time, as a pointer goes.
    const away = {x: p.x + (p.x < (l + r) / 2 ? -150 : 150), y: p.y + 80};
    for (let i = 1; i <= 8; i++) {
        await page.move(p.x + ((away.x - p.x) * i) / 8, p.y + ((away.y - p.y) * i) / 8);
        await sleep(40);
    }
    await sleep(500);
    const after = await routeCardBox(page);
    if (!after || after.some((v, i) => Math.abs(v - box[i]) > 1)) {
        throw new Error(`the card moved or closed as the pointer left: ${box} → ${after}`);
    }
}

/** Throws unless the floating card of ways on is gone within a moment. */
async function routeCardGone(page) {
    for (let i = 0; i < 20; i++) {
        if ((await routeCardBox(page)) == null) return;
        await sleep(50);
    }
    throw new Error("the card of ways on stayed");
}

/**
 * The card of a thing's ways on opens on a click by it (scenery, a door, a dot), stays as the pointer goes, and goes
 * on Escape and on a click elsewhere. A side of a door hovered draws and rings that side's dot alone, from the first
 * frame its dot shows.
 */
async function routeCards(page, base, view, ctx) {
    const hall = async () => {
        await page.navigate(url(base, view, "", HALL_VIEW));
        await ready(page, view);
        await sleep(1500);
    };
    await hall();
    await step(page, ctx, "ways-card-scenery", (p) => routeCardAt(page, p), at(page, HALL_STAIRS));
    await step(page, ctx, "ways-card-escape", async () => {
        await page.key("Escape", "Escape", 27);
        await routeCardGone(page);
    });
    await step(page, ctx, "ways-card-door", (p) => routeCardAt(page, p), at(page, HALL_DOOR));
    await step(
        page,
        ctx,
        "ways-card-click-off",
        async (p) => {
            await page.click(p.x, p.y);
            await routeCardGone(page);
        },
        at(page, HALL_VIEW),
    );
    // The door's dot, lit as the pointer comes to its side, clicked where it is drawn.
    await step(page, ctx, "ways-card-dot", (p) => routeCardAt(page, p), {
        prep: async () => {
            const p = await pointOf(page, HALL_DOOR);
            await page.move(p.x, p.y);
            if (view !== "world") return p;
            await sleep(300);
            const dot = await page.eval(`(() => {
                const t = window.__w3dTransports;
                const at = t?.dots.length === 1 ? t.at(t.dots[0]) : null;
                const box = document.querySelector("#world3d-view").getBoundingClientRect();
                return at && {x: box.left + at.x, y: box.top + at.y};
            })()`);
            if (!dot) throw new Error("no dot drawn for the door's side");
            await page.move(dot.x, dot.y);
            return dot;
        },
    });
    await page.key("Escape", "Escape", 27);
    await hall();
    const drawn = view === "world" ? "__w3dTransports" : "__map2dTransports";
    // Every frame's dots drawn and ringed as the pointer comes slowly to one side of the door, checked: before the
    // step's clock starts, as the pointer's readout changes all the way.
    const approach = async (from, to) => {
        await page.eval(`(() => {
            const seen = (window.__sideFrames = []);
            const each = () => {
                if (window.__sideFrames !== seen) return;
                const t = window.${drawn};
                seen.push(JSON.stringify(t ? {dots: t.dots, ringed: t.ringed} : null));
                requestAnimationFrame(each);
            };
            requestAnimationFrame(each);
        })()`);
        for (let i = 1; i <= 20; i++) {
            await page.move(from.x + ((to.x - from.x) * i) / 20, from.y + ((to.y - from.y) * i) / 20);
            await sleep(60);
        }
        await sleep(500);
        const frames = (
            await page.eval(`(() => { const f = window.__sideFrames; window.__sideFrames = null; return f; })()`)
        )
            .map((f) => JSON.parse(f))
            .filter((f) => f && f.dots.length > 0);
        const last = frames.at(-1);
        if (!last || last.dots.length !== 1 || last.ringed.length !== 1) {
            throw new Error(`the side hovered is not drawn alone: ${JSON.stringify(last)}`);
        }
        const side = last.dots[0];
        const off = frames.find((f) => f.dots.length !== 1 || f.dots[0] !== side || f.ringed.some((id) => id !== side));
        if (off) throw new Error(`a frame drew or ringed more than the side hovered: ${JSON.stringify(off)}`);
        return to;
    };
    await step(page, ctx, "ways-door-side", (to) => page.move(to.x + 1, to.y), {
        prep: async () => {
            const to = await pointOf(page, HALL_DOOR);
            const from = await pointOf(page, {x: HALL_DOOR.x, z: HALL_DOOR.z + 3});
            return approach(from, to);
        },
    });
    await page.navigate(url(base, view));
    await ready(page, view);
}

/**
 * Follow on every kind a card offers it for: the camera goes to what is followed and to its floor, and stays there.
 * Each starts a few tiles off it, and ends by being turned off.
 */
async function follows(page, base, view, ctx) {
    const off = (t) => ({x: t.x + 3, z: t.z - 3});
    const stop = () => click(page, "[data-control=inspector] .follow-toggle");
    for (const [name, t] of [
        ["npc", NPC_A],
        ["player", PLAYER],
    ]) {
        await step(page, ctx, `follow-${name}`, () => followTo(page, t, "ground"), {
            prep: async () => {
                await page.navigate(url(base, view, "", off(t)));
                await ready(page, view);
                const p = await pointOf(page, t);
                await page.click(p.x, p.y);
                await sleep(1500);
            },
        });
        await stop().catch(() => null);
    }
    for (const [name, thing, t] of [
        ["pile", `item:${PILE.x},${PILE.z}`, PILE],
        ["object", `object:${OBJECT_A.x},${OBJECT_A.z},131,3`, OBJECT_A],
        ["boundary", `boundary:${BOUNDARY.x},${BOUNDARY.z},1,1`, {x: BOUNDARY.x - 0.5, z: BOUNDARY.z}],
        ["ladder", `object:${LADDER.x},${LADDER.z},${LADDER.id},${LADDER.dir}`, LADDER],
    ]) {
        await step(page, ctx, `follow-${name}`, () => followTo(page, t, "ground"), {
            prep: async () => {
                await page.navigate(url(base, view, `&thing=${thing}`, off(t)));
                await ready(page, view);
                await sleep(1500);
            },
        });
        await stop().catch(() => null);
    }
    // A ladder's way up taken from its card, which shows its landing's floor: the follow comes back to the ladder's.
    // Then an NPC is followed as any other is.
    await step(page, ctx, "follow-ladder-after-climb", () => followTo(page, LADDER, "ground"), {
        prep: async () => {
            await page.navigate(url(base, view, `&thing=object:${LADDER.x},${LADDER.z},${LADDER.id},${LADDER.dir}`));
            await ready(page, view);
            await sleep(1500);
            await click(page, "[data-control=inspector] .route-row");
            await page.waitFor(`new URLSearchParams(location.search).get("floor") === "floor1"`, {timeoutMs: 6000});
        },
    });
    await step(page, ctx, "follow-npc-after", () => followTo(page, NPC_BY_LADDER, "ground"), {
        prep: async () => {
            const p = await pointOf(page, NPC_BY_LADDER);
            await page.click(p.x, p.y);
            await sleep(1500);
        },
    });
    await stop().catch(() => null);
}

/** The compass's centre on the page, and a radius well inside it; null while it is not shown. */
const COMPASS = `(() => {
    const b = document.querySelector(".w3d-compass-hosted canvas, .w3d-compass canvas")?.getBoundingClientRect();
    return b && b.width > 0 ? {x: b.left + b.width / 2, y: b.top + b.height / 2, r: Math.min(b.width, b.height) / 3} : null;
})()`;
const CAMERA_DEGREES = `({yaw: window.__w3d.yaw * 180 / Math.PI, pitch: window.__w3d.pitch * 180 / Math.PI})`;
/** `a` - `b` in degrees, the short way round. */
const turnOf = (a, b) => ((((a - b) % 360) + 540) % 360) - 180;
/** Degrees the camera orbits per pixel of an orbit drag (World3DView's ORBIT_RAD_PER_PX). */
const ORBIT_DEG_PER_PX = (0.008 * 180) / Math.PI;

/** Drags from `from` by `dx` across and `dy` down in even steps: a finger, the mouse's left button or its right. */
async function dragBy(page, from, dx, dy, {touch = false, button = "left"} = {}) {
    const steps = 12;
    const points = Array.from({length: steps + 1}, (_, i) => ({
        x: from.x + (dx * i) / steps,
        y: from.y + (dy * i) / steps,
    }));
    const [first, ...rest] = points;
    const last = rest[rest.length - 1];
    if (touch) {
        await page.send("Input.dispatchTouchEvent", {type: "touchStart", touchPoints: [first]});
        for (const p of rest) {
            await page.send("Input.dispatchTouchEvent", {type: "touchMove", touchPoints: [p]});
            await sleep(16);
        }
        await page.send("Input.dispatchTouchEvent", {type: "touchEnd", touchPoints: []});
        return;
    }
    const buttons = button === "right" ? 2 : 1;
    await page.move(first.x, first.y);
    await page.mouse("mousePressed", first.x, first.y, {button, buttons});
    for (const p of rest) {
        await page.mouse("mouseMoved", p.x, p.y, {button, buttons});
        await sleep(16);
    }
    await page.mouse("mouseReleased", last.x, last.y, {button});
}

/** The camera's change, in degrees, over `act`, once the compass's ease a click would start is past. */
async function orbitOf(page, act) {
    const before = await page.eval(CAMERA_DEGREES);
    await act();
    await sleep(800);
    const after = await page.eval(CAMERA_DEGREES);
    return {yaw: turnOf(after.yaw, before.yaw), pitch: after.pitch - before.pitch};
}

/** Throws unless `got` is `want` degrees, to half a degree. */
function expectDegrees(what, got, want) {
    if (Math.abs(got - want) > 0.5)
        throw new Error(`${what} turned the view ${got.toFixed(2)}°, not ${want.toFixed(2)}°`);
}

/** A double click or a double tap on the compass. */
async function resetCompass(page, touch) {
    const c = await page.eval(COMPASS);
    if (!c) throw new Error("no compass");
    for (let i = 0; i < 2; i++) {
        if (touch) await page.tap(c.x, c.y);
        else await page.click(c.x, c.y);
        await sleep(120);
    }
}

/**
 * The compass on a page opened with no camera named: dragged, it orbits the view as a right drag on the view does,
 * across for yaw and down for pitch, the click that ends the drag leaving it there; a double click returns the view to
 * the camera the page opened on.
 */
async function compass(page, base, view, ctx, touch) {
    if (view !== "world") return;
    let opened = null;
    await step(
        page,
        ctx,
        "load-compass",
        async () => {
            await page.navigate(`${base}${PAGE}?${WORLD ? `world=${WORLD}&` : ""}tab=world&floor=ground`);
            await ready(page, view);
            await sleep(1000);
            opened = await page.eval(`({...window.__w3d})`);
        },
        {load: true, settle: 2000},
    );
    const ACROSS = 100;
    const DOWN = 40;
    await step(
        page,
        ctx,
        "compass-orbit-yaw",
        async () => {
            const c = await page.eval(COMPASS);
            if (!c) throw new Error("no compass shown");
            const across = await orbitOf(page, () => dragBy(page, c, ACROSS, 0, {touch}));
            expectDegrees(`a drag of ${ACROSS} px across the compass`, across.yaw, -ACROSS * ORBIT_DEG_PER_PX);
            if (touch) return;
            // A right drag as long on the view, the other way, turns it back as far: without the pointer lock it takes,
            // under which a synthetic mouse reports no motion.
            const v = await page.eval(`(() => {
                HTMLElement.prototype.requestPointerLock = undefined;
                return [innerWidth / 2, innerHeight / 2];
            })()`);
            const back = await orbitOf(page, () => dragBy(page, {x: v[0], y: v[1]}, -ACROSS, 0, {button: "right"}));
            expectDegrees(`a right drag of ${ACROSS} px back across the view`, back.yaw, -across.yaw);
        },
        {settle: 1500},
    );
    await step(
        page,
        ctx,
        "compass-orbit-pitch",
        async () => {
            const c = await page.eval(COMPASS);
            if (!c) throw new Error("no compass shown");
            const down = await orbitOf(page, () => dragBy(page, c, 0, DOWN, {touch}));
            expectDegrees(`a drag of ${DOWN} px down the compass`, down.pitch, DOWN * ORBIT_DEG_PER_PX);
            expectDegrees(`a drag of ${DOWN} px down the compass`, down.yaw, 0);
            if (touch) return;
            const v = await page.eval(`[innerWidth / 2, innerHeight / 2]`);
            const back = await orbitOf(page, () => dragBy(page, {x: v[0], y: v[1]}, 0, -DOWN, {button: "right"}));
            expectDegrees(`a right drag of ${DOWN} px back up the view`, back.pitch, -down.pitch);
        },
        {settle: 1500},
    );
    await step(
        page,
        ctx,
        "compass-reset",
        async () => {
            await resetCompass(page, touch);
            await sleep(1500);
            const now = await page.eval(`({...window.__w3d})`);
            const off = (a, b) => Math.abs(a - b);
            if (
                !opened ||
                off(now.yaw, opened.yaw) > 1e-3 ||
                off(now.pitch, opened.pitch) > 1e-3 ||
                off(now.target.x, opened.target.x) > 64 ||
                off(now.target.z, opened.target.z) > 64 ||
                off(now.viewHeightUnits, opened.viewHeightUnits) > 64
            ) {
                throw new Error(
                    `the compass reset to ${JSON.stringify(now)}, the page opened on ${JSON.stringify(opened)}`,
                );
            }
        },
        {settle: 1500},
    );
}

/** Whether the page holds a live row of `cls` (`objects`, `walls`) at the tile. */
const holds = (cls, [x, z]) => `window.__mapPlaces().${cls}.some((o) => o[0] === ${x} && o[1] === ${z})`;

/**
 * The live scenery's steps: the fire lit and burnt out and the door closed and opened, each a step of its own whose
 * response is the feed's, so nothing may move; then a whole cycle watched for the fire in the wilderness, which staff
 * are sent and the public never is.
 */
async function sceneryCycle(page, ctx, staff) {
    // A live service has no fakes' scenery.
    if (LIVE) return;
    for (const [name, cls, tile, there] of [
        ["scenery-fire-lit", "objects", FIRE, true],
        ["scenery-fire-out", "objects", FIRE, false],
        ["scenery-door-closed", "walls", DOOR_EDGE, true],
        ["scenery-door-open", "walls", DOOR_EDGE, false],
    ]) {
        const want = there ? holds(cls, tile) : `!(${holds(cls, tile)})`;
        await step(page, ctx, name, () => page.waitFor(want, {timeoutMs: SCENERY_CYCLE_MS * 2}), {settle: 1500});
    }
    const id = `${ctx.vp}-${ctx.view}-scenery-wilderness-${staff ? "staff" : "public"}`;
    if (ONLY && !ONLY.some((o) => id.includes(o))) return;
    // The fire by the square, which every viewer is sent, shows the scenery reaches the page at all.
    let seen = false;
    let town = false;
    try {
        for (const end = Date.now() + SCENERY_CYCLE_MS + 1000; Date.now() < end && !(seen && town);) {
            seen ||= await page.eval(holds("objects", WILD_FIRE));
            town ||= await page.eval(holds("objects", FIRE));
            await sleep(200);
        }
    } catch (e) {
        console.log(`FAIL ${id.padEnd(34)} the check could not run: ${e.message}`);
        results.push({id, pass: false, error: e.message});
        return;
    }
    const ok = town && seen === staff;
    console.log(
        `${ok ? "ok  " : "FAIL"} ${id.padEnd(34)} ${staff ? "staff are sent" : "the public is never sent"} the fire in the wilderness`,
    );
    results.push({
        id,
        pass: ok,
        error: ok ? undefined : staff ? "no wilderness fire for staff" : "a wilderness fire for the public",
    });
}

async function desktop(page, base, view) {
    const ctx = {vp: "desktop", view};
    await page.emulate(VIEWPORTS.desktop);
    // The page's first load as the public, cold, and as staff.
    await logout(page).catch(() => null);
    // The bare address, no world or camera named.
    await step(
        page,
        ctx,
        "load-bare",
        async () => {
            await page.navigate(`${base}${PAGE}?tab=${view === "world" ? "world" : "map"}`);
            await ready(page, view);
        },
        {load: true, settle: 4000},
    );
    await step(
        page,
        ctx,
        "load-public",
        async () => {
            await page.navigate(url(base, view));
            await ready(page, view);
        },
        {load: true, settle: 4000},
    );
    await sceneryCycle(page, ctx, false);
    await step(page, ctx, "card-npc", clickAt(page), at(page, NPC_A));
    await step(page, ctx, "card-npc-other", clickAt(page), at(page, NPC_B));
    // From one NPC to another of every size of sprite and text: the card keeps its width.
    // The camera over their row (the 3D view's default leaves it under the top bar), a card left open.
    await page.navigate(url(base, view, "", {x: 123, z: 642}));
    await ready(page, view);
    await sleep(1500);
    for (const [name, t] of SWITCH_NPCS) await step(page, ctx, `switch-${name}`, clickAt(page), at(page, t));
    // And across kinds: an NPC, a player, an item, an object.
    await step(page, ctx, "kind-npc", clickAt(page), at(page, NPC_A));
    await step(page, ctx, "kind-player", clickAt(page), at(page, PLAYER));
    if (view === "world") await step(page, ctx, "kind-item", clickAt(page), at(page, ITEM));
    // An object's card and back to an NPC's, from the search: each pans the camera to what it picks.
    for (const [name, query, kind] of [
        ["kind-object", "signpost", "object"],
        ["kind-npc-again", "king black", "npc"],
    ]) {
        await step(page, ctx, name, () => page.eval(`${GROUP_OF(kind)}.nextElementSibling.click()`), {
            prep: () => searchFor(page, query, kind),
        });
    }
    await page.navigate(url(base, view));
    await ready(page, view);
    await step(page, ctx, "card-player", clickAt(page), at(page, PLAYER));
    // The 2D map picks no ground items: its cards open from a link.
    if (view === "world") {
        await step(page, ctx, "card-item", clickAt(page), at(page, ITEM));
        await step(page, ctx, "card-pile", clickAt(page), at(page, PILE));
    } else {
        for (const [name, t] of [
            ["card-item", ITEM],
            ["card-pile", PILE],
        ]) {
            await step(
                page,
                ctx,
                `load-${name}`,
                async () => {
                    await page.navigate(url(base, view, `&thing=item:${t.x},${t.z}`));
                    await ready(page, view);
                },
                {load: true, settle: 3000},
            );
        }
    }
    await step(page, ctx, "card-pile-row", () => click(page, ".insp-pile .pile-row"));
    await step(page, ctx, "card-pile-back", () => click(page, ".insp-back"));
    await step(page, ctx, "card-object", clickAt(page), at(page, OBJECT_A));
    await step(page, ctx, "card-object-other", clickAt(page), at(page, OBJECT_B));
    // Scenery's cards from links, on a fresh page: what their rows are read from not in yet.
    for (const [name, thing] of [
        ["card-scenery", `object:${OBJECT_A.x},${OBJECT_A.z},131,3`],
        ["card-boundary", `boundary:${BOUNDARY.x},${BOUNDARY.z},1,1`],
    ]) {
        await step(
            page,
            ctx,
            `load-${name}`,
            async () => {
                await page.navigate(url(base, view, `&thing=${thing}`));
                await ready(page, view);
            },
            {load: true, settle: 3000},
        );
    }
    await follows(page, base, view, ctx);
    await routeCards(page, base, view, ctx);
    await step(
        page,
        ctx,
        "card-close",
        () => click(page, "[data-control=inspector] .panel-head button[aria-label=close]"),
        {
            // A card to close: the NPC's, unless one is open.
            prep: async () => {
                if (await page.eval(`document.querySelector('[data-control=inspector]') != null`)) return;
                const p = await pointOf(page, NPC_A);
                await page.click(p.x, p.y);
                await sleep(1500);
            },
            settle: 800,
        },
    );
    await step(
        page,
        ctx,
        "search",
        async () => {
            await page.eval(`document.querySelector('[data-control=search-field] input').focus()`);
            await page.type("man");
        },
        {settle: 2000},
    );
    await step(page, ctx, "search-more", () => page.type(" "), {settle: 1500});
    await step(page, ctx, "search-pick", () => click(page, "[data-control=search-results] .wsearch-row"));
    await step(
        page,
        ctx,
        "search-clear",
        async () => {
            await page.eval(
                `(() => { const i = document.querySelector('[data-control=search-field] input'); i.focus(); i.select(); })()`,
            );
            await page.key("Backspace", "Backspace", 8);
        },
        {settle: 1200},
    );
    await step(page, ctx, "search-again", () => page.type("man"), {settle: 2000});
    await step(page, ctx, "search-x", () => click(page, "[data-control=search-field] .clearable-x"), {settle: 1200});
    await page.key("Escape", "Escape", 27);
    await step(page, ctx, "worlds-open", () => click(page, "[data-control=world-button]"), {settle: 2500});
    await step(page, ctx, "worlds-close", () => click(page, "[data-control=world-button]"), {settle: 800});
    await step(page, ctx, "layers-open", () => click(page, "[data-control=layers]"));
    await step(page, ctx, "layers-switch", () => click(page, "[data-control=layers-panel] .switch-row"), {
        settle: 1200,
    });
    await step(page, ctx, "layers-switch-back", () => click(page, "[data-control=layers-panel] .switch-row"), {
        settle: 1200,
    });
    await step(page, ctx, "layers-close", () => click(page, "[data-control=layers]"), {settle: 800});
    await step(page, ctx, "tip-rail", () => hover(page, "[data-control=layers]"), {settle: 1500});
    await compass(page, base, view, ctx, false);
    await page.navigate(url(base, view));
    await ready(page, view);
    await step(
        page,
        ctx,
        "tip-tick-chip",
        async () => {
            await page.eval(`document.querySelector('.tick-graph.open header .btn')?.click()`);
            await sleep(300);
            await hover(page, ".tick-graph.chip");
        },
        {settle: 2500},
    );
    await page.move(5, 400);
    await step(page, ctx, "tick-open", () => click(page, ".tick-graph.chip"), {settle: 3000});
    await step(page, ctx, "tip-tick-counts", () => hover(page, ".tick-graph-title"), {settle: 3000});
    await page.move(5, 400);
    await step(page, ctx, "tick-close", () => click(page, ".tick-graph.open header .btn"), {settle: 2000});
    await step(page, ctx, "tick-reopen", () => click(page, ".tick-graph.chip"), {settle: 2000});
    // Signed in: staff's chat box, the Players panel, a player's card with its tabs, and the log out.
    await login(page, STAFF);
    await page.navigate(url(base, view));
    await ready(page, view);
    await step(page, ctx, "chat-tab", () => click(page, "#chatlog .rsc-tab:not(.sel)"), {settle: 2500});
    await step(page, ctx, "chat-tab-all", () => click(page, "#chatlog .rsc-tab"), {settle: 1500});
    await step(page, ctx, "chat-local", () => click(page, "#chatlog .chat-local"), {settle: 2500});
    await step(page, ctx, "chat-local-off", () => click(page, "#chatlog .chat-local"), {settle: 1500});
    await step(page, ctx, "chat-fold", () => click(page, "#chatlog .rsc-tab.sel"), {settle: 1500});
    await step(page, ctx, "chat-unfold", () => click(page, "#chatlog .rsc-tab-open"), {settle: 2000});
    await step(page, ctx, "players-open", () => click(page, "[data-control=players]"), {settle: 3000});
    await step(page, ctx, "players-close", () => click(page, "[data-control=players]"), {settle: 800});
    await page.navigate(url(base, view));
    await ready(page, view);
    await sleep(1500);
    await step(page, ctx, "staff-card-npc", clickAt(page), at(page, NPC_A));
    await step(page, ctx, "staff-card-player", clickAt(page), at(page, PLAYER, 3500));
    await step(page, ctx, "staff-card-bank", () => click(page, ".insp-tabs .tab:not(.on)"), {
        settle: 2500,
        sameBox: "[data-control=inspector] .panel-body",
    });
    await step(page, ctx, "staff-card-player-tab", () => click(page, ".insp-tabs .tab:not(.on)"), {
        settle: 2000,
        sameBox: "[data-control=inspector] .panel-body",
    });
    await step(page, ctx, "account-open", () => click(page, "[data-control=account]"), {settle: 1200});
    // The user's menu leads to the site's account page, which logs out; here the logout is asked of the site directly.
    await step(
        page,
        ctx,
        "logout",
        async () => {
            await page.eval(
                `fetch("/api/auth/logout", {method: "POST", headers: {"Content-Type": "application/json"}, body: "{}"})`,
            );
            await page.navigate(url(base, view));
            await ready(page, view);
        },
        {settle: 3000, network: true},
    );
    // The page's load as staff, and the fog tuner.
    await login(page, STAFF);
    await step(
        page,
        ctx,
        "load-staff",
        async () => {
            await page.navigate(url(base, view));
            await ready(page, view);
        },
        {load: true, settle: 4000},
    );
    await sceneryCycle(page, ctx, true);
    await step(
        page,
        ctx,
        "load-fog-tune",
        async () => {
            await page.navigate(url(base, view, "&fog-tune"));
            await ready(page, view);
        },
        {load: true, settle: 3000},
    );
    await step(
        page,
        ctx,
        "fog-tune-slide",
        async () => {
            const p = await centre(page, "[data-control=fog-tune] input[type=range]");
            await page.click(p.x + 30, p.y);
            await page.click(p.x - 40, p.y);
        },
        {settle: 1500},
    );
    await logout(page);
}

async function phone(page, base, view) {
    const ctx = {vp: "phone", view};
    await page.emulate(VIEWPORTS.phone);
    await logout(page).catch(() => null);
    // On a phone, a card opens by a tap on the middle of a camera put over what it is of.
    for (const [name, at] of [
        ["card-npc", NPC_A],
        ["card-player", PLAYER],
        ["card-pile", PILE],
        ["card-object", OBJECT_A],
    ]) {
        await step(
            page,
            ctx,
            `load-${name}`,
            async () => {
                await page.navigate(url(base, view, "", at));
                await ready(page, view);
            },
            {load: true, settle: 3000},
        );
        await step(
            page,
            ctx,
            name,
            async () => {
                const vp = await page.eval(`[innerWidth, innerHeight]`);
                await page.tap(vp[0] / 2, vp[1] / 2);
            },
            {settle: 2500},
        );
    }
    await step(page, ctx, "worlds-open", () => click(page, "[data-control=world-button]"), {settle: 2000});
    await step(page, ctx, "worlds-close", () => page.key("Escape", "Escape", 27), {settle: 800});
    await compass(page, base, view, ctx, true);
    await page.navigate(url(base, view));
    await ready(page, view);
    await step(page, ctx, "layers-open", () => click(page, "[data-control=layers]"), {settle: 2000});
    await step(
        page,
        ctx,
        "search",
        async () => {
            await page.eval(`document.querySelector('[data-control=search-field] input').focus()`);
            await page.type("man");
        },
        {settle: 2000},
    );
    await step(page, ctx, "tick-open", () => click(page, ".tick-graph.chip"), {settle: 2500});
    await login(page, STAFF);
    await step(
        page,
        ctx,
        "load-staff",
        async () => {
            await page.navigate(url(base, view, "", PLAYER));
            await ready(page, view);
        },
        {load: true, settle: 4000},
    );
    await step(
        page,
        ctx,
        "staff-card-player",
        async () => {
            const vp = await page.eval(`[innerWidth, innerHeight]`);
            await page.tap(vp[0] / 2, vp[1] / 2);
        },
        {settle: 3500},
    );
    await logout(page);
}

const server = await serve();
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await launch({gpu: !flag("--no-gpu")});
let failed = 0;
try {
    const page = await Page.open(browser);
    await page.addScript(RECORDER);
    // A fresh page each run: nothing stored from a run before (a folded box, a graph left open).
    await page.navigate(`${base}/api/realms`);
    for (const vp of VPS) {
        for (const view of VIEWS) {
            await page.eval(`localStorage.clear()`).catch(() => null);
            if (vp === "desktop") await desktop(page, base, view);
            else await phone(page, base, view);
        }
    }
} finally {
    writeFileSync(join(OUT, "report.json"), JSON.stringify(results, null, 1));
    await browser.close();
    server.close();
}
for (const r of results) if (!r.pass) failed++;
console.log(failed === 0 ? `all ${results.length} steps steady` : `${failed} of ${results.length} steps janky`);
process.exit(failed === 0 ? 0 : 1);

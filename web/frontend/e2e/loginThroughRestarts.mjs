// The page's login state matches the scope its socket is served through restarts of the website, a database that
// cannot be reached, a login status that fails, and a session revoked: at every moment a socket is live, the page
// shows the account control, the staff pill and the staff-only controls exactly when the socket is sent staff's view
// (its `worlds` events carry each world's tick, which only staff are sent), and the login button when it is sent the
// public's; and it shows the notice that the login cannot be checked exactly while its socket's `session` event says so.
//
//   node e2e/loginThroughRestarts.mjs --props <web.properties> [--jar <fastrsc-web.jar>] [--only <step,…>]
//                                     [--control <url>] [--prefix <key prefix>] [--staff <name>]
//
// The script runs the website itself (java -jar, stopped and started again at each restart) over e2e/fakes.py, which
// it runs too, its feed at the port the properties' one world names. The properties are the web module's E2eHost's
// (jank.mjs's, without --serve), which keeps the database and its accounts across the restarts; --control names its
// control port, which cuts the database and mends it (the fakes' /fake/down and /fake/up) and ends every session
// (/fake/revoke). The page is the website's own, through a proxy that answers 502 while the website is down, as a
// tunnel in front of it does, and fails a login status on demand. Kestrel signs in as staff with E2eHost's Discord.
// Exits 1 when a step fails. The browser is as cdp.mjs says.

import {spawn} from "node:child_process";
import {readFileSync} from "node:fs";
import http from "node:http";
import net from "node:net";
import {dirname, resolve} from "node:path";
import {fileURLToPath, pathToFileURL} from "node:url";
import {RENDERER} from "../renderer.ts";

// The libraries' browser helper, from the rsc-map-renderer checkout (renderer.ts).
const {browser, connect, option, sleep} = await import(pathToFileURL(`${RENDERER}/live-map-web/e2e/cdp.mjs`).href);

const args = process.argv.slice(2);
const JAR = resolve(option(args, "--jar", "../build/libs/fastrsc-web.jar"));
const PROPS = resolve(option(args, "--props", "web.properties"));
const ONLY = option(args, "--only", null)?.split(",") ?? null;
const CONTROL = option(args, "--control", "http://127.0.0.1:48373");
const PREFIX = option(args, "--prefix", "map.");
const STAFF = option(args, "--staff", "Kestrel");
const HERE = dirname(fileURLToPath(import.meta.url));

const props = Object.fromEntries(
    readFileSync(PROPS, "utf8")
        .split("\n")
        .map((l) => l.trim())
        .filter((l) => l && !l.startsWith("#") && l.includes("="))
        .map((l) => [l.slice(0, l.indexOf("=")).trim(), l.slice(l.indexOf("=") + 1).trim()])
        .filter(([k]) => k.startsWith(PREFIX))
        .map(([k, v]) => [k.slice(PREFIX.length), v]),
);
const SERVICE_PORT = Number((props.listen ?? "127.0.0.1:43620").split(":").pop());
const REALM = (props.realms ?? "authentic").split(",")[0].trim();
const WORLDS = props[`realm.${REALM}.worlds`] ?? props.worlds;
const [WORLD, FEED] = WORLDS.split(",")[0].trim().split("=");
const FEED_PORT = Number(FEED.split(":").pop());

// --- The fakes, the service and the proxy in front of it ------------------------------------------------------------

const fakes = spawn("python3", ["-I", `${HERE}/fakes.py`, String(FEED_PORT), WORLD, REALM, "640"], {
    stdio: "inherit",
});
const admin = (what) => fetch(`${CONTROL}/fake/${what}`, {method: "POST", body: "{}"});

let service = null;
async function startService() {
    service = spawn("java", ["-Xmx768m", "--enable-native-access=ALL-UNNAMED", "-jar", JAR, PROPS], {
        stdio: ["ignore", "ignore", "inherit"],
    });
    for (let i = 0; i < 240 && service.exitCode == null; i++) {
        const up = await fetch(`http://127.0.0.1:${SERVICE_PORT}/api/realms`).then(
            (r) => r.ok,
            () => false,
        );
        if (up) return;
        await sleep(250);
    }
    throw new Error("the map service never came up");
}
async function stopService() {
    const s = service;
    service = null;
    if (!s || s.exitCode != null) return;
    const gone = new Promise((r) => s.once("exit", r));
    s.kill("SIGTERM");
    await gone;
}

// Login statuses the proxy answers 502 to, as a tunnel does to a request it could not pass on.
let failStatuses = 0;
function proxy() {
    const server = http.createServer((req, res) => {
        if (req.url.startsWith("/api/auth/status") && failStatuses > 0) {
            failStatuses--;
            res.writeHead(502).end("bad gateway");
            return;
        }
        const up = http.request(
            {hostname: "127.0.0.1", port: SERVICE_PORT, path: req.url, method: req.method, headers: req.headers},
            (ur) => {
                res.writeHead(ur.statusCode ?? 502, ur.headers);
                ur.pipe(res);
            },
        );
        up.on("error", () => res.writeHead(502).end("bad gateway"));
        req.pipe(up);
    });
    server.on("upgrade", (req, socket, head) => {
        const up = net.connect(SERVICE_PORT, "127.0.0.1", () => {
            const lines = [`${req.method} ${req.url} HTTP/1.1`];
            for (let i = 0; i < req.rawHeaders.length; i += 2)
                lines.push(`${req.rawHeaders[i]}: ${req.rawHeaders[i + 1]}`);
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
    return new Promise((r) => server.listen(0, "127.0.0.1", () => r(server)));
}

// --- What the page shows, and what its socket is sent ---------------------------------------------------------------

// Each socket the page opens, and of the last one: whether its `worlds` events list staff's view, and its `session`.
const RECORDER = `(() => {
    const E = (window.__e2e = {opened: 0, scope: null, session: null, live: false});
    const Native = window.WebSocket;
    window.WebSocket = class extends Native {
        constructor(...a) {
            super(...a);
            const n = ++E.opened;
            E.scope = null;
            E.session = null;
            E.live = false;
            this.addEventListener("close", () => {
                if (E.opened === n) E.live = false;
            });
            this.addEventListener("message", (ev) => {
                if (typeof ev.data !== "string" || E.opened !== n) return;
                try {
                    const {e, d} = JSON.parse(ev.data);
                    if (e === "worlds") {
                        E.scope = d.some((w) => "tick" in w) ? "staff" : "public";
                        E.live = true;
                    }
                    if (e === "session") E.session = d;
                } catch {
                    // Not an event.
                }
            });
        }
    };
})()`;

const STATE = `(() => ({
    socket: window.__e2e.live ? window.__e2e.scope : null,
    opened: window.__e2e.opened,
    session: window.__e2e.session,
    account: document.querySelector("[data-control=account]") != null,
    login: document.querySelector("[data-control=login]") != null,
    staffPill: document.querySelector("[data-control=account] .pill") != null,
    players: document.querySelector("[data-control=players]") != null,
    notice: [...document.querySelectorAll("[data-control=toast]")].some((t) =>
        t.textContent.includes("Can't check your login"),
    ),
}))()`;

/** What is wrong with `s`: the page's controls against what its live socket is sent; null when they agree. */
function disagreement(s) {
    if (s.socket == null) return null;
    const staff = s.socket === "staff";
    const wrong = [];
    if (s.staffPill !== staff) wrong.push(`staff pill ${s.staffPill ? "shown" : "missing"}`);
    if (s.players !== staff) wrong.push(`players control ${s.players ? "shown" : "missing"}`);
    if (staff && !s.account) wrong.push("no account control");
    if (!staff && s.account && s.staffPill) wrong.push("logged in as staff");
    if (s.session != null && (s.session.authed && s.session.staff) !== staff)
        wrong.push("the hello names another scope");
    if (s.session != null && (s.session.unchecked === true) !== s.notice)
        wrong.push(s.notice ? "the unchecked notice shown for a checked login" : "no notice for an unchecked login");
    return wrong.length ? `the socket is sent ${s.socket}'s view, but ${wrong.join(", ")}` : null;
}

/** Waits for a live socket opened after `after` sockets whose scope is `scope` (any when null), checking the page agrees with every socket meanwhile. */
async function settle(page, ctx, {after = 0, scope = null, timeoutMs = 45000} = {}) {
    const t0 = Date.now();
    let s;
    for (;;) {
        s = await page.evaluate(STATE).catch(() => null);
        if (process.env.E2E_DEBUG) console.log(JSON.stringify(s));
        if (s) {
            const bad = disagreement(s);
            // A socket's events land before the page draws what they say: a frame or two.
            if (bad) {
                await sleep(300);
                const again = await page.evaluate(STATE).catch(() => null);
                const still = again && disagreement(again);
                if (still && again.opened === s.opened) ctx.fail(still);
            }
            if (s.socket != null && s.opened > after && (scope == null || s.socket === scope)) return s;
        }
        if (Date.now() - t0 > timeoutMs) {
            ctx.fail(`no ${scope ?? "live"} socket after ${timeoutMs} ms: ${JSON.stringify(s)}`);
            return s;
        }
        await sleep(200);
    }
}

/** Watches the page for `ms`, failing at any moment its controls disagree with its live socket. */
async function watch(page, ctx, ms) {
    const t0 = Date.now();
    while (Date.now() - t0 < ms) {
        const s = await page.evaluate(STATE).catch(() => null);
        if (process.env.E2E_DEBUG) console.log(JSON.stringify(s));
        const bad = s && disagreement(s);
        if (bad) {
            await sleep(300);
            const again = await page.evaluate(STATE).catch(() => null);
            const still = again && disagreement(again);
            if (still && again.opened === s.opened) {
                ctx.fail(still);
                return;
            }
        }
        await sleep(200);
    }
}

const opened = (page) => page.evaluate("window.__e2e.opened");

// Signs in as STAFF with E2eHost's Discord: the sign-in begun on the page's address, the provider's authorization page
// granting as STAFF and answering the callback's path (its `path` form), which the page then takes on its own address.
async function login(page) {
    const base = await page.evaluate("location.origin");
    const at = async (url, ready) => {
        await page.send("Page.navigate", {url});
        for (let i = 0; i < 120; i++) {
            if (await page.evaluate(ready).catch(() => false)) return;
            await sleep(250);
        }
        throw new Error(`login: ${url} never loaded`);
    };
    await at(
        `${base}/api/auth/oauth/discord/start?return=/`,
        "location.pathname === '/authorize' && document.readyState === 'complete'",
    );
    const authorize = await page.evaluate("location.href");
    await at(
        `${authorize}&as=${encodeURIComponent(STAFF)}&path`,
        "document.readyState === 'complete' && document.body?.innerText.startsWith('/')",
    );
    const back = (await page.evaluate("document.body.innerText")).trim();
    await at(`${base}${back}`, `location.origin === ${JSON.stringify(base)} && document.readyState === 'complete'`);
    if (!(await page.evaluate("fetch('/api/auth/status').then((r) => r.json()).then((j) => j.authed)"))) {
        throw new Error("login: not signed in");
    }
}

async function open(page, base) {
    await page.send("Page.navigate", {url: `${base}/map?world=${WORLD}`});
    for (let i = 0; i < 120; i++) {
        if (
            await page
                .evaluate("window.__e2e != null && document.querySelector('[data-control]') != null")
                .catch(() => false)
        )
            return;
        await sleep(250);
    }
    throw new Error("the page never showed its controls");
}

// --- The steps ------------------------------------------------------------------------------------------------------

const STEPS = {
    // Logged in as staff, the service restarts: the page reconnects as staff.
    async restart(page, ctx) {
        const n = await opened(page);
        await stopService();
        await watch(page, ctx, 2000);
        await startService();
        await settle(page, ctx, {after: n, scope: "staff"});
        await watch(page, ctx, 3000);
    },
    // The website restarts while the database cannot be reached, which comes back a while later: the page never shows
    // staff while it is sent the public's, nor the other way, and ends as staff.
    async "restart-db-down"(page, ctx) {
        const n = await opened(page);
        await admin("down");
        await stopService();
        await startService();
        await watch(page, ctx, 15000);
        await admin("up");
        await settle(page, ctx, {after: n, scope: "staff"});
        await watch(page, ctx, 3000);
    },
    // The page opens while the login status fails at the tunnel: the socket's hello says who is logged in.
    async "status-fails"(page, ctx, base) {
        // More than the page's opening asks: it opens logged out, and only its socket can say otherwise.
        failStatuses = 4;
        await open(page, base);
        await settle(page, ctx, {scope: "staff"});
        await watch(page, ctx, 3000);
        failStatuses = 0;
    },
    // The page opens on a website started while the database cannot be reached, which comes back; the website
    // restarts later.
    async "open-db-down"(page, ctx, base) {
        await admin("down");
        await stopService();
        await startService();
        await open(page, base);
        await watch(page, ctx, 4000);
        await admin("up");
        const n = await opened(page);
        await stopService();
        await startService();
        await settle(page, ctx, {after: n, scope: "staff"});
        await watch(page, ctx, 3000);
    },
    // The session is revoked: the page drops to the public's view, and shows the login button.
    async revoked(page, ctx) {
        await admin("revoke");
        const s = await settle(page, ctx, {scope: "public"});
        if (s && !s.login) ctx.fail("revoked, but the login button is not shown");
        await watch(page, ctx, 3000);
    },
};

const pageProxy = await proxy();
const base = `http://127.0.0.1:${pageProxy.address().port}`;
const b = await browser();
let failed = 0;
try {
    await startService();
    const page = await connect(b.port);
    await page.send("Page.enable");
    await page.send("Page.addScriptToEvaluateOnNewDocument", {source: RECORDER});
    await open(page, base);
    await login(page);
    await open(page, base);
    const ctx0 = {
        fail: (m) => {
            console.log(`FAIL login: ${m}`);
            failed++;
        },
    };
    await settle(page, ctx0, {scope: "staff"});
    for (const [name, step] of Object.entries(STEPS)) {
        if (ONLY && !ONLY.includes(name)) continue;
        const problems = [];
        const ctx = {fail: (m) => problems.push(m)};
        try {
            await step(page, ctx, base);
        } catch (e) {
            problems.push(String(e));
        }
        await admin("up");
        const unique = [...new Set(problems)];
        console.log(`${unique.length ? "FAIL" : "ok  "} ${name}${unique.length ? ": " + unique.join("; ") : ""}`);
        if (unique.length) {
            failed++;
            // The next step starts from a staff login again.
            if (name !== "revoked") {
                await open(page, base);
                await login(page);
                await open(page, base);
            }
        }
    }
} finally {
    b.close();
    await stopService();
    pageProxy.close();
    fakes.kill();
}
process.exit(failed ? 1 : 0);

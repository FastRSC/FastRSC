// What the map's browser checks share: a headless Chromium driven over the DevTools protocol, the map page opened in
// it, and a hook at the end of every animation frame.
//
// CHROMIUM names the browser (default `chromium`), CHROMIUM_FLAGS adds flags to it (`--no-sandbox` in a container,
// `--use-angle=vulkan --enable-gpu` for a GPU); CDP_PORT attaches to a browser already running instead.

import {execFileSync, spawn} from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

export const WIDTH = 1200;
export const HEIGHT = 800;

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** The value of `--name value` in `args`, taken out of it, else `fallback`. */
export function option(args, name, fallback) {
    const i = args.indexOf(name);
    if (i < 0) return fallback;
    const [value] = args.splice(i, 2).slice(1);
    return value;
}

/** Whether `setpriv --pdeathsig` (util-linux) is there to tie a browser's life to this process's. */
const DEATH_SIGNAL = (() => {
    try {
        return (
            process.platform === "linux" &&
            execFileSync("setpriv", ["--help"], {encoding: "utf8"}).includes("--pdeathsig")
        );
    } catch {
        return false;
    }
})();

/** The browsers this process started that are still running, ended when it exits or is told to stop. */
const LIVE = new Set();
process.once("exit", () => LIVE.forEach((c) => c.kill("SIGKILL")));
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
    process.once(signal, () => {
        LIVE.forEach((c) => c.kill("SIGKILL"));
        process.kill(process.pid, signal);
    });
}

/** A browser to drive, with `extra` flags: its DevTools port, and `close`. */
export async function browser(extra = []) {
    if (process.env.CDP_PORT) return {port: Number(process.env.CDP_PORT), close: () => undefined};
    const profile = fs.mkdtempSync(path.join(os.tmpdir(), "map-e2e-"));
    const flags = [...(process.env.CHROMIUM_FLAGS ?? "").split(/\s+/).filter(Boolean), ...extra];
    const command = [
        process.env.CHROMIUM ?? "chromium",
        "--headless=new",
        "--remote-debugging-port=0",
        `--user-data-dir=${profile}`,
        `--window-size=${WIDTH},${HEIGHT}`,
        ...flags,
        "about:blank",
    ];
    // The browser dies with this process however it ends, a SIGKILL or a crash included: else a script that never
    // reaches `close` leaves it running.
    if (DEATH_SIGNAL) command.unshift("setpriv", "--pdeathsig", "KILL", "--");
    const child = spawn(command[0], command.slice(1), {stdio: "ignore"});
    LIVE.add(child);
    child.once("exit", () => LIVE.delete(child));
    const portFile = path.join(profile, "DevToolsActivePort");
    for (let i = 0; i < 100 && !fs.existsSync(portFile); i++) await sleep(100);
    const port = Number(fs.readFileSync(portFile, "utf8").split("\n")[0]);
    return {
        port,
        close: () => {
            child.kill();
            // The browser's helpers may still be writing into the profile as they go.
            try {
                fs.rmSync(profile, {recursive: true, force: true, maxRetries: 5, retryDelay: 200});
            } catch {
                // Left for the system's temporary files to clear.
            }
        },
    };
}

/** A new tab: `send` a protocol command, `evaluate` an expression (awaited, by value), `close`. */
export async function connect(port) {
    const target = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, {method: "PUT"})).json();
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((r) => ws.addEventListener("open", r, {once: true}));
    let id = 0;
    const pending = new Map();
    ws.addEventListener("message", (e) => {
        const m = JSON.parse(e.data);
        if (m.id && pending.has(m.id)) {
            pending.get(m.id)(m);
            pending.delete(m.id);
        }
        if (m.method === "Runtime.exceptionThrown") {
            console.log("page exception:", m.params.exceptionDetails.exception?.description?.slice(0, 300));
        }
    });
    const send = (method, params = {}) =>
        new Promise((resolve, reject) => {
            const i = ++id;
            pending.set(i, (m) => (m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)));
            ws.send(JSON.stringify({id: i, method, params}));
        });
    const evaluate = async (expression) => {
        const r = await send("Runtime.evaluate", {expression, awaitPromise: true, returnByValue: true});
        if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
        return r.result.value;
    };
    await send("Runtime.enable");
    await send("Emulation.setDeviceMetricsOverride", {
        width: WIDTH,
        height: HEIGHT,
        deviceScaleFactor: 1,
        mobile: false,
    });
    return {send, evaluate, close: () => send("Page.close").catch(() => undefined)};
}

/**
 * Opens the map at `url` with `storage` in its local storage first, and waits until its 3D view has shown and the
 * cells streamed in about then have settled. False when it never shows.
 */
export async function openMap(page, url, storage = {}) {
    await page.send("Page.navigate", {url: new URL("/", url).href});
    for (const [k, v] of Object.entries(storage)) {
        await page.evaluate(`localStorage.setItem(${JSON.stringify(k)}, ${JSON.stringify(v)})`);
    }
    await page.send("Page.navigate", {url});
    let shown = false;
    for (let i = 0; i < 120 && !shown; i++) {
        await sleep(500);
        shown = await page.evaluate("window.__mapReady != null").catch(() => false);
    }
    if (shown) await sleep(4000);
    return shown;
}

/**
 * An expression installing `body` (a function of the 3D canvas, the largest on the page) to run at the end of every
 * animation frame. The page's own callbacks are run from one of the hook's, in the order they were asked for, and
 * `body` after the last of them: the canvas it reads is what that frame shows, whatever drew it.
 */
export const endOfFrame = (body) => `(() => {
    const canvas = [...document.querySelectorAll("canvas")].sort(
        (a, b) => b.clientWidth * b.clientHeight - a.clientWidth * a.clientHeight)[0];
    const body = (${body})(canvas);
    const nativeRequest = window.requestAnimationFrame.bind(window);
    const nativeCancel = window.cancelAnimationFrame.bind(window);
    let queued = new Map();
    let nextId = 1e9;
    window.requestAnimationFrame = (cb) => {
        queued.set(++nextId, cb);
        return nextId;
    };
    window.cancelAnimationFrame = (id) => {
        if (!queued.delete(id)) nativeCancel(id);
    };
    const frame = (t) => {
        const run = queued;
        queued = new Map();
        for (const cb of run.values()) {
            try {
                cb(t);
            } catch (e) {
                setTimeout(() => {
                    throw e;
                });
            }
        }
        body();
        nativeRequest(frame);
    };
    nativeRequest(frame);
    return true;
})()`;

export const VIEWPORTS = {
    desktop: {width: 1440, height: 900, deviceScaleFactor: 1, mobile: false},
    phone: {width: 390, height: 844, deviceScaleFactor: 3, mobile: true},
};

/**
 * A browser for the checks that drive a page as a person would: `gpu` asks for ANGLE on Vulkan, for the 3D view, and
 * the mouse hovers as a desktop's does (headless reports none, and emulated media leave the hover type alone).
 */
export function launch({gpu = true, extra = []} = {}) {
    return browser([
        ...(gpu ? ["--enable-gpu", "--use-angle=vulkan", "--enable-features=Vulkan", "--ignore-gpu-blocklist"] : []),
        "--disable-background-timer-throttling",
        "--disable-renderer-backgrounding",
        "--disable-backgrounding-occluded-windows",
        "--hide-scrollbars",
        "--blink-settings=primaryHoverType=2,availableHoverTypes=2,primaryPointerType=4,availablePointerTypes=4",
        ...extra,
    ]);
}

/** A CDP session over one page target. */
export class Page {
    constructor(ws) {
        this.ws = ws;
        this.id = 0;
        this.pending = new Map();
        this.listeners = new Map();
        ws.addEventListener("message", (ev) => {
            const msg = JSON.parse(typeof ev.data === "string" ? ev.data : Buffer.from(ev.data).toString());
            if (msg.id != null && this.pending.has(msg.id)) {
                const {res, rej, method} = this.pending.get(msg.id);
                this.pending.delete(msg.id);
                if (msg.error) rej(new Error(`${method}: ${msg.error.message}`));
                else res(msg.result);
            } else if (msg.method) {
                for (const l of this.listeners.get(msg.method) ?? []) l(msg.params);
            }
        });
    }

    static async open(browser) {
        const t = await (await fetch(`http://127.0.0.1:${browser.port}/json/new?about:blank`, {method: "PUT"})).json();
        const ws = new WebSocket(t.webSocketDebuggerUrl);
        await new Promise((res, rej) => {
            ws.addEventListener("open", res, {once: true});
            ws.addEventListener("error", rej, {once: true});
        });
        const p = new Page(ws);
        await p.send("Page.enable");
        await p.send("Runtime.enable");
        return p;
    }

    send(method, params = {}) {
        const id = ++this.id;
        this.ws.send(JSON.stringify({id, method, params}));
        return new Promise((res, rej) => this.pending.set(id, {res, rej, method}));
    }

    on(method, fn) {
        if (!this.listeners.has(method)) this.listeners.set(method, []);
        this.listeners.get(method).push(fn);
        return () => {
            const a = this.listeners.get(method);
            a.splice(a.indexOf(fn), 1);
        };
    }

    once(method, timeoutMs = 60000) {
        return new Promise((res, rej) => {
            const t = setTimeout(() => {
                off();
                rej(new Error(`timeout waiting for ${method}`));
            }, timeoutMs);
            const off = this.on(method, (p) => {
                clearTimeout(t);
                off();
                res(p);
            });
        });
    }

    async eval(expr) {
        const r = await this.send("Runtime.evaluate", {expression: expr, awaitPromise: true, returnByValue: true});
        if (r.exceptionDetails) {
            throw new Error(`eval: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
        }
        return r.result.value;
    }

    /** The viewport, touch for a phone, and the media a desktop's mouse or a phone's finger report; dark scheme. */
    async emulate(vp) {
        await this.send("Emulation.setDeviceMetricsOverride", {
            width: vp.width,
            height: vp.height,
            deviceScaleFactor: vp.deviceScaleFactor ?? 1,
            mobile: !!vp.mobile,
        });
        await this.send("Emulation.setTouchEmulationEnabled", {enabled: !!vp.mobile, maxTouchPoints: 5});
        await this.send("Emulation.setEmulatedMedia", {
            features: [
                {name: "prefers-color-scheme", value: "dark"},
                {name: "hover", value: vp.mobile ? "none" : "hover"},
                {name: "any-hover", value: vp.mobile ? "none" : "hover"},
                {name: "pointer", value: vp.mobile ? "coarse" : "fine"},
                {name: "any-pointer", value: vp.mobile ? "coarse" : "fine"},
            ],
        });
    }

    async addScript(source) {
        await this.send("Page.addScriptToEvaluateOnNewDocument", {source});
    }

    async navigate(url, {timeoutMs = 60000} = {}) {
        const loaded = this.once("Page.loadEventFired", timeoutMs);
        await this.send("Page.navigate", {url});
        await loaded;
    }

    async waitFor(expr, {timeoutMs = 60000, intervalMs = 100} = {}) {
        const end = Date.now() + timeoutMs;
        for (;;) {
            let v = null;
            try {
                v = await this.eval(expr);
            } catch {
                // Not there yet.
            }
            if (v) return v;
            if (Date.now() > end) throw new Error(`timeout waiting for: ${expr}`);
            await sleep(intervalMs);
        }
    }

    /** A PNG of the viewport to `file`; throws when none comes in `timeoutMs` (a page mid-navigation sends none). */
    async screenshot(file, {timeoutMs = 3000} = {}) {
        const r = await Promise.race([
            this.send("Page.captureScreenshot", {format: "png"}),
            sleep(timeoutMs).then(() => {
                throw new Error("no screenshot");
            }),
        ]);
        fs.writeFileSync(file, Buffer.from(r.data, "base64"));
        return file;
    }

    async mouse(type, x, y, extra = {}) {
        await this.send("Input.dispatchMouseEvent", {type, x, y, button: "left", clickCount: 1, ...extra});
    }

    async move(x, y) {
        await this.mouse("mouseMoved", x, y, {button: "none"});
    }

    async click(x, y) {
        await this.move(x, y);
        await this.mouse("mousePressed", x, y);
        await this.mouse("mouseReleased", x, y);
    }

    async tap(x, y) {
        await this.send("Input.dispatchTouchEvent", {type: "touchStart", touchPoints: [{x, y}]});
        await this.send("Input.dispatchTouchEvent", {type: "touchEnd", touchPoints: []});
    }

    async type(text) {
        for (const ch of text) {
            await this.send("Input.insertText", {text: ch});
            await sleep(60);
        }
    }

    async key(key, code = key, keyCode = 0) {
        await this.send("Input.dispatchKeyEvent", {type: "keyDown", key, code, windowsVirtualKeyCode: keyCode});
        await this.send("Input.dispatchKeyEvent", {type: "keyUp", key, code, windowsVirtualKeyCode: keyCode});
    }
}

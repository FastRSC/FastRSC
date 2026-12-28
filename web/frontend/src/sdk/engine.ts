// The bot engine on this machine as `fastrsc run` finds it (docs/self-hosted-bots.md §5.1): the one running, by the file
// it records itself in, in the launcher's data folder; else the one the launcher installed, started on a folder.

import {spawn} from "node:child_process";
import {existsSync, mkdirSync, openSync, readdirSync, readFileSync, statSync} from "node:fs";
import {join} from "node:path";

/** What a running engine recorded of itself: its process, its port and the port's secret. */
export interface Running {
    pid: number;
    port: number;
    secret: string;
}

/** The engine and the walker the launcher installed, and the walker's SHA-256 as the release names it. */
export interface Installed {
    program: string;
    walker: string;
    walkerSha256: string;
}

/** The launcher's data folder (fastrsc-cli's `Places`): where it installs the engine and the engine records itself. */
export function dataFolder(env: NodeJS.ProcessEnv, platform: NodeJS.Platform, home: string): string {
    if (platform === "win32") return join(env.LOCALAPPDATA ?? join(home, "AppData/Local"), "fastrsc");
    if (platform === "darwin") return join(home, "Library/Application Support/fastrsc");
    const xdg = env.XDG_DATA_HOME?.trim() ?? "";
    return join(xdg === "" ? join(home, ".local/share") : xdg, "fastrsc");
}

/** The engine's record in `data`; null for none, or one not whole. */
export function recorded(data: string): Running | null {
    let text: string;
    try {
        text = readFileSync(join(data, "engine.properties"), "utf8");
    } catch {
        return null;
    }
    const p = new Map(
        text
            .split(/\r?\n/)
            .map((l) => l.split("=", 2))
            .filter((kv) => kv.length === 2)
            .map(([k, v]) => [k.trim(), v.trim()] as const),
    );
    const pid = Number(p.get("pid"));
    const port = Number(p.get("port"));
    const secret = p.get("secret") ?? "";
    return Number.isInteger(pid) && Number.isInteger(port) && secret !== "" ? {pid, port, secret} : null;
}

/** Whether `r`'s port answers to its secret, as the launcher asks it. */
export async function answers(r: Running): Promise<boolean> {
    try {
        const a = await fetch(`http://127.0.0.1:${String(r.port)}/bots`, {
            headers: {authorization: `Bearer ${r.secret}`},
            signal: AbortSignal.timeout(2000),
        });
        await a.body?.cancel();
        return a.status === 200;
    } catch {
        return false;
    }
}

/** The engine running on this machine; null for none. */
export async function running(data: string): Promise<Running | null> {
    const r = recorded(data);
    return r !== null && (await answers(r)) ? r : null;
}

/** The newest install of client `id` in `data` (`clients/<id>/<version>/`, its `.installed` naming its SHA-256). */
function newest(data: string, id: string): {dir: string; sha256: string} | null {
    const at = join(data, "clients", id);
    if (!existsSync(at)) return null;
    const installs = readdirSync(at)
        .map((v) => join(at, v, ".installed"))
        .filter((m) => existsSync(m))
        .map((m) => ({marker: m, ms: statSync(m).mtimeMs}))
        .sort((a, b) => b.ms - a.ms);
    const first = installs.at(0);
    if (!first) return null;
    return {dir: join(first.marker, ".."), sha256: readFileSync(first.marker, "utf8").trim()};
}

/** The engine and walker the launcher installed in `data`; null where either is not. */
export function installed(data: string, platform: NodeJS.Platform): Installed | null {
    const engine = newest(data, "bots");
    const walker = newest(data, "walker");
    if (engine === null || walker === null) return null;
    const program = join(engine.dir, platform === "win32" ? "fastrsc-bots.exe" : "fastrsc-bots");
    const zip = join(walker.dir, "walker.zip");
    return existsSync(program) && existsSync(zip) ? {program, walker: zip, walkerSha256: walker.sha256} : null;
}

/**
 * `i` started on `folder` for the website `site`, apart from this process, which it outlives, its output appended to
 * the launcher's log of it; then waited for until it answers, at most `withinMs`.
 */
export async function start(
    data: string,
    i: Installed,
    site: string,
    folder: string,
    withinMs: number,
): Promise<Running> {
    const logs = join(data, "logs");
    mkdirSync(logs, {recursive: true});
    const log = join(logs, "fastrsc-bots.log");
    const out = openSync(log, "a");
    const args = ["run", "--site", site, "--folder", folder, "--walker", i.walker, "--walker-sha256", i.walkerSha256];
    const child = spawn(i.program, args, {detached: true, stdio: ["ignore", out, out], windowsHide: true});
    const gone: {why: string | null} = {why: null};
    child.on("exit", (code) => (gone.why = `it ended (${String(code)}): see ${log}`));
    child.on("error", (e) => (gone.why = e.message));
    const end = Date.now() + withinMs;
    try {
        for (;;) {
            const r = recorded(data);
            if (r !== null && r.pid === child.pid && (await answers(r))) return r;
            if (gone.why !== null) throw new Error(`The bot engine did not start: ${gone.why}`);
            if (Date.now() > end) throw new Error(`The bot engine did not start in time: see ${log}`);
            await new Promise((resolve) => setTimeout(resolve, 100));
        }
    } finally {
        child.unref();
    }
}

/** The engine's lab, `script` open, with the port's secret for the page to keep. */
export function labUrl(r: Running, script: string | null): string {
    const query = script == null ? "" : `?script=${encodeURIComponent(script)}`;
    return `http://127.0.0.1:${String(r.port)}/lab/bots${query}#${r.secret}`;
}

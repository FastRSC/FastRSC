// What `fastrsc run` serves: the lab's page, and the folder it was started in, for the page to edit and run its files.

import {createHash} from "node:crypto";
import {type FSWatcher, watch} from "node:fs";
import {mkdir, readdir, readFile, rename, rm, stat, writeFile} from "node:fs/promises";
import {createServer, type IncomingMessage, type ServerResponse} from "node:http";
import {dirname, extname, join, normalize, sep} from "node:path";
import {isFile, isPath} from "./paths.ts";

/** A file's revision: its content's hash. */
const revOf = (bytes: string | Buffer) => createHash("sha256").update(bytes).digest("hex").slice(0, 20);

/** What a folder holds: its files, each with its revision, and its folders, hidden ones and node_modules aside. */
export async function listing(dir: string): Promise<{files: {path: string; rev: string}[]; dirs: string[]}> {
    const files: {path: string; rev: string}[] = [];
    const dirs: string[] = [];
    const walk = async (at: string) => {
        for (const e of await readdir(join(dir, at), {withFileTypes: true})) {
            const path = at === "" ? e.name : `${at}/${e.name}`;
            if (e.isDirectory() && isPath(path)) {
                dirs.push(path);
                await walk(path);
            } else if (e.isFile() && isFile(path)) {
                try {
                    files.push({path, rev: revOf(await readFile(join(dir, path)))});
                } catch {
                    // Gone since it was listed.
                }
            }
        }
    };
    await walk("");
    const byPath = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
    return {files: files.sort((a, b) => byPath(a.path, b.path)), dirs: dirs.sort(byPath)};
}

/**
 * Calls `changed` when anything under `dir` may have changed, a moment after the last of a burst of events (an editor's
 * save comes as several). Each folder is watched on its own, as `listing` walks them, so node_modules is never. It answers
 * once every folder there is now is watched, with the stop.
 */
async function watchTree(dir: string, changed: () => void): Promise<() => void> {
    const watchers = new Map<string, FSWatcher>();
    let timer: NodeJS.Timeout | undefined;
    let closed = false;
    const fire = () => {
        clearTimeout(timer);
        timer = setTimeout(() => {
            void rescan().then(changed);
        }, 50);
    };
    const rescan = async () => {
        const dirs = new Set(["", ...(await listing(dir).catch(() => ({dirs: []}))).dirs]);
        if (closed) return;
        for (const [d, w] of watchers) {
            if (!dirs.has(d)) {
                w.close();
                watchers.delete(d);
            }
        }
        for (const d of dirs) {
            if (watchers.has(d)) continue;
            try {
                const w = watch(join(dir, d), fire);
                w.on("error", () => undefined);
                watchers.set(d, w);
            } catch {
                // Gone since it was listed: the next change rescans.
            }
        }
    };
    await rescan();
    return () => {
        closed = true;
        clearTimeout(timer);
        for (const w of watchers.values()) w.close();
    };
}

const TYPES: Record<string, string> = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json",
    ".map": "application/json",
    ".svg": "image/svg+xml",
    ".png": "image/png",
    ".woff2": "font/woff2",
    ".ttf": "font/ttf",
    ".wasm": "application/wasm",
};

/** The most a file the page writes may hold. */
const MAX_BYTES = 2 << 20;

export interface Served {
    url: string;
    close(): Promise<void>;
}

/** Refused, with the status to answer. */
class Refused extends Error {
    readonly status: number;
    constructor(status: number, message: string) {
        super(message);
        this.status = status;
    }
}

async function body(req: IncomingMessage): Promise<string> {
    const chunks: Buffer[] = [];
    let size = 0;
    for await (const c of req as AsyncIterable<Buffer>) {
        size += c.length;
        if (size > MAX_BYTES) throw new Refused(413, "Too big.");
        chunks.push(c);
    }
    return Buffer.concat(chunks).toString("utf8");
}

const exists = (path: string) =>
    stat(path).then(
        () => true,
        () => false,
    );

/**
 * Serves `page` (the built lab) at the root, on this machine only, and `dir`'s files for it, as folder.ts's httpFolder
 * reads and writes them: the listing and the script to open first (`open`) at /files, each file at /files/<path>,
 * folders made at /dirs/<path>, moves at /rename, and changes at /events, as server-sent events named "changed".
 * Only a page of this server's own address may change a file: a write must carry the header `x-fastrsc`, which another
 * page's fetch cannot without the leave this server never gives, and the request's Host must be this machine.
 */
export async function serve(opts: {dir: string; page: string; open: string | null; port: number}): Promise<Served> {
    const clients = new Set<ServerResponse>();
    const stopWatching = await watchTree(opts.dir, () => {
        for (const c of clients) c.write("event: changed\ndata:\n\n");
    });
    // One change at a time: a write reads the revision it is checked against, and nothing comes between.
    let changes: Promise<unknown> = Promise.resolve();
    const serial = <T>(work: () => Promise<T>): Promise<T> => {
        const p = changes.then(work);
        changes = p.catch(() => undefined);
        return p;
    };
    let port = 0;
    const local = (host: string | undefined) =>
        host === `127.0.0.1:${String(port)}` || host === `localhost:${String(port)}`;
    const at = (path: string) => join(opts.dir, ...path.split("/"));

    const files = async (req: IncomingMessage, res: ServerResponse, path: string) => {
        if (req.method === "GET") {
            if (!isFile(path)) throw new Refused(404, `No file ${path}.`);
            const bytes = await readFile(at(path)).catch(() => null);
            if (bytes === null) throw new Refused(404, `No file ${path}.`);
            res.writeHead(200, {
                "content-type": "text/plain; charset=utf-8",
                etag: `"${revOf(bytes)}"`,
                "cache-control": "no-store",
            }).end(bytes);
            return;
        }
        if (req.method === "PUT") {
            if (!isFile(path)) throw new Refused(400, `Not a script or library file: ${path}.`);
            const text = await body(req);
            const base = /^"(.*)"$/.exec(req.headers["if-match"] ?? "")?.[1] ?? null;
            const create = req.headers["if-none-match"] === "*";
            if (base === null && !create) throw new Refused(428, "A write names the revision it was made from.");
            await serial(async () => {
                const now = await readFile(at(path)).catch(() => null);
                if (now === null && (await exists(at(path)))) throw new Refused(409, `${path} is a folder.`);
                if (now === null && !create) throw new Refused(404, `No file ${path}.`);
                if (now !== null && (create || revOf(now) !== base)) {
                    res.writeHead(412, {"content-type": "text/plain; charset=utf-8", etag: `"${revOf(now)}"`}).end(now);
                    return;
                }
                await mkdir(dirname(at(path)), {recursive: true});
                await writeFile(at(path), text);
                res.writeHead(now === null ? 201 : 200, {etag: `"${revOf(text)}"`}).end();
            });
            return;
        }
        if (req.method === "DELETE") {
            if (!isPath(path)) throw new Refused(400, `Not a path: ${path}.`);
            await serial(async () => {
                if (!(await exists(at(path)))) throw new Refused(404, `No ${path}.`);
                await rm(at(path), {recursive: true});
                res.writeHead(204).end();
            });
            return;
        }
        throw new Refused(405, "GET, PUT or DELETE.");
    };

    const route = async (req: IncomingMessage, res: ServerResponse) => {
        if (!local(req.headers.host)) throw new Refused(421, "Not this machine's.");
        const path = decodeURIComponent(new URL(req.url ?? "/", "http://localhost").pathname);
        if (req.method !== "GET" && req.method !== "HEAD") {
            const origin = req.headers.origin;
            if (req.headers["x-fastrsc"] !== "1" || (origin !== undefined && !local(origin.replace(/^http:\/\//, ""))))
                throw new Refused(403, "Only the lab's page writes here.");
        }
        if (path === "/files") {
            const l = await listing(opts.dir);
            const open = opts.open != null && l.files.some((f) => f.path === opts.open) ? opts.open : null;
            res.writeHead(200, {"content-type": "application/json", "cache-control": "no-store"}).end(
                JSON.stringify({...l, open}),
            );
            return;
        }
        if (path.startsWith("/files/")) return files(req, res, path.slice("/files/".length));
        if (path.startsWith("/dirs/")) {
            const dir = path.slice("/dirs/".length);
            if (req.method !== "PUT") throw new Refused(405, "PUT.");
            if (!isPath(dir)) throw new Refused(400, `Not a path: ${dir}.`);
            await serial(() => mkdir(at(dir), {recursive: true}));
            res.writeHead(204).end();
            return;
        }
        if (path === "/rename") {
            if (req.method !== "POST") throw new Refused(405, "POST.");
            const {from, to} = JSON.parse(await body(req)) as {from: unknown; to: unknown};
            if (typeof from !== "string" || typeof to !== "string" || !isPath(from) || !isPath(to))
                throw new Refused(400, "A move from a path to a path.");
            await serial(async () => {
                const s = await stat(at(from)).catch(() => null);
                if (s === null) throw new Refused(404, `No ${from}.`);
                if (s.isFile() && !isFile(to)) throw new Refused(400, `Not a script or library file: ${to}.`);
                if (await exists(at(to))) throw new Refused(409, `${to} is there already.`);
                if (to.startsWith(`${from}/`)) throw new Refused(400, `${from} cannot go into itself.`);
                await mkdir(dirname(at(to)), {recursive: true});
                await rename(at(from), at(to));
            });
            res.writeHead(204).end();
            return;
        }
        if (path === "/events") {
            res.writeHead(200, {"content-type": "text/event-stream", "cache-control": "no-store"});
            // Said on each connection: what changed while the page was not listening is for it to list again.
            res.write("event: open\ndata:\n\n");
            clients.add(res);
            req.on("close", () => clients.delete(res));
            return;
        }
        if (req.method !== "GET") throw new Refused(405, "Only GET.");
        // A file is the page's, from within it, with an extension or none (a bake's api/items/defs-full); a path with
        // no extension that is no file is the page, as it routes itself.
        let file = normalize(join(opts.page, path));
        if (!file.startsWith(opts.page + sep)) throw new Refused(404, `No ${path}.`);
        let bytes = await readFile(file).catch(() => null);
        if (bytes === null && extname(path) === "") {
            file = join(opts.page, "index.html");
            bytes = await readFile(file).catch(() => null);
        }
        if (bytes === null) throw new Refused(404, `No ${path}.`);
        res.writeHead(200, {"content-type": TYPES[extname(file)] ?? "application/octet-stream"}).end(bytes);
    };

    const server = createServer((req, res) => {
        route(req, res).catch((e: unknown) => {
            const status =
                e instanceof Refused ? e.status : e instanceof URIError || e instanceof SyntaxError ? 400 : 500;
            if (!res.headersSent)
                res.writeHead(status, {"content-type": "text/plain; charset=utf-8"}).end(
                    e instanceof Error ? e.message : String(e),
                );
            else res.end();
        });
    });

    port = await listen(server, opts.port);
    return {
        url: `http://127.0.0.1:${String(port)}/`,
        close: () => {
            stopWatching();
            for (const c of clients) c.end();
            return new Promise((done) => server.close(() => done()));
        },
    };
}

/** Listens on `port`, or the next free one of the ten after it; 0 for any. */
async function listen(server: ReturnType<typeof createServer>, port: number): Promise<number> {
    for (let p = port; ; p++) {
        try {
            await new Promise<void>((done, failed) => {
                server.once("error", failed);
                server.listen(p, "127.0.0.1", () => {
                    server.off("error", failed);
                    done();
                });
            });
            const a = server.address();
            return typeof a === "object" && a ? a.port : p;
        } catch (e) {
            if (port === 0 || p >= port + 10 || (e as NodeJS.ErrnoException).code !== "EADDRINUSE") throw e;
        }
    }
}

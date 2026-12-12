// What `fastrsc run` serves: the lab's page, and a folder's scripts for it to run.

import {watch} from "node:fs";
import {readdir, readFile} from "node:fs/promises";
import {createServer, type ServerResponse} from "node:http";
import {extname, join, normalize, sep} from "node:path";

/** A folder's scripts: its `.ts` files, declarations aside, by name. */
export async function scriptsIn(dir: string): Promise<string[]> {
    const entries = await readdir(dir, {withFileTypes: true});
    return entries
        .filter((e) => e.isFile() && e.name.endsWith(".ts") && !e.name.endsWith(".d.ts"))
        .map((e) => e.name)
        .sort();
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

export interface Served {
    url: string;
    close(): Promise<void>;
}

/**
 * Serves `page` (the built lab) at the root, on this machine only, and `dir`'s scripts for it: the list and the one to
 * open first at /scripts, each at /scripts/<name>, and their changes at /events, as server-sent events named "changed"
 * whose data is the script changed, or empty when the list did.
 */
export async function serve(opts: {dir: string; page: string; open: string | null; port: number}): Promise<Served> {
    const clients = new Set<ServerResponse>();
    let names = await scriptsIn(opts.dir);
    const send = (data: string) => {
        for (const c of clients) c.write(`event: changed\ndata: ${data}\n\n`);
    };
    // An editor's save comes as several events: each name settles for a moment before it is sent.
    const pending = new Map<string, NodeJS.Timeout>();
    const watcher = watch(opts.dir, (_, file) => {
        const key = file ?? "";
        clearTimeout(pending.get(key));
        pending.set(
            key,
            setTimeout(() => {
                pending.delete(key);
                void scriptsIn(opts.dir).then((now) => {
                    if (now.join("\n") !== names.join("\n")) {
                        names = now;
                        send("");
                    } else if (names.includes(key)) send(key);
                });
            }, 50),
        );
    });

    const server = createServer((req, res) => {
        const fail = (status: number, text: string) => {
            res.writeHead(status, {"content-type": "text/plain; charset=utf-8"}).end(text);
        };
        if (req.method !== "GET") {
            fail(405, "Only GET.");
            return;
        }
        let path: string;
        try {
            path = decodeURIComponent(new URL(req.url ?? "/", "http://localhost").pathname);
        } catch {
            fail(400, "Not a path.");
            return;
        }
        if (path === "/scripts") {
            res.writeHead(200, {"content-type": "application/json"});
            res.end(JSON.stringify({names, open: opts.open != null && names.includes(opts.open) ? opts.open : null}));
            return;
        }
        if (path.startsWith("/scripts/")) {
            const name = path.slice("/scripts/".length);
            if (!names.includes(name)) {
                fail(404, `No script ${name}.`);
                return;
            }
            void readFile(join(opts.dir, name), "utf8").then(
                (text) => res.writeHead(200, {"content-type": "text/plain; charset=utf-8"}).end(text),
                (e: unknown) => fail(500, String(e)),
            );
            return;
        }
        if (path === "/events") {
            res.writeHead(200, {"content-type": "text/event-stream", "cache-control": "no-store"});
            res.write(": open\n\n");
            clients.add(res);
            req.on("close", () => clients.delete(res));
            return;
        }
        // A file is the page's, from within it; a path without one is the page, as it routes itself.
        const file = extname(path) === "" ? join(opts.page, "index.html") : normalize(join(opts.page, path));
        if (!file.startsWith(opts.page + sep)) {
            fail(404, `No ${path}.`);
            return;
        }
        void readFile(file).then(
            (bytes) =>
                res.writeHead(200, {"content-type": TYPES[extname(file)] ?? "application/octet-stream"}).end(bytes),
            () => fail(404, `No ${path}.`),
        );
    });

    const port = await listen(server, opts.port);
    return {
        url: `http://127.0.0.1:${String(port)}/`,
        close: () => {
            watcher.close();
            for (const t of pending.values()) clearTimeout(t);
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

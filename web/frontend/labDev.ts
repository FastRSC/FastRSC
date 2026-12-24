import {createReadStream, existsSync, readFileSync, statSync} from "node:fs";
import {extname, join, normalize, sep} from "node:path";
import type {Plugin} from "vite";

/**
 * The lab's page in dev without a website: `PAGE=lab LAB_BAKES=radium=<bake folder>,kimchi=<bake folder> pnpm run dev`
 * answers /api/realms with those realms, each at /lab-bakes/<realm>, served from the bake its folder's bake.json names
 * as each request comes, so a new bake into the folder is served from then on (docs/deploy.md, Baking the map). `LAB_PLAN=<dir>` serves the hosted planner's files (the walker's `table labfiles`,
 * as a bake runs it) of a bake made without them, from `<dir>/<realm>.{cut,edges,lbl,paid,sitelist}` (the labels raw, or brotli
 * as `<realm>.lbl.br`), under its api/nav/. `LAB_WORLD=<dir>` serves the world's module and its runtime of a bake made
 * before them, from `<dir>/{world.wasm,world-runtime.js}`, and what stands in the realm from `<dir>/<realm>.tsv`, under
 * its api/lab/.
 */
export function labDev(): Plugin | null {
    const bakes = process.env.LAB_BAKES;
    if (bakes === undefined || bakes === "") return null;
    const folders = new Map<string, string>();
    for (const pair of bakes.split(",")) {
        const [realm, folder] = pair.split("=");
        folders.set(realm, folder);
    }
    const named = new Map<string, {at: number; root: string}>();
    const rootOf = (realm: string): string | undefined => {
        const folder = folders.get(realm);
        if (folder === undefined) return undefined;
        const json = join(folder, "bake.json");
        const at = statSync(json).mtimeMs;
        const last = named.get(realm);
        if (last?.at === at) return last.root;
        let hash: string;
        try {
            ({hash} = JSON.parse(readFileSync(json, "utf8")) as {hash: string});
        } catch (e) {
            // A bake.json being written: the last bake until it reads.
            if (last !== undefined) return last.root;
            throw e;
        }
        const root = join(folder, hash);
        named.set(realm, {at, root});
        return root;
    };
    for (const realm of folders.keys()) rootOf(realm);
    const plan = process.env.LAB_PLAN ?? null;
    const world = process.env.LAB_WORLD ?? null;
    const types: Record<string, string> = {
        ".json": "application/json",
        ".js": "text/javascript",
        ".wasm": "application/wasm",
        ".png": "image/png",
        ".jpg": "image/jpeg",
        ".webp": "image/webp",
    };
    return {
        name: "lab-dev-bakes",
        configureServer(server) {
            server.middlewares.use((req, res, next) => {
                const path = decodeURIComponent(new URL(req.url ?? "/", "http://localhost").pathname);
                if (path === "/api/realms") {
                    const realms = [...folders.keys()].map((key) => ({
                        key,
                        name: key,
                        root: `/lab-bakes/${key}`,
                        baked: true,
                        worlds: [],
                    }));
                    res.setHeader("content-type", "application/json");
                    res.end(JSON.stringify(realms));
                    return;
                }
                const m = /^\/lab-bakes\/([a-z]+)(\/.*)$/.exec(path);
                const root = m ? rootOf(m[1]) : undefined;
                if (!m || root === undefined) {
                    next();
                    return;
                }
                const [, realm, rest] = m;
                const planned = /^\/api\/nav\/[a-z]+\.(lbl|cut|edges|paid|sitelist)$/.exec(rest);
                let file = normalize(join(root, rest));
                let encoding: string | null = null;
                if (planned && plan !== null) {
                    file = join(plan, `${realm}.${planned[1]}`);
                    if (planned[1].endsWith("lbl") && !existsSync(file) && existsSync(`${file}.br`)) {
                        file = `${file}.br`;
                        encoding = "br";
                    }
                } else if (
                    world !== null &&
                    /^\/api\/lab\/(world\.wasm|world-runtime\.js|placement\.tsv)$/.test(rest)
                ) {
                    const name = rest.slice("/api/lab/".length);
                    file = join(world, name === "placement.tsv" ? `${realm}.tsv` : name);
                } else if (!file.startsWith(root + sep)) file = "";
                if (file === "" || !existsSync(file) || !statSync(file).isFile()) {
                    res.statusCode = 404;
                    res.end();
                    return;
                }
                res.setHeader("content-type", types[extname(file)] ?? "application/octet-stream");
                if (encoding !== null) res.setHeader("content-encoding", encoding);
                createReadStream(file).pipe(res);
            });
        },
    };
}

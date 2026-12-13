// Builds the bot packages (@fastrsc/bot, @fastrsc/library, @fastrsc/create-bot) into target/sdk and serves them from a
// registry on this machine, to try them as a person would before they are published:
//
//     node src/sdk/local.ts --bake radium=<Radium's bake folder> --bake kimchi=<Kimchi's> [--port 4873]
//     npm create @fastrsc/bot@latest my-bots --registry http://127.0.0.1:4873
//
// The packages need nothing outside @fastrsc, so the registry serves only theirs; nothing is published anywhere else.
// The page runs each realm's world and draws it from the realm's map bake (docs/deploy.md, Baking the map): the bake's
// folder, whose bake.json names the bake, served under /<realm> and listed in the page's realms.json.

import {spawnSync} from "node:child_process";
import {createHash} from "node:crypto";
import {chmodSync, copyFileSync, cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync} from "node:fs";
import {createServer} from "node:http";
import type {AddressInfo} from "node:net";
import {join} from "node:path";
import {fileURLToPath} from "node:url";
import ts from "typescript";
import {REALMS, type Realm} from "../lab/bots/lang/api.ts";

const FRONTEND = fileURLToPath(new URL("../../", import.meta.url));
const SDK = join(FRONTEND, "src/sdk");
const SCRIPTS = join(FRONTEND, "src/lab/bots/scripts");
const LICENSE = join(FRONTEND, "../../LICENSE");

type Json = Record<string, unknown>;

/** Each build is a version of its own, so npx and npm's cache never take an earlier one for it. */
const VERSION = `0.1.0-dev.${new Date().toISOString().replace(/\D/g, "").slice(0, 14)}`;
const COMMON = {version: VERSION, license: "SEE LICENSE IN LICENSE", type: "module"};

/** The realms' map bakes, by realm: a bake's folder, whose bake.json names the bake. */
export type Bakes = Partial<Record<Realm, string>>;

function run(cmd: string, args: string[], env: Record<string, string> = {}) {
    const r = spawnSync(cmd, args, {cwd: FRONTEND, stdio: "inherit", env: {...process.env, ...env}});
    if (r.status !== 0) throw new Error(`${cmd} ${args.join(" ")} failed`);
}

/** A tool of src/sdk as a package's bin: JavaScript, run by node. */
function transpile(name: string, to: string) {
    const out = ts.transpileModule(readFileSync(join(SDK, `${name}.ts`), "utf8"), {
        compilerOptions: {
            module: ts.ModuleKind.ESNext,
            target: ts.ScriptTarget.ES2022,
            rewriteRelativeImportExtensions: true,
        },
    }).outputText;
    const file = join(to, `${name}.js`);
    writeFileSync(file, out);
    chmodSync(file, 0o755);
}

function write(dir: string, pkg: Json) {
    copyFileSync(LICENSE, join(dir, "LICENSE"));
    writeFileSync(join(dir, "package.json"), `${JSON.stringify(pkg, null, 2)}\n`);
}

/**
 * @fastrsc/bot: the API, built into every script (both realms' defs), the scripts' tsconfig, and `fastrsc run` with the
 * lab's page.
 */
function bot(dir: string, bakes: Bakes) {
    run(process.execPath, ["node_modules/vite/bin/vite.js", "build", "--logLevel", "warn", "--sourcemap", "false"], {
        PAGE: "run",
        STATIC_OUT: join(dir, "page"),
    });
    const roots: Bakes = {};
    for (const realm of REALMS) {
        const bake = bakes[realm];
        if (bake === undefined) continue;
        const {hash} = JSON.parse(readFileSync(join(bake, "bake.json"), "utf8")) as {hash: string};
        cpSync(join(bake, hash, "api"), join(dir, "page", realm, "api"), {
            recursive: true,
            filter: (f) => !f.endsWith(".gz"),
        });
        roots[realm] = `/${realm}`;
    }
    writeFileSync(join(dir, "page/realms.json"), `${JSON.stringify(roots)}\n`);
    mkdirSync(join(dir, "bin"));
    transpile("serve", join(dir, "bin"));
    transpile("fastrsc", join(dir, "bin"));
    copyFileSync(join(SCRIPTS, "fastrsc.d.ts"), join(dir, "index.d.ts"));
    for (const f of ["kind.d.ts", "language.d.ts"]) copyFileSync(join(SCRIPTS, f), join(dir, f));
    cpSync(join(SCRIPTS, "defs"), join(dir, "defs"), {recursive: true});
    // The lab's own tsconfig for scripts, with the library found as installed and the API built in.
    const lab = ts.parseConfigFileTextToJson("tsconfig.json", readFileSync(join(SCRIPTS, "tsconfig.json"), "utf8"));
    const config = lab.config as {compilerOptions: Json};
    delete config.compilerOptions.paths;
    writeFileSync(
        join(dir, "tsconfig.json"),
        `${JSON.stringify({compilerOptions: config.compilerOptions, files: ["./index.d.ts"]}, null, 2)}\n`,
    );
    write(dir, {
        name: "@fastrsc/bot",
        ...COMMON,
        description: "FastRSC bot scripts: the bot API, built in, and `fastrsc run`, the lab on a folder of them.",
        types: "./index.d.ts",
        bin: {fastrsc: "./bin/fastrsc.js"},
    });
}

/** @fastrsc/library: the workflows, as TypeScript source the scripts import. */
function library(dir: string) {
    copyFileSync(join(SCRIPTS, "library.ts"), join(dir, "index.ts"));
    write(dir, {
        name: "@fastrsc/library",
        ...COMMON,
        description: "FastRSC bot scripts' library: walking, chopping, mining, banking, shops.",
        types: "./index.ts",
        peerDependencies: {"@fastrsc/bot": VERSION},
    });
}

/** @fastrsc/create-bot, which `npm create @fastrsc/bot` runs: a new folder from the lab's scripts. */
function createBot(dir: string) {
    mkdirSync(join(dir, "bin"));
    transpile("create-bot", join(dir, "bin"));
    cpSync(join(SDK, "template"), join(dir, "template"), {recursive: true});
    for (const s of ["woodcutter.ts", "miner.ts"]) copyFileSync(join(SCRIPTS, s), join(dir, "template", s));
    write(dir, {
        name: "@fastrsc/create-bot",
        ...COMMON,
        description: "npm create @fastrsc/bot: a folder of FastRSC bot scripts.",
        bin: {"create-bot": "./bin/create-bot.js"},
    });
}

interface Packed {
    pkg: Json;
    file: string;
}

/** The packages, built into `out` (emptied first) and packed, the page running the realms of `bakes`. */
export function pack(out: string, bakes: Bakes): Map<string, Packed> {
    rmSync(out, {recursive: true, force: true});
    const tarballs = join(out, "tarballs");
    mkdirSync(tarballs, {recursive: true});
    const packed = new Map<string, Packed>();
    for (const [dir, build] of [
        ["bot", (at: string) => bot(at, bakes)],
        ["library", library],
        ["create-bot", createBot],
    ] as const) {
        const at = join(out, dir);
        mkdirSync(at);
        build(at);
        const before = new Set(readdirSync(tarballs));
        run("npm", ["pack", at, "--pack-destination", tarballs, "--silent"]);
        const file = readdirSync(tarballs).find((f) => !before.has(f));
        if (!file) throw new Error(`npm pack made nothing of ${dir}`);
        const pkg = JSON.parse(readFileSync(join(at, "package.json"), "utf8")) as Json;
        packed.set(pkg.name as string, {pkg, file: join(tarballs, file)});
    }
    return packed;
}

/**
 * A registry of `packed` alone, as npm reads one, on this machine at `port` (0 for any): a package's document at
 * /<name>, its tarball at /-/<file>. It answers with its address and its stop.
 */
export async function registry(
    packed: Map<string, Packed>,
    port: number,
): Promise<{url: string; close: () => Promise<void>}> {
    const docs = new Map<string, Json>();
    const files = new Map<string, Buffer>();
    const server = createServer();
    await new Promise<void>((resolve) => server.listen(port, "127.0.0.1", resolve));
    const base = `http://127.0.0.1:${String((server.address() as AddressInfo).port)}`;
    for (const [name, {pkg, file}] of packed) {
        const bytes = readFileSync(file);
        const tarball = `${name.replace("/", "-").replace("@", "")}-${VERSION}.tgz`;
        files.set(tarball, bytes);
        const dist = {
            tarball: `${base}/-/${tarball}`,
            shasum: createHash("sha1").update(bytes).digest("hex"),
            integrity: `sha512-${createHash("sha512").update(bytes).digest("base64")}`,
        };
        docs.set(name, {
            name,
            "dist-tags": {latest: VERSION},
            versions: {[VERSION]: {...pkg, _id: `${name}@${VERSION}`, dist}},
        });
    }
    server.on("request", (req, res) => {
        const path = decodeURIComponent(new URL(req.url ?? "/", base).pathname).slice(1);
        const json = (status: number, body: unknown) =>
            res.writeHead(status, {"content-type": "application/json"}).end(JSON.stringify(body));
        // npm install asks after advisories: there are none.
        if (req.method === "POST" && path.startsWith("-/npm/v1/security/")) return json(200, {});
        const doc = docs.get(path);
        if (doc) return json(200, doc);
        const bytes = path.startsWith("-/") ? files.get(path.slice(2)) : undefined;
        if (bytes) return res.writeHead(200, {"content-type": "application/octet-stream"}).end(bytes);
        json(404, {error: "not found"});
    });
    return {
        url: base,
        close: () => new Promise<void>((resolve, reject) => server.close((e) => (e ? reject(e) : resolve()))),
    };
}

/** `--bake <realm>=<folder>`, one a realm. */
function bakesOf(args: string[]): Bakes {
    const bakes: Bakes = {};
    args.forEach((a, i) => {
        if (a !== "--bake") return;
        const [realm, folder] = (args[i + 1] ?? "").split("=", 2);
        const r = REALMS.find((x) => x === realm);
        if (r === undefined || !folder)
            throw new Error(`--bake <realm>=<folder>, the realm one of ${REALMS.join(", ")}`);
        bakes[r] = folder;
    });
    if (Object.keys(bakes).length === 0) throw new Error("--bake <realm>=<folder>: a realm's map bake, for the page");
    return bakes;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
    const at = process.argv.indexOf("--port");
    const port = at < 0 ? 4873 : Number(process.argv[at + 1]);
    const packed = pack(join(FRONTEND, "target/sdk"), bakesOf(process.argv));
    const {url} = await registry(packed, port);
    console.log(`
${[...packed.keys()].join(", ")} ${VERSION} on ${url}. Try them:

    npm create @fastrsc/bot@latest my-bots --registry ${url}
    cd my-bots
    npx fastrsc run
`);
}

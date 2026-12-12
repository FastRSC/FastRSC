// Builds the bot packages (@fastrsc/bot, @fastrsc/library, @fastrsc/create-bot) into target/sdk and serves them from a
// registry on this machine, to try them as a person would before they are published:
//
//     node src/sdk/local.ts --bake <a realm's bake folder> [--port 4873]
//     npm create @fastrsc/bot@latest my-bots --registry http://127.0.0.1:4873
//
// The packages need nothing outside @fastrsc, so the registry serves only theirs. The page draws the game's sprites from a
// realm's map bake (docs/deploy.md, Baking the map), its lab sheet: the bake's folder, whose bake.json names the bake.

import {spawnSync} from "node:child_process";
import {createHash} from "node:crypto";
import {chmodSync, copyFileSync, cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync} from "node:fs";
import {createServer} from "node:http";
import {join} from "node:path";
import {fileURLToPath} from "node:url";
import ts from "typescript";

const FRONTEND = fileURLToPath(new URL("../../", import.meta.url));
const SDK = join(FRONTEND, "src/sdk");
const SCRIPTS = join(FRONTEND, "src/lab/bots/scripts");
const LICENSE = join(FRONTEND, "../../LICENSE");
const OUT = join(FRONTEND, "target/sdk");

type Json = Record<string, unknown>;

function arg(name: string): string | undefined {
    const at = process.argv.indexOf(name);
    return at < 0 ? undefined : process.argv[at + 1];
}

const BAKE =
    arg("--bake") ??
    (() => {
        throw new Error("--bake <folder>: a realm's map bake, for the page's sprites");
    })();

/** Each build is a version of its own, so npx and npm's cache never take an earlier one for it. */
const VERSION = `0.1.0-dev.${new Date().toISOString().replace(/\D/g, "").slice(0, 14)}`;
const COMMON = {version: VERSION, license: "SEE LICENSE IN LICENSE", type: "module"};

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

/** @fastrsc/bot: the API's types, the scripts' tsconfig, and `fastrsc run` with the lab's page. */
function bot(dir: string) {
    run(process.execPath, ["node_modules/vite/bin/vite.js", "build", "--logLevel", "warn", "--sourcemap", "false"], {
        PAGE: "run",
        STATIC_OUT: join(dir, "page"),
    });
    const {hash} = JSON.parse(readFileSync(join(BAKE, "bake.json"), "utf8")) as {hash: string};
    cpSync(join(BAKE, hash, "lab/api/world3d"), join(dir, "page/api/world3d"), {
        recursive: true,
        filter: (f) => !f.endsWith(".gz"),
    });
    mkdirSync(join(dir, "bin"));
    transpile("serve", join(dir, "bin"));
    transpile("fastrsc", join(dir, "bin"));
    copyFileSync(join(SCRIPTS, "bot.d.ts"), join(dir, "index.d.ts"));
    copyFileSync(join(SCRIPTS, "language.d.ts"), join(dir, "language.d.ts"));
    // The lab's own tsconfig for scripts, with the packages found as installed and the language's library named.
    const lab = ts.parseConfigFileTextToJson("tsconfig.json", readFileSync(join(SCRIPTS, "tsconfig.json"), "utf8"));
    const config = lab.config as {compilerOptions: Json};
    delete config.compilerOptions.paths;
    writeFileSync(
        join(dir, "tsconfig.json"),
        `${JSON.stringify({compilerOptions: config.compilerOptions, files: ["./language.d.ts"]}, null, 2)}\n`,
    );
    write(dir, {
        name: "@fastrsc/bot",
        ...COMMON,
        description: "FastRSC bot scripts: the bot API, and `fastrsc run`, the lab on a folder of them.",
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

function pack(): Map<string, Packed> {
    rmSync(OUT, {recursive: true, force: true});
    const tarballs = join(OUT, "tarballs");
    mkdirSync(tarballs, {recursive: true});
    const packed = new Map<string, Packed>();
    for (const [dir, build] of [
        ["bot", bot],
        ["library", library],
        ["create-bot", createBot],
    ] as const) {
        const at = join(OUT, dir);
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

/** A registry of `packed` alone, as npm reads one: a package's document at /<name>, its tarball at /-/<file>. */
function registry(packed: Map<string, Packed>, port: number) {
    const base = `http://127.0.0.1:${String(port)}`;
    const docs = new Map<string, Json>();
    const files = new Map<string, Buffer>();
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
    createServer((req, res) => {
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
    }).listen(port, "127.0.0.1", () => {
        console.log(`
${[...packed.keys()].join(", ")} ${VERSION} on ${base}. Try them:

    npm create @fastrsc/bot@latest my-bots --registry ${base}
    cd my-bots
    npx fastrsc run
`);
    });
}

const port = Number(arg("--port") ?? 4873);
registry(pack(), port);

// `npm create @fastrsc/bot`, then `fastrsc run`, as a person runs them: the packages built and served by local.ts's
// registry on this machine, nothing fetched from or published to any other.

import assert from "node:assert/strict";
import {type ChildProcess, spawn} from "node:child_process";
import {existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import {gzipSync} from "node:zlib";
import {httpFolder} from "../lab/bots/folder.ts";
import {worldTest} from "../lab/bots/game/nodeWorld.ts";
import {checkWalkFiles, type WalkFiles} from "../lab/planner/walker.ts";
import {LIBRARY_SOURCE} from "../lab/bots/lang/compiler.ts";
import {compileModules} from "../lab/bots/lang/modules.ts";
import {Workspace} from "../lab/bots/workspace.ts";
import {bakeApi, pack, registry} from "./local.ts";
import {serve} from "./serve.ts";

const FRONTEND = fileURLToPath(new URL("../../", import.meta.url));
const SCRIPTS = join(FRONTEND, "src/lab/bots/scripts");

/** `cmd` run to its end, its output; the registry this process serves answers it meanwhile. */
function ran(cmd: string, args: string[], cwd: string, env: Record<string, string> = {}): Promise<string> {
    return new Promise((resolve, reject) => {
        const child = spawn(cmd, args, {cwd, env: {...process.env, ...env}});
        let out = "";
        child.stdout.on("data", (d: Buffer) => (out += d.toString()));
        child.stderr.on("data", (d: Buffer) => (out += d.toString()));
        child.on("error", reject);
        child.on("exit", (code) =>
            code === 0 ? resolve(out) : reject(new Error(`${cmd} ${args.join(" ")} exited ${String(code)}:\n${out}`)),
        );
    });
}

/** npm, as the test run's own npm runs it where it does; else the one on the path. */
function npm(args: string[], cwd: string, env: Record<string, string>): Promise<string> {
    const cli = process.env.npm_execpath;
    return cli?.endsWith(".js") ? ran(process.execPath, [cli, ...args], cwd, env) : ran("npm", args, cwd, env);
}

/** The first line `child` prints that `match` finds, its match. */
function printed(child: ChildProcess, match: RegExp): Promise<RegExpExecArray> {
    return new Promise((resolve, reject) => {
        let out = "";
        child.stdout?.on("data", (d: Buffer) => {
            out += d.toString();
            const m = match.exec(out);
            if (m) resolve(m);
        });
        child.on("exit", (code) =>
            reject(new Error(`exited ${String(code)} before printing ${String(match)}: ${out}`)),
        );
    });
}

/** A condition that comes true within a few seconds. */
async function eventually(what: string, check: () => boolean): Promise<void> {
    const end = Date.now() + 5000;
    while (!check()) {
        if (Date.now() > end) assert.fail(`never: ${what}`);
        await new Promise((r) => setTimeout(r, 20));
    }
}

void test("a bake without the lab's world is refused, naming the realm, the folder and what it lacks", () => {
    const folder = mkdtempSync(join(tmpdir(), "fastrsc-bake-"));
    try {
        assert.throws(() => bakeApi("radium", folder), /--bake radium=.*fastrsc-bake-.*: not a bake folder/);
        writeFileSync(join(folder, "bake.json"), JSON.stringify({hash: "b1"}));
        const lab = join(folder, "b1", "api", "lab");
        mkdirSync(lab, {recursive: true});
        writeFileSync(join(lab, "world.json"), "{}");
        writeFileSync(join(lab, "world.wasm"), "");
        assert.throws(
            () => bakeApi("kimchi", folder),
            (e: Error) =>
                e.message.startsWith(`--bake kimchi=${folder}: its bake b1 has no `) &&
                e.message.includes("api/lab/world-runtime.js, api/lab/world.bundle, api/lab/placement.tsv") &&
                !e.message.includes("world.json"),
        );
        writeFileSync(join(lab, "world-runtime.js"), "");
        writeFileSync(join(lab, "world.bundle"), "");
        writeFileSync(join(lab, "placement.tsv"), "");
        assert.equal(bakeApi("kimchi", folder), join(folder, "b1", "api"));
    } finally {
        rmSync(folder, {recursive: true, force: true});
    }
});

/**
 * A bake folder of Radium's with the lab's world's files empty, and in its api/nav the walker file the lab's tests route
 * over (target/lab-nav), with `walk` done to it, and the hosted planner's files of it, each with its gzip beside it, as
 * a bake has both.
 */
const PARTS = ["cut", "edges", "lbl", "paid", "sitelist"];
function radiumBake(root: string, walk: (file: Buffer) => Buffer = (f) => f): {folder: string; walk: Buffer} {
    const folder = join(root, "bake");
    mkdirSync(folder);
    writeFileSync(join(folder, "bake.json"), JSON.stringify({hash: "b1"}));
    const api = join(folder, "b1", "api");
    mkdirSync(join(api, "lab"), {recursive: true});
    mkdirSync(join(api, "nav"), {recursive: true});
    for (const f of ["world.json", "world.wasm", "world-runtime.js", "world.bundle", "placement.tsv"])
        writeFileSync(join(api, "lab", f), "");
    const file = walk(readFileSync(join(FRONTEND, "target/lab-nav/radium/walk")));
    writeFileSync(join(api, "nav", "radium.walk"), file);
    writeFileSync(join(api, "nav", "radium.walk.gz"), gzipSync(file));
    for (const part of PARTS) {
        const bytes = readFileSync(join(FRONTEND, "target/lab-nav/radium", part));
        writeFileSync(join(api, "nav", `radium.${part}`), bytes);
        writeFileSync(join(api, "nav", `radium.${part}.gz`), gzipSync(bytes));
    }
    return {folder, walk: file};
}

void worldTest("a bake whose walker file the page's walker does not read is refused, naming its header", async () => {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-sdk-"));
    try {
        const {folder} = radiumBake(root, (f) => Buffer.concat([Buffer.from("RSCWALK0"), f.subarray(8)]));
        await assert.rejects(
            pack(join(root, "sdk"), {radium: folder}),
            (e: Error) =>
                e.message.startsWith(`--bake radium=${folder}: the walker does not read its files: `) &&
                e.message.includes('headed "RSCWALK0"'),
        );
    } finally {
        rmSync(root, {recursive: true, force: true});
    }
});

void worldTest("the walker file fastrsc run serves reaches the page's walker as the bake holds it", async () => {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-sdk-"));
    try {
        const bake = radiumBake(root);
        const out = join(root, "sdk");
        await pack(out, {radium: bake.folder});
        const page = join(out, "bot/page");
        const scripts = join(root, "scripts");
        mkdirSync(scripts);
        const served = await serve({dir: scripts, page, open: null, port: 0});
        try {
            const get = async (path: string) => {
                const r = await fetch(new URL(path, served.url));
                assert.equal(r.status, 200, path);
                assert.equal(r.headers.get("content-encoding"), null, `${path}, as it is`);
                return new Uint8Array(await r.arrayBuffer());
            };
            const realms = JSON.parse(new TextDecoder().decode(await get("/realms.json"))) as unknown;
            assert.deepEqual(realms, {radium: "/radium"});
            const walk = await get("/radium/api/nav/radium.walk");
            assert.ok(Buffer.from(walk).equals(bake.walk), "the walker file, byte for byte the bake's");
            const wasm = readdirSync(join(page, "assets")).filter((f) => /^walk-.*\.wasm$/.test(f));
            assert.equal(wasm.length, 1, `the page's walker: ${wasm.join(", ")}`);
            const [cut, edges, labels, paid, sites] = await Promise.all(
                PARTS.map((p) => get(`/radium/api/nav/radium.${p}`)),
            );
            const files: WalkFiles = {walk, cut, edges, labels, paid, sites};
            checkWalkFiles(await WebAssembly.compile(await get(`/assets/${wasm[0] ?? ""}`)), files);
        } finally {
            await served.close();
        }
    } finally {
        rmSync(root, {recursive: true, force: true});
    }
});

void test("a new folder of bot scripts type-checks as built in, and fastrsc run serves it to the page, which edits it", async () => {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-sdk-"));
    const reg = await registry(await pack(join(root, "sdk"), {}), 0);
    let run: ChildProcess | null = null;
    try {
        const env = {
            npm_config_registry: reg.url,
            npm_config_cache: join(root, "npm-cache"),
            npm_config_yes: "true",
            npm_config_audit: "false",
            npm_config_fund: "false",
            npm_config_update_notifier: "false",
        };
        await npm(["create", "@fastrsc/bot@latest", "my-bots"], root, env);
        const dir = join(root, "my-bots");
        const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8")) as {devDependencies: object};
        assert.deepEqual(Object.keys(pkg.devDependencies), ["@fastrsc/bot", "@fastrsc/library"]);
        for (const s of ["woodcutter.ts", "miner.ts"]) {
            assert.equal(
                readFileSync(join(dir, s), "utf8"),
                readFileSync(join(SCRIPTS, s), "utf8"),
                `${s} as the lab's`,
            );
        }

        // The editor's check of the folder: the API built in, through the tsconfig the folder extends.
        await ran(
            process.execPath,
            [join(FRONTEND, "node_modules/typescript/bin/tsc"), "-p", join(dir, "tsconfig.json")],
            dir,
        );

        const bin = join(dir, "node_modules/@fastrsc/bot/bin/fastrsc.js");
        assert.ok(existsSync(join(dir, "node_modules/@fastrsc/bot/page/index.html")), "the lab's page");
        run = spawn(process.execPath, [bin, "run", "--no-open", "--port", "0"], {cwd: dir});
        const [, url] = await printed(run, /The lab on .*: (http:\/\/\S+)/);
        const get = async (path: string) => {
            const r = await fetch(new URL(path, url));
            assert.equal(r.status, 200, path);
            return r;
        };
        assert.deepEqual(await (await get("/realms.json")).json(), {});
        const installed = readFileSync(join(dir, "node_modules/@fastrsc/library/index.ts"), "utf8");
        assert.equal(installed, LIBRARY_SOURCE, "the library installed is the compiler's");

        // The page's files, as it reads and writes them.
        const w = await Workspace.open(httpFolder(url, {elsewhere: "on disk"}), 10);
        try {
            assert.deepEqual([...w.all.keys()], ["miner.ts", "woodcutter.ts"], "the scripts, nothing installed");
            for (const name of w.all.keys()) {
                const r = compileModules(w.all, name);
                assert.ok(r.ok, `${name}: ${r.ok ? "" : r.errors.map((e) => e.message).join("; ")}`);
                assert.ok(r.program.config, `${name} says where its bot starts`);
            }
            const edited = `${w.all.get("miner.ts") ?? ""}\nconst edited = 1;\n`;
            w.edit("miner.ts", edited);
            await w.flush();
            assert.equal(readFileSync(join(dir, "miner.ts"), "utf8"), edited, "the page's edit saved to disk");
            writeFileSync(join(dir, "woodcutter.ts"), "// another editor's\n");
            await eventually(
                "the disk's change in the page",
                () => w.all.get("woodcutter.ts") === "// another editor's\n",
            );
        } finally {
            w.close();
        }
    } finally {
        run?.kill();
        await reg.close();
        rmSync(root, {recursive: true, force: true});
    }
});

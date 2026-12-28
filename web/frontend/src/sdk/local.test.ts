// `npm create @fastrsc/bot`, then `fastrsc run`, as a person runs them: the packages built and served by local.ts's
// registry on this machine, nothing fetched from or published to any other; the bot engine the launcher installs, a
// stand-in of its port.

import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import {LIBRARY_SOURCE} from "../lab/bots/lang/compiler.ts";
import {compileModules} from "../lab/bots/lang/modules.ts";
import {pack, registry} from "./local.ts";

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

/**
 * A bot engine the launcher installed in `data`, as `fastrsc run` starts it: a program that records its arguments,
 * records itself in `data`'s engine.properties and answers `GET /bots` to its secret, as the engine's port does.
 */
function installEngine(data: string): string {
    const engine = join(data, "clients/bots/v1");
    const walker = join(data, "clients/walker/v1");
    mkdirSync(engine, {recursive: true});
    mkdirSync(walker, {recursive: true});
    writeFileSync(join(walker, "walker.zip"), "zip");
    writeFileSync(join(walker, ".installed"), "ab12\n");
    writeFileSync(join(engine, ".installed"), "cd34\n");
    const program = join(engine, "fastrsc-bots");
    writeFileSync(
        program,
        `#!${process.execPath}
const {createServer} = require("node:http");
const {writeFileSync} = require("node:fs");
const {join} = require("node:path");
const data = ${JSON.stringify(data)};
writeFileSync(join(data, "args.json"), JSON.stringify(process.argv.slice(2)));
const server = createServer((q, a) => {
    a.writeHead(q.url === "/bots" && q.headers.authorization === "Bearer 0a1b2c3d4e5f60718293a4b5" ? 200 : 401).end("{}");
});
server.listen(0, "127.0.0.1", () => {
    const port = server.address().port;
    writeFileSync(join(data, "engine.properties"), "pid=" + process.pid + "\\nport=" + port + "\\nsecret=0a1b2c3d4e5f60718293a4b5\\n");
});
setTimeout(() => process.exit(0), 60000);
`,
    );
    chmodSync(program, 0o755);
    return program;
}

void test("a new folder of bot scripts type-checks as built in, and fastrsc run starts the engine on it and opens its lab", async () => {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-sdk-"));
    const reg = await registry(pack(join(root, "sdk")), 0);
    let run: number | null = null;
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

        const installed = readFileSync(join(dir, "node_modules/@fastrsc/library/index.ts"), "utf8");
        assert.equal(installed, LIBRARY_SOURCE, "the library installed is the compiler's");
        const scripts = new Map(["miner.ts", "woodcutter.ts"].map((s) => [s, readFileSync(join(dir, s), "utf8")]));
        for (const name of scripts.keys()) {
            const r = compileModules(scripts, name);
            assert.ok(r.ok, `${name}: ${r.ok ? "" : r.errors.map((e) => e.message).join("; ")}`);
            assert.ok(r.program.config, `${name} says where its bot starts`);
        }

        const bin = join(dir, "node_modules/@fastrsc/bot/bin/fastrsc.js");
        assert.ok(!existsSync(join(dir, "node_modules/@fastrsc/bot/page")), "no page: the engine serves it");
        const share = join(root, "share");
        const data = join(share, "fastrsc");
        const fastrsc = (args: string[]) =>
            ran(process.execPath, [bin, "run", "--no-open", ...args], dir, {XDG_DATA_HOME: share});
        await assert.rejects(fastrsc([]), /no bot engine is installed: open Bots in the FastRSC launcher/);
        installEngine(data);
        const started = await fastrsc(["miner.ts", "--site", "http://127.0.0.1:1"]);
        const url = /The lab: (http:\/\/\S+)/.exec(started)?.[1] ?? "";
        const {port, pid} = /pid=(?<pid>\d+)\nport=(?<port>\d+)/.exec(
            readFileSync(join(data, "engine.properties"), "utf8"),
        )?.groups as {port: string; pid: string};
        run = Number(pid);
        assert.equal(url, `http://127.0.0.1:${port}/lab/bots?script=miner.ts#0a1b2c3d4e5f60718293a4b5`);
        assert.deepEqual(JSON.parse(readFileSync(join(data, "args.json"), "utf8")), [
            "run",
            "--site",
            "http://127.0.0.1:1",
            "--folder",
            dir,
            "--walker",
            join(data, "clients/walker/v1/walker.zip"),
            "--walker-sha256",
            "ab12",
        ]);
        const again = await fastrsc([]);
        assert.match(again, /runs on this machine already/);
        assert.match(again, new RegExp(`The lab: http://127\\.0\\.0\\.1:${port}/lab/bots#0a1b2c3d4e5f60718293a4b5`));
    } finally {
        if (run !== null) process.kill(run);
        await reg.close();
        rmSync(root, {recursive: true, force: true});
    }
});

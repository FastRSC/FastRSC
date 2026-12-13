// `npm create @fastrsc/bot`, then `fastrsc run`, as a person runs them: the packages built and served by local.ts's
// registry on this machine, nothing fetched from or published to any other.

import assert from "node:assert/strict";
import {type ChildProcess, spawn} from "node:child_process";
import {existsSync, mkdtempSync, readFileSync, rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {test} from "node:test";
import {fileURLToPath} from "node:url";
import {compile} from "../lab/bots/lang/compiler.ts";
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

void test("a new folder of bot scripts type-checks as built in, and fastrsc run serves its scripts, which compile", async () => {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-sdk-"));
    const reg = await registry(pack(join(root, "sdk"), {}), 0);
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
        const {names} = (await (await get("/scripts")).json()) as {names: string[]};
        assert.deepEqual(names, ["miner.ts", "woodcutter.ts"]);
        const lib = compile(readFileSync(join(dir, "node_modules/@fastrsc/library/index.ts"), "utf8"), null);
        assert.ok(lib.ok, "the library compiles");
        for (const name of names) {
            const r = compile(await (await get(`/scripts/${name}`)).text(), lib.program);
            assert.ok(r.ok, `${name}: ${r.ok ? "" : r.errors.map((e) => e.message).join("; ")}`);
            assert.ok(r.program.config, `${name} says where its bot starts`);
        }
    } finally {
        run?.kill();
        await reg.close();
        rmSync(root, {recursive: true, force: true});
    }
});

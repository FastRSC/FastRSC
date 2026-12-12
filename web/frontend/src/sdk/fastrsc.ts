#!/usr/bin/env node
// fastrsc, the bot scripts' tool. `fastrsc run [script.ts]` opens the lab on this folder's scripts.

import {spawn} from "node:child_process";
import {basename, dirname, resolve} from "node:path";
import {fileURLToPath} from "node:url";
import {scriptsIn, serve} from "./serve.ts";

const USAGE = `Usage: fastrsc run [script.ts] [--port <n>] [--no-open]

Opens the lab on the scripts in this folder, or the script's, with that one open. A script
changed on disk runs its new text from its next tick.`;

async function main(args: string[]): Promise<number> {
    const [command, ...rest] = args;
    if (command !== "run") {
        console.error(USAGE);
        return args.length === 0 || command === "--help" || command === "-h" ? 0 : 2;
    }
    let script: string | null = null;
    let port = 4747;
    let open = true;
    for (let i = 0; i < rest.length; i++) {
        const a = rest[i];
        if (a === "--no-open") open = false;
        else if (a === "--port") port = Number(rest[++i]);
        else if (!a.startsWith("-") && script == null) script = a;
        else {
            console.error(USAGE);
            return 2;
        }
    }
    if (!Number.isInteger(port) || port < 0 || port > 65535) {
        console.error("fastrsc: --port takes a port number.");
        return 2;
    }
    const dir = script == null ? process.cwd() : dirname(resolve(script));
    const name = script == null ? null : basename(script);
    const names = await scriptsIn(dir);
    if (name != null && !names.includes(name)) {
        console.error(`fastrsc: no script ${name} in ${dir}.`);
        return 1;
    }
    if (names.length === 0) console.error(`fastrsc: ${dir} has no scripts yet; the lab lists them as they come.`);
    const page = fileURLToPath(new URL("../page", import.meta.url));
    const served = await serve({dir, page, open: name, port});
    const url = name == null ? served.url : `${served.url}?script=${encodeURIComponent(name)}`;
    console.log(`The lab on ${dir}: ${url}`);
    if (open) openBrowser(url);
    return new Promise(() => undefined);
}

/** Opens `url` in the default browser, as this system does; the address printed is the way in when it cannot. */
function openBrowser(url: string) {
    const [cmd, ...args] =
        process.platform === "darwin"
            ? ["open", url]
            : process.platform === "win32"
              ? ["cmd", "/c", "start", "", url]
              : ["xdg-open", url];
    const child = spawn(cmd, args, {stdio: "ignore", detached: true});
    child.on("error", () => undefined);
    child.unref();
}

main(process.argv.slice(2)).then(
    (code) => process.exit(code),
    (e: unknown) => {
        console.error(`fastrsc: ${e instanceof Error ? e.message : String(e)}`);
        process.exit(1);
    },
);

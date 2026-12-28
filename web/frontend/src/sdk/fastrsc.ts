#!/usr/bin/env node
// fastrsc, the bot scripts' tool. `fastrsc run [script.ts]` opens the lab of the bot engine on this machine.

import {spawn} from "node:child_process";
import {existsSync} from "node:fs";
import {homedir} from "node:os";
import {relative, resolve, sep} from "node:path";
import {dataFolder, installed, labUrl, running, start} from "./engine.ts";
import {isFile} from "./paths.ts";

const USAGE = `Usage: fastrsc run [script.ts] [--site <url>] [--no-open]

Opens the lab of the bot engine on this machine, on its scripts folder, with the script named
open. Where none runs, it starts the one the launcher installed on this folder.`;

const SITE = "https://fastrsc.spud.best";
/** How long the engine is given to start: its realms' walker loads first. */
const START_MS = 120_000;

async function main(args: string[]): Promise<number> {
    const [command, ...rest] = args;
    if (command !== "run") {
        console.error(USAGE);
        return args.length === 0 || command === "--help" || command === "-h" ? 0 : 2;
    }
    let script: string | null = null;
    let site = SITE;
    let open = true;
    for (let i = 0; i < rest.length; i++) {
        const a = rest[i];
        if (a === "--no-open") open = false;
        else if (a === "--site" && i + 1 < rest.length) site = rest[++i];
        else if (!a.startsWith("-") && script == null) script = a;
        else {
            console.error(USAGE);
            return 2;
        }
    }
    const dir = process.cwd();
    const name = script == null ? null : relative(dir, resolve(script)).split(sep).join("/");
    if (name != null && (!isFile(name) || !existsSync(resolve(script ?? "")))) {
        console.error(`fastrsc: no script ${script ?? ""} in ${dir}.`);
        return 1;
    }
    const data = dataFolder(process.env, process.platform, homedir());
    let engine = await running(data);
    if (engine !== null) console.log("The bot engine runs on this machine already, on its own scripts folder.");
    else {
        const i = installed(data, process.platform);
        if (i === null) {
            console.error("fastrsc: no bot engine is installed: open Bots in the FastRSC launcher.");
            return 1;
        }
        console.log(`Starting the bot engine on ${dir}.`);
        engine = await start(data, i, site, dir, START_MS);
    }
    const url = labUrl(engine, name);
    console.log(`The lab: ${url}`);
    if (open) openBrowser(url);
    return 0;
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

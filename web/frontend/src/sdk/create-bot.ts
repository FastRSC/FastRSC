#!/usr/bin/env node
// `npm create @fastrsc/bot [folder]`: a folder of bot scripts, its packages installed, ready for `npx fastrsc run`.

import {spawnSync} from "node:child_process";
import {cpSync, existsSync, readdirSync, readFileSync, renameSync, writeFileSync} from "node:fs";
import {basename, resolve} from "node:path";

const folder = process.argv[2] ?? "bots";
const dir = resolve(folder);
if (existsSync(dir) && readdirSync(dir).length > 0) {
    console.error(`${folder} is not empty: name a new folder, as in npm create @fastrsc/bot my-bots`);
    process.exit(1);
}

// This package's version is the bot packages': they are released together.
const own = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")) as {version: string};
cpSync(new URL("../template", import.meta.url), dir, {recursive: true});
// npm leaves a package's .gitignore out of it: the template's is named without the dot.
renameSync(resolve(dir, "gitignore"), resolve(dir, ".gitignore"));
const name = basename(dir)
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/g, "-");
const pkg = {
    name,
    private: true,
    type: "module",
    scripts: {start: "fastrsc run"},
    devDependencies: {
        "@fastrsc/bot": own.version,
        "@fastrsc/library": own.version,
    },
};
writeFileSync(resolve(dir, "package.json"), `${JSON.stringify(pkg, null, 2)}\n`);

console.log(`Installing the bot packages in ${folder}…`);
const npm = spawnSync("npm", ["install", "--no-fund"], {
    cwd: dir,
    stdio: "inherit",
    shell: process.platform === "win32",
});
if (npm.status !== 0) {
    console.error(`npm install failed in ${folder}; the folder is there: run npm install in it again.`);
    process.exit(1);
}
console.log(`
${folder} has two scripts to start from. Run them:

    cd ${folder}
    npx fastrsc run
`);

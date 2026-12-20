import assert from "node:assert/strict";
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {test} from "node:test";
import {serve} from "./serve.ts";

// The folder's files as the page reads and writes them are folder.test.ts's.

void test("fastrsc run serves the page and the folder's listing, the script named first, and nothing outside them", async () => {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-serve-"));
    const dir = join(root, "bots");
    const page = join(root, "page");
    mkdirSync(join(dir, "lib"), {recursive: true});
    mkdirSync(join(page, "assets"), {recursive: true});
    writeFileSync(join(dir, "woodcutter.ts"), "// chops\n");
    writeFileSync(join(dir, "lib/miner.ts"), "// mines\n");
    writeFileSync(join(page, "index.html"), "<p>lab</p>");
    writeFileSync(join(page, "assets/app.js"), "1;");
    writeFileSync(join(root, "secret.ts"), "");
    const s = await serve({dir, page, open: "lib/miner.ts", port: 0});
    const get = (path: string) => fetch(new URL(path, s.url));
    try {
        const l = (await (await get("/files")).json()) as {files: {path: string}[]; dirs: string[]; open: string};
        assert.deepEqual(
            l.files.map((f) => f.path),
            ["lib/miner.ts", "woodcutter.ts"],
        );
        assert.deepEqual(l.dirs, ["lib"]);
        assert.equal(l.open, "lib/miner.ts");
        assert.equal(await (await get("/files/lib/miner.ts")).text(), "// mines\n");
        assert.equal(await (await get("/")).text(), "<p>lab</p>");
        assert.equal(await (await get("/lab/bots")).text(), "<p>lab</p>", "the page routes itself");
        assert.equal(await (await get("/assets/app.js")).text(), "1;");
        assert.equal((await get("/assets/..%2F..%2Fsecret.ts")).status, 404, "outside the page");
        assert.equal((await get("/assets/missing.js")).status, 404);
        assert.equal((await fetch(new URL("/", s.url), {method: "POST"})).status, 403);
    } finally {
        await s.close();
        rmSync(root, {recursive: true, force: true});
    }
});

void test("fastrsc run serves a bake's file with no extension as the file, not the page", async () => {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-serve-"));
    const dir = join(root, "bots");
    const page = join(root, "page");
    // As local.ts lays out a realm's bake in the page.
    const items = join(page, "kimchi/api/items");
    mkdirSync(dir);
    mkdirSync(items, {recursive: true});
    writeFileSync(join(page, "index.html"), "<p>lab</p>");
    const defs = JSON.stringify({"1480": {name: "Dragon Woodcutting Axe", basePrice: 144}});
    writeFileSync(join(items, "defs-full"), defs);
    const s = await serve({dir, page, open: null, port: 0});
    const get = (path: string) => fetch(new URL(path, s.url));
    try {
        const r = await get("/kimchi/api/items/defs-full");
        assert.equal(r.status, 200);
        assert.doesNotMatch(r.headers.get("content-type") ?? "", /html/);
        assert.equal(await r.text(), defs);
        assert.equal(await (await get("/kimchi/api/items/defs")).text(), "<p>lab</p>", "no file: the page");
        assert.equal(await (await get("/kimchi/api/items")).text(), "<p>lab</p>", "a folder: the page");
    } finally {
        await s.close();
        rmSync(root, {recursive: true, force: true});
    }
});

import assert from "node:assert/strict";
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {test} from "node:test";
import {serve} from "./serve.ts";

/** A folder of two scripts, a declaration and a note, beside a page of an index and a script. */
function folders() {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-serve-"));
    const dir = join(root, "bots");
    const page = join(root, "page");
    mkdirSync(dir);
    mkdirSync(join(page, "assets"), {recursive: true});
    writeFileSync(join(dir, "woodcutter.ts"), "// chops\n");
    writeFileSync(join(dir, "miner.ts"), "// mines\n");
    writeFileSync(join(dir, "types.d.ts"), "");
    writeFileSync(join(dir, "notes.txt"), "");
    writeFileSync(join(page, "index.html"), "<p>lab</p>");
    writeFileSync(join(page, "assets/app.js"), "1;");
    writeFileSync(join(root, "secret.ts"), "");
    return {root, dir, page};
}

/** The next "changed" event's data from a stream of server-sent events. */
async function nextChange(reader: ReadableStreamDefaultReader<Uint8Array>): Promise<string> {
    let text = "";
    for (;;) {
        const {value, done} = await reader.read();
        if (done) throw new Error("the events ended");
        text += new TextDecoder().decode(value);
        const m = /event: changed\ndata: (.*)\n\n/.exec(text);
        if (m) return m[1];
    }
}

void test("fastrsc run serves the folder's scripts, its changes and the page, and nothing outside them", async () => {
    const {root, dir, page} = folders();
    const s = await serve({dir, page, open: "miner.ts", port: 0});
    const get = (path: string) => fetch(new URL(path, s.url));
    try {
        assert.deepEqual(await (await get("/scripts")).json(), {
            names: ["miner.ts", "woodcutter.ts"],
            open: "miner.ts",
        });
        assert.equal(await (await get("/scripts/woodcutter.ts")).text(), "// chops\n");
        for (const path of ["/scripts/notes.txt", "/scripts/..%2Fsecret.ts", "/scripts/types.d.ts"])
            assert.equal((await get(path)).status, 404, path);
        assert.equal(await (await get("/")).text(), "<p>lab</p>");
        assert.equal(await (await get("/assets/app.js")).text(), "1;");
        assert.equal((await get("/assets/..%2F..%2Fsecret.ts")).status, 404, "outside the page");
        assert.equal((await get("/assets/missing.js")).status, 404);

        const events = await get("/events");
        const reader = (events.body as ReadableStream<Uint8Array>).getReader();
        writeFileSync(join(dir, "woodcutter.ts"), "// chops more\n");
        assert.equal(await nextChange(reader), "woodcutter.ts", "a script changed");
        writeFileSync(join(dir, "fisher.ts"), "");
        assert.equal(await nextChange(reader), "", "the list changed");
        assert.deepEqual(((await (await get("/scripts")).json()) as {names: string[]}).names, [
            "fisher.ts",
            "miner.ts",
            "woodcutter.ts",
        ]);
        await reader.cancel();
    } finally {
        await s.close();
        rmSync(root, {recursive: true, force: true});
    }
});

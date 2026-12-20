import assert from "node:assert/strict";
import {mkdirSync, mkdtempSync, readFileSync, rmSync, unlinkSync, writeFileSync} from "node:fs";
import {tmpdir} from "node:os";
import {request} from "node:http";
import {join} from "node:path";
import {describe, test} from "node:test";
import {serve} from "../../sdk/serve.ts";
import {browserFolder, type Folder, httpFolder, type Store} from "./folder.ts";
import {Workspace} from "./workspace.ts";

/** localStorage's interface over a map, and a target for its storage events. */
class MemoryStore implements Store {
    readonly map = new Map<string, string>();
    get length() {
        return this.map.size;
    }
    key = (i: number) => [...this.map.keys()][i] ?? null;
    getItem = (k: string) => this.map.get(k) ?? null;
    setItem = (k: string, v: string) => void this.map.set(k, v);
    removeItem = (k: string) => void this.map.delete(k);
}

const STARTER = new Map([
    ["woodcutter.ts", "export const scriptConfig = {};\n"],
    ["lib/walk.ts", "export function walk() {}\n"],
]);

/** A condition that comes true within a few seconds. */
async function eventually(what: string, check: () => boolean | Promise<boolean>): Promise<void> {
    const end = Date.now() + 5000;
    while (!(await check())) {
        if (Date.now() > end) assert.fail(`never: ${what}`);
        await new Promise((r) => setTimeout(r, 20));
    }
}

/** What every folder does, whatever keeps its files: `make` gives one holding STARTER, and its teardown. */
function contract(make: () => Promise<{folder: Folder; done: () => Promise<void>}>) {
    const withFolder = (f: (folder: Folder) => Promise<void>) => async () => {
        const {folder, done} = await make();
        try {
            await f(folder);
        } finally {
            await done();
        }
    };

    void test(
        "lists its files with their revisions and folders, and reads them",
        withFolder(async (folder) => {
            const l = await folder.list();
            assert.deepEqual(
                l.files.map((f) => f.path),
                ["lib/walk.ts", "woodcutter.ts"],
            );
            assert.deepEqual(l.dirs, ["lib"]);
            const r = await folder.read("lib/walk.ts");
            assert.equal(r?.text, STARTER.get("lib/walk.ts"));
            assert.equal(r?.rev, l.files[0].rev);
            assert.equal(await folder.read("nothing.ts"), null);
        }),
    );

    void test(
        "writes over the revision it read, and refuses a stale one, a new file that is there, and one gone",
        withFolder(async (folder) => {
            const read = await folder.read("woodcutter.ts");
            assert.ok(read);
            const first = await folder.write("woodcutter.ts", "// one\n", read.rev);
            assert.ok(first.ok);
            assert.notEqual(first.rev, read.rev);
            assert.deepEqual(await folder.write("woodcutter.ts", "// stale\n", read.rev), {
                ok: false,
                theirs: {text: "// one\n", rev: first.rev},
            });
            assert.deepEqual(await folder.write("woodcutter.ts", "// new\n", null), {
                ok: false,
                theirs: {text: "// one\n", rev: first.rev},
            });
            assert.deepEqual(await folder.write("gone.ts", "x", first.rev), {ok: false, theirs: null});
            const made = await folder.write("deep/new.ts", "// new\n", null);
            assert.ok(made.ok);
            assert.equal((await folder.read("deep/new.ts"))?.text, "// new\n");
            assert.ok((await folder.list()).dirs.includes("deep"));
            await assert.rejects(folder.write("notes.txt", "", null));
            await assert.rejects(folder.write("../outside.ts", "", null));
        }),
    );

    void test(
        "makes folders, moves files and folders, and deletes them",
        withFolder(async (folder) => {
            await folder.mkdir("empty");
            assert.ok((await folder.list()).dirs.includes("empty"));
            await folder.rename("woodcutter.ts", "empty/chopper.ts");
            await folder.rename("lib", "library");
            await assert.rejects(folder.rename("library", "empty"), "onto a folder there");
            await assert.rejects(folder.rename("library", "library/inner"), "into itself");
            let l = await folder.list();
            assert.deepEqual(
                l.files.map((f) => f.path),
                ["empty/chopper.ts", "library/walk.ts"],
            );
            assert.deepEqual(l.dirs, ["empty", "library"]);
            await folder.remove("library");
            await folder.remove("empty/chopper.ts");
            l = await folder.list();
            assert.deepEqual(l.files, []);
            assert.deepEqual(l.dirs, ["empty"]);
        }),
    );
}

void describe("a folder in the browser's storage", () => {
    contract(() =>
        Promise.resolve({
            folder: browserFolder(new MemoryStore(), STARTER, {events: null}),
            done: () => Promise.resolve(),
        }),
    );

    void test("starts as the starter folder once, and hears another tab's change", async () => {
        const store = new MemoryStore();
        const events = new EventTarget();
        const folder = browserFolder(store, STARTER, {events});
        await folder.remove("woodcutter.ts");
        await folder.remove("lib");
        assert.deepEqual((await browserFolder(store, STARTER, {events}).list()).files, [], "not started again");
        let heard = 0;
        const stop = folder.watch(() => heard++);
        const storage = (key: string) => Object.assign(new Event("storage"), {key});
        events.dispatchEvent(storage("fastrsc.lab.file:a.ts"));
        events.dispatchEvent(storage("other"));
        stop();
        events.dispatchEvent(storage("fastrsc.lab.file:a.ts"));
        assert.equal(heard, 1);
    });
});

/** A folder on disk holding STARTER, served as `fastrsc run` serves it. */
async function onDisk() {
    const root = mkdtempSync(join(tmpdir(), "fastrsc-folder-"));
    const dir = join(root, "bots");
    const page = join(root, "page");
    mkdirSync(join(dir, "lib"), {recursive: true});
    mkdirSync(join(dir, "node_modules/@fastrsc/bot"), {recursive: true});
    mkdirSync(page);
    for (const [p, t] of STARTER) writeFileSync(join(dir, p), t);
    writeFileSync(join(dir, "node_modules/@fastrsc/bot/index.ts"), "");
    writeFileSync(join(dir, "types.d.ts"), "");
    writeFileSync(join(dir, "notes.txt"), "");
    writeFileSync(join(page, "index.html"), "<p>lab</p>");
    const served = await serve({dir, page, open: null, port: 0});
    return {
        root,
        dir,
        url: served.url,
        folder: httpFolder(served.url, {elsewhere: "on disk"}),
        done: async () => {
            await served.close();
            rmSync(root, {recursive: true, force: true});
        },
    };
}

void describe("a folder on disk, as fastrsc run serves it", () => {
    contract(onDisk);

    void test("hears a change made on disk, and refuses a write over it, which keeps the disk's text", async () => {
        const {dir, folder, done} = await onDisk();
        let heard = 0;
        const stop = folder.watch(() => heard++);
        try {
            const read = await folder.read("woodcutter.ts");
            assert.ok(read);
            await eventually("the stream opened", () => heard > 0);
            const before = heard;
            writeFileSync(join(dir, "woodcutter.ts"), "// another editor\n");
            await eventually("the change heard", () => heard > before);
            const theirs = await folder.read("woodcutter.ts");
            assert.equal(theirs?.text, "// another editor\n");
            assert.deepEqual(await folder.write("woodcutter.ts", "// the page\n", read.rev), {
                ok: false,
                theirs,
            });
            assert.equal(readFileSync(join(dir, "woodcutter.ts"), "utf8"), "// another editor\n");
            const after = heard;
            mkdirSync(join(dir, "new"));
            writeFileSync(join(dir, "new/fisher.ts"), "");
            await eventually("a file in a new folder heard", () => heard > after);
            await eventually("a file in a new folder listed", async () =>
                (await folder.list()).files.some((f) => f.path === "new/fisher.ts"),
            );
            const later = heard;
            writeFileSync(join(dir, "new/fisher.ts"), "// fish\n");
            await eventually("a change in the new folder heard", () => heard > later);
        } finally {
            stop();
            await done();
        }
    });

    void test("changes nothing for a page of another address, or outside the folder", async () => {
        const {url, dir, done} = await onDisk();
        try {
            const put = (path: string, headers: Record<string, string>) =>
                fetch(new URL(path, url), {method: "PUT", headers: {"if-none-match": "*", ...headers}, body: "x"});
            assert.equal((await put("files/a.ts", {})).status, 403, "no x-fastrsc");
            assert.equal(
                (await put("files/a.ts", {"x-fastrsc": "1", origin: "http://example.com"})).status,
                403,
                "another origin",
            );
            assert.equal((await put("files/..%2Fsecret.ts", {"x-fastrsc": "1"})).status, 400, "outside");
            assert.equal((await put("files/node_modules%2Fx.ts", {"x-fastrsc": "1"})).status, 400, "node_modules");
            assert.equal((await fetch(new URL("files/..%2F..%2Fetc%2Fpasswd", url))).status, 404);
            assert.equal((await fetch(new URL("files/notes.txt", url))).status, 404);
            const rebound = await new Promise<number>((resolve, reject) =>
                request(new URL("files", url), {headers: {host: "evil.example"}}, (r) => {
                    r.resume();
                    resolve(r.statusCode ?? 0);
                })
                    .on("error", reject)
                    .end(),
            );
            assert.equal(rebound, 421, "a name rebound to this machine");
            assert.equal((await put("files/a.ts", {"x-fastrsc": "1"})).status, 201);
            assert.equal(readFileSync(join(dir, "a.ts"), "utf8"), "x");
            const l = (await (await fetch(new URL("files", url))).json()) as {files: {path: string}[]};
            assert.deepEqual(
                l.files.map((f) => f.path),
                ["a.ts", "lib/walk.ts", "woodcutter.ts"],
                "no declarations, notes or node_modules",
            );
        } finally {
            await done();
        }
    });
});

void describe("the workspace", () => {
    const open = async (saveMs = 10) => {
        const disk = await onDisk();
        const w = await Workspace.open(disk.folder, saveMs);
        return {...disk, w};
    };

    void test("saves an edit to disk, and takes in a disk change while it has no edit of the file", async () => {
        const {dir, w, done} = await open();
        try {
            w.edit("woodcutter.ts", "// edited in the page\n");
            assert.ok(w.dirty("woodcutter.ts"));
            await w.flush();
            assert.equal(readFileSync(join(dir, "woodcutter.ts"), "utf8"), "// edited in the page\n");
            assert.ok(!w.dirty("woodcutter.ts"));
            writeFileSync(join(dir, "woodcutter.ts"), "// edited on disk\n");
            await eventually("the disk's text taken", () => w.all.get("woodcutter.ts") === "// edited on disk\n");
            unlinkSync(join(dir, "lib/walk.ts"));
            await eventually("a file deleted on disk gone", () => !w.files.has("lib/walk.ts"));
        } finally {
            w.close();
            await done();
        }
    });

    void test("keeps both sides when the disk changes a file with unsaved edits, until one is chosen", async () => {
        const {dir, w, done} = await open(60_000);
        try {
            const at = join(dir, "woodcutter.ts");
            // Unsaved: the save is not due before the disk's change is heard.
            w.edit("woodcutter.ts", "// mine\n");
            writeFileSync(at, "// theirs\n");
            await eventually("the conflict", () => w.files.get("woodcutter.ts")?.conflict !== undefined);
            await w.flush();
            assert.equal(readFileSync(at, "utf8"), "// theirs\n", "the disk's kept");
            assert.equal(w.all.get("woodcutter.ts"), "// mine\n", "the page's kept");
            assert.equal(w.files.get("woodcutter.ts")?.conflict?.theirs?.text, "// theirs\n");
            await w.resolve("woodcutter.ts", "mine");
            await w.flush();
            assert.equal(readFileSync(at, "utf8"), "// mine\n");

            w.edit("woodcutter.ts", "// mine again\n");
            writeFileSync(at, "// theirs again\n");
            await eventually("the second conflict", () => w.files.get("woodcutter.ts")?.conflict !== undefined);
            await w.resolve("woodcutter.ts", "theirs");
            await w.flush();
            assert.equal(w.all.get("woodcutter.ts"), "// theirs again\n");
            assert.equal(readFileSync(at, "utf8"), "// theirs again\n");
            assert.ok(!w.dirty("woodcutter.ts"));
        } finally {
            w.close();
            await done();
        }
    });

    void test("a move rewrites the imports of what moved, and in what moved", async () => {
        const store = new MemoryStore();
        const folder = browserFolder(
            store,
            new Map([
                ["main.ts", 'import {walk} from "./lib/walk";\nimport {x} from "./x.ts";\n'],
                ["lib/walk.ts", 'import {x} from "../x";\nexport function walk() {}\n'],
                ["x.ts", "export const x = 1;\n"],
            ]),
            {events: null},
        );
        const w = await Workspace.open(folder, 10);
        await w.rename("lib", "util/paths");
        await w.rename("x.ts", "util/x.ts");
        await w.flush();
        assert.equal(
            (await folder.read("main.ts"))?.text,
            'import {walk} from "./util/paths/walk";\nimport {x} from "./util/x";\n',
        );
        assert.equal(
            (await folder.read("util/paths/walk.ts"))?.text,
            'import {x} from "../x";\nexport function walk() {}\n',
        );
        assert.deepEqual([...w.all.keys()].sort(), ["main.ts", "util/paths/walk.ts", "util/x.ts"]);
        w.close();
    });
});

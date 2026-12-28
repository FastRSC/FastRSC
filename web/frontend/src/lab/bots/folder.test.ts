import assert from "node:assert/strict";
import {describe, test} from "node:test";
import {browserFolder, type Folder, type Store} from "./folder.ts";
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

/**
 * A folder holding STARTER that another editor changes as the workspace has it open: a folder in the browser's storage,
 * the other editor another tab, its every change told as the browser tells a storage event. The folder over HTTP, the
 * engine's scripts folder, is its own test's (bot-lang-rs/engine/src/selfhosted/folder.rs) and the local page's.
 */
function edited() {
    const store = new MemoryStore();
    const events = new EventTarget();
    const folder = browserFolder(store, STARTER, {events});
    const told = (key: string) => events.dispatchEvent(Object.assign(new Event("storage"), {key}));
    return {
        folder,
        text: (path: string) => store.getItem(`fastrsc.lab.file:${path}`),
        write: (path: string, text: string) => {
            store.setItem(`fastrsc.lab.file:${path}`, text);
            told(`fastrsc.lab.file:${path}`);
        },
        remove: (path: string) => {
            store.removeItem(`fastrsc.lab.file:${path}`);
            told(`fastrsc.lab.file:${path}`);
        },
    };
}

void describe("the workspace", () => {
    const open = async (saveMs = 10) => {
        const other = edited();
        const w = await Workspace.open(other.folder, saveMs);
        return {...other, w};
    };

    void test("saves an edit to the folder, and takes in another editor's change while it has no edit of the file", async () => {
        const {text, write, remove, w} = await open();
        try {
            w.edit("woodcutter.ts", "// edited in the page\n");
            assert.ok(w.dirty("woodcutter.ts"));
            await w.flush();
            assert.equal(text("woodcutter.ts"), "// edited in the page\n");
            assert.ok(!w.dirty("woodcutter.ts"));
            write("woodcutter.ts", "// edited elsewhere\n");
            await eventually("the other text taken", () => w.all.get("woodcutter.ts") === "// edited elsewhere\n");
            remove("lib/walk.ts");
            await eventually("a file deleted elsewhere gone", () => !w.files.has("lib/walk.ts"));
        } finally {
            w.close();
        }
    });

    void test("keeps both sides when another editor changes a file with unsaved edits, until one is chosen", async () => {
        const {text, write, w} = await open(60_000);
        try {
            // Unsaved: the save is not due before the other change is heard.
            w.edit("woodcutter.ts", "// mine\n");
            write("woodcutter.ts", "// theirs\n");
            await eventually("the conflict", () => w.files.get("woodcutter.ts")?.conflict !== undefined);
            await w.flush();
            assert.equal(text("woodcutter.ts"), "// theirs\n", "the other's kept");
            assert.equal(w.all.get("woodcutter.ts"), "// mine\n", "the page's kept");
            assert.equal(w.files.get("woodcutter.ts")?.conflict?.theirs?.text, "// theirs\n");
            await w.resolve("woodcutter.ts", "mine");
            await w.flush();
            assert.equal(text("woodcutter.ts"), "// mine\n");

            w.edit("woodcutter.ts", "// mine again\n");
            write("woodcutter.ts", "// theirs again\n");
            await eventually("the second conflict", () => w.files.get("woodcutter.ts")?.conflict !== undefined);
            await w.resolve("woodcutter.ts", "theirs");
            await w.flush();
            assert.equal(w.all.get("woodcutter.ts"), "// theirs again\n");
            assert.equal(text("woodcutter.ts"), "// theirs again\n");
            assert.ok(!w.dirty("woodcutter.ts"));
        } finally {
            w.close();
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

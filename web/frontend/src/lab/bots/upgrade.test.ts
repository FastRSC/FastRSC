import assert from "node:assert/strict";
import {test} from "node:test";
import {browserFolder, type Store} from "./folder.ts";
import {API_VERSION, MIGRATIONS, migrate} from "./lang/compiler.ts";
import {dismissUpgrade, undoUpgrade, upgradeStored, type Engine} from "./upgrade.ts";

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

const ENGINE: Engine = {version: API_VERSION, notes: MIGRATIONS.map((m) => m.note), migrate};
const OLD = "export function onTick() {\n    return bot.wallAt(1, 2);\n}\n";
const NEW = "export function onTick() {\n    return bot.wallsAt(1, 2)[0];\n}\n";
const file = (store: Store, path: string) => store.getItem(`fastrsc.lab.file:${path}`);
const mark = (store: Store, path: string) => store.getItem(`fastrsc.lab.api:${path}`);

void test("the engine's migrations are the API's version", () => {
    assert.equal(API_VERSION, MIGRATIONS.length);
    assert.ok(API_VERSION > 0);
    assert.deepEqual(migrate(OLD, 0), {ok: true, text: NEW, changes: [{migration: 0, places: 1}]});
    assert.deepEqual(migrate(OLD, API_VERSION), {ok: true, text: OLD, changes: []});
    const stuck = migrate("const f = bot.wallAt;", 0);
    assert.deepEqual(stuck, {ok: false, version: 0, at: 10, end: 20, message: "bot.wallAt not called"});
});

void test("a file without a mark is upgraded from version 0, and marked; one written since is current", async () => {
    const store = new MemoryStore();
    const folder = browserFolder(store, new Map([["starter.ts", OLD]]), {events: null, api: API_VERSION});
    assert.equal(mark(store, "starter.ts"), String(API_VERSION), "the starter is of the page's API");
    store.setItem("fastrsc.lab.file:old.ts", OLD);
    store.setItem("fastrsc.lab.file:lib/broken.ts", "const x = (;\nbot.wallAt(1, 2);\n");
    const u = upgradeStored(store, ENGINE);
    assert.deepEqual(u?.files, ["old.ts"]);
    assert.deepEqual(u.notes, [MIGRATIONS[0]?.note]);
    assert.equal(u.stuck.length, 1);
    assert.equal(u.stuck[0]?.path, "lib/broken.ts");
    assert.match(u.stuck[0]?.message ?? "", /^Does not parse: /);
    assert.equal(file(store, "old.ts"), NEW);
    assert.equal(mark(store, "old.ts"), String(API_VERSION));
    assert.equal(file(store, "starter.ts"), OLD, "written against this API: its bot.wallAt is not the old one");
    assert.equal(mark(store, "lib/broken.ts"), null, "left at its version");
    // Again: nothing new to upgrade; the upgrade kept, and the stuck file named again.
    const again = upgradeStored(store, ENGINE);
    assert.deepEqual(again?.files, ["old.ts"]);
    assert.deepEqual(
        again.stuck.map((s) => s.path),
        ["lib/broken.ts"],
    );
    // A write marks the file with the page's API; a rename takes its mark along.
    const r = await folder.read("lib/broken.ts");
    assert.ok((await folder.write("lib/broken.ts", "export const x = 1;\n", r?.rev ?? null)).ok);
    assert.equal(mark(store, "lib/broken.ts"), String(API_VERSION));
    await folder.rename("lib", "util");
    assert.equal(mark(store, "util/broken.ts"), String(API_VERSION));
    assert.equal(mark(store, "lib/broken.ts"), null);
    await folder.remove("util");
    assert.equal(mark(store, "util/broken.ts"), null);
    assert.deepEqual(upgradeStored(store, ENGINE)?.stuck, []);
});

void test("undo puts the files back as they were, as the person's to change; one edited since is left", () => {
    const store = new MemoryStore();
    store.setItem("fastrsc.lab.file:a.ts", OLD);
    store.setItem("fastrsc.lab.file:b.ts", OLD);
    assert.deepEqual(upgradeStored(store, ENGINE)?.files, ["a.ts", "b.ts"]);
    store.setItem("fastrsc.lab.file:b.ts", `${NEW}// edited\n`);
    assert.deepEqual(undoUpgrade(store, API_VERSION), ["b.ts"]);
    assert.equal(file(store, "a.ts"), OLD);
    assert.equal(mark(store, "a.ts"), String(API_VERSION), "not upgraded again");
    assert.equal(file(store, "b.ts"), `${NEW}// edited\n`);
    assert.equal(upgradeStored(store, ENGINE), null, "nothing kept, nothing to upgrade");
});

void test("a dismissed upgrade is let go", () => {
    const store = new MemoryStore();
    store.setItem("fastrsc.lab.file:a.ts", OLD);
    assert.ok(upgradeStored(store, ENGINE));
    dismissUpgrade(store);
    assert.equal(upgradeStored(store, ENGINE), null);
    assert.deepEqual(undoUpgrade(store, API_VERSION), []);
    assert.equal(file(store, "a.ts"), NEW);
});

void test("a file upgraded on two loads keeps the text it had before the first", () => {
    const store = new MemoryStore();
    store.setItem("fastrsc.lab.file:a.ts", OLD);
    // A page of version 1, with the first migration only.
    const first: Engine = {
        version: 1,
        notes: ENGINE.notes.slice(0, 1),
        migrate: (t) => ({
            ok: true,
            text: t.replace("wallAt(1, 2)", "wallsAt(1, 2)[0]"),
            changes: [{migration: 0, places: 1}],
        }),
    };
    assert.deepEqual(upgradeStored(store, first)?.files, ["a.ts"]);
    // Edited there, and marked with its version.
    store.setItem("fastrsc.lab.file:a.ts", `${NEW}bot.npcs;\n`);
    store.setItem("fastrsc.lab.api:a.ts", "1");
    assert.deepEqual(upgradeStored(store, ENGINE)?.notes, ENGINE.notes.slice(0, 2), "the two that rewrote it");
    assert.equal(file(store, "a.ts"), `${NEW}bot.npcs();\n`);
    assert.deepEqual(undoUpgrade(store, API_VERSION), []);
    assert.equal(file(store, "a.ts"), OLD);
});

import assert from "node:assert/strict";
import {test} from "node:test";
import {exampleOf, freeName, madeOverToExamples, withExamples} from "./examples.ts";
import {browserFolder, revOf, type Store} from "./folder.ts";
import {Workspace} from "./workspace.ts";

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

const SHIPPED_NOW = new Map([
    ["fighter.ts", "// fighter now\n"],
    ["miner.ts", "// miner now\n"],
]);
const file = (store: Store, path: string) => store.getItem(`fastrsc.lab.file:${path}`);

void test("the examples are listed and read as the shipped scripts, and neither written, made, moved nor deleted", async () => {
    const store = new MemoryStore();
    const folder = withExamples(browserFolder(store, new Map(), {events: null}), SHIPPED_NOW);
    assert.ok((await folder.write("mine.ts", "// mine\n", null)).ok);
    const l = await folder.list();
    assert.deepEqual(
        l.files.map((f) => f.path),
        ["mine.ts", "examples/fighter.ts", "examples/miner.ts"],
    );
    assert.ok(l.dirs.includes("examples"));
    assert.deepEqual(await folder.read("examples/fighter.ts"), {
        text: "// fighter now\n",
        rev: revOf("// fighter now\n"),
    });
    assert.equal(await folder.read("examples/none.ts"), null);
    await assert.rejects(folder.write("examples/fighter.ts", "// x\n", revOf("// fighter now\n")), /read-only/);
    await assert.rejects(folder.write("examples/new.ts", "// x\n", null), /read-only/);
    await assert.rejects(folder.mkdir("examples/dir"), /read-only/);
    await assert.rejects(folder.rename("examples/fighter.ts", "fighter.ts"), /read-only/);
    await assert.rejects(folder.rename("mine.ts", "examples/mine.ts"), /read-only/);
    await assert.rejects(folder.remove("examples"), /read-only/);
    await assert.rejects(folder.remove("examples/miner.ts"), /read-only/);
    assert.equal(file(store, "examples/new.ts"), null, "nothing stored under the examples");
});

void test("an example's copy is the person's file, under a free name, and edited as theirs", async () => {
    const store = new MemoryStore();
    const folder = withExamples(browserFolder(store, new Map(), {events: null}), SHIPPED_NOW);
    const ws = await Workspace.open(folder, 0);
    await ws.create("fighter.ts", "// mine\n");
    await ws.mkdir("fighter-2.ts");
    const taken = (p: string) => ws.all.has(p) || ws.dirs.includes(p);
    assert.equal(freeName("miner.ts", taken), "miner.ts");
    const to = freeName("fighter.ts", taken);
    assert.equal(to, "fighter-3.ts");
    await ws.create(to, ws.all.get(exampleOf("fighter.ts")) ?? "");
    ws.edit(to, "// fighter, mine\n");
    await ws.flush();
    assert.equal(file(store, "fighter-3.ts"), "// fighter, mine\n");
    assert.equal((await folder.read(exampleOf("fighter.ts")))?.text, "// fighter now\n", "the example as shipped");
    ws.close();
});

void test("a stored copy of a shipped script as shipped is dropped for its example, once; an edited one stays", () => {
    const store = new MemoryStore();
    const old = "// fighter then\n";
    const shipped = new Map([["fighter.ts", new Set([revOf(old)])]]);
    const put = (path: string, text: string) => {
        store.setItem(`fastrsc.lab.file:${path}`, text);
        store.setItem(`fastrsc.lab.api:${path}`, "3");
    };
    put("fighter.ts", old);
    put("bots/miner.ts", "// miner now\n");
    put("woodcutter.ts", "// mine\n");
    put("examples/own.ts", "// own\n");
    store.setItem("fastrsc.lab.dirs", JSON.stringify(["examples/empty"]));
    store.setItem("fastrsc.lab.run", "bots/miner.ts");
    store.setItem(
        "fastrsc.lab.tabs",
        JSON.stringify({tabs: ["fighter.ts", "woodcutter.ts", "examples/own.ts"], active: "fighter.ts"}),
    );
    store.setItem("fastrsc.lab.open", "fighter.ts");
    store.setItem(
        "fastrsc.lab.fleet",
        JSON.stringify([
            {name: "a", entry: "fighter.ts"},
            {name: "b", entry: "woodcutter.ts"},
        ]),
    );
    assert.deepEqual(madeOverToExamples(store, shipped, SHIPPED_NOW).sort(), ["bots/miner.ts", "fighter.ts"]);
    assert.equal(file(store, "fighter.ts"), null, "a past shipped text");
    assert.equal(store.getItem("fastrsc.lab.api:fighter.ts"), null);
    assert.equal(file(store, "bots/miner.ts"), null, "the current shipped text, wherever it was");
    assert.equal(file(store, "woodcutter.ts"), "// mine\n", "the person's");
    assert.equal(file(store, "examples-2/own.ts"), "// own\n", "out of the examples' folder");
    assert.equal(store.getItem("fastrsc.lab.api:examples-2/own.ts"), "3");
    assert.equal(file(store, "examples/own.ts"), null);
    assert.deepEqual(JSON.parse(store.getItem("fastrsc.lab.dirs") ?? ""), ["examples-2/empty"]);
    assert.deepEqual(JSON.parse(store.getItem("fastrsc.lab.tabs") ?? ""), {
        tabs: ["examples/fighter.ts", "woodcutter.ts", "examples-2/own.ts"],
        active: "examples/fighter.ts",
    });
    assert.equal(store.getItem("fastrsc.lab.run"), "examples/miner.ts");
    assert.equal(store.getItem("fastrsc.lab.open"), "examples/fighter.ts");
    assert.deepEqual(JSON.parse(store.getItem("fastrsc.lab.fleet") ?? ""), [
        {name: "a", entry: "examples/fighter.ts"},
        {name: "b", entry: "woodcutter.ts"},
    ]);
    put("fighter-2.ts", "// fighter now\n");
    assert.deepEqual(madeOverToExamples(store, shipped, SHIPPED_NOW), [], "once: a copy made since is the person's");
    assert.equal(file(store, "fighter-2.ts"), "// fighter now\n");
});

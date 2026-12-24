// The lab's two modules on one link (engine.ts): the world's module steps the world, the engine's runs a shipped script
// on what it writes, and the commands it answers with go to the world's next tick, as on a JVM world's link.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {irJson} from "../lang/export.ts";
import {compileModules} from "../lang/modules.ts";
import {Engine, EngineLink, engineModule, labToken} from "./engine.ts";
import {loadWorld} from "./module.ts";
import {lineText} from "../../../home/bots/notes.ts";
import {worldTest} from "./nodeWorld.ts";

const TARGET = new URL("../../../../target/", import.meta.url);
const read = (p: string) => readFileSync(new URL(p, TARGET));
const MODULE = await engineModule();

void worldTest("a shipped script's bots log in over the engine's link and walk to work, none faulting", async () => {
    if (MODULE === null) throw new Error("no engine in this build: target/engine/lab.wasm is empty");
    const world = await loadWorld(read("sandbox/world-runtime.js").toString("utf8"), read("sandbox/world.wasm"));
    const bundle = read("lab-bundle/radium/world.bundle");
    await world.boot(
        new Int8Array(bundle.buffer, bundle.byteOffset, bundle.byteLength),
        "uranium.conf",
        "lockstep=true\nboot_seed=1\nclock_origin=1735689600000\ndigest=false\nnpc_sleep=true",
    );
    await world.seed("1");
    const engine = new Engine(MODULE);
    engine.realm(false, {
        walk: read("lab-nav/radium/walk"),
        cut: read("lab-nav/radium/cut"),
        edges: read("lab-nav/radium/edges"),
        labels: read("lab-nav/radium/lbl"),
        paid: read("lab-nav/radium/paid"),
        sites: read("lab-nav/radium/sitelist"),
        placement: read("lab-place/radium.tsv").toString("utf8"),
    });
    const source = readFileSync(new URL("../scripts/woodcutter.ts", import.meta.url), "utf8");
    const compiled = compileModules(new Map([["script.ts", source]]), "script.ts");
    assert.ok(compiled.ok);
    const program = engine.program(irJson(compiled.program));
    const link = new EngineLink(world, engine, "radium");
    const BOTS = 2;
    for (let i = 0; i < BOTS; i++) {
        const name = `Labbot${String(i)}`;
        world.character(
            `username=${name}\npassword=lab\ngroup=10\nx=${String(120 + i)}\ny=648\nlevel=\ninventory=87:1\nbank=`,
        );
        assert.ok(world.hostedToken(name, labToken(i)));
        engine.add(i + 1, program, "lab", name, labToken(i));
    }
    for (let t = 0; t < 60; t++) await link.tick();
    for (let i = 0; i < BOTS; i++) {
        const r = engine.report(i + 1);
        assert.ok(r !== null);
        assert.equal(r.fault, null, `bot ${String(i)} faulted`);
        assert.equal(r.life, "running");
        assert.ok(r.inWorld);
        assert.notDeepEqual(r.at, [120 + i, 648], `bot ${String(i)} walked`);
        // Its status, as its script set it: each line its template's index and values, the template's parts the IR's.
        const notes = engine.notes(i + 1, -1, 0);
        assert.ok(notes?.status, `bot ${String(i)} has a status`);
        const templates = compiled.program.templates ?? null;
        const shown: string[] = notes.status.lines.map((l): string => lineText(l, templates));
        assert.deepEqual(shown, ["**0** willow logs carried", "0 trips to the bank"], "its markdown as written");
        assert.equal(engine.notes(i + 1, notes.seq, 0)?.status, undefined, "the same count: not sent again");
    }
    assert.equal(engine.world().tick, 59);
});

void worldTest("the engine refuses a realm's files of another version or world, naming the file", () => {
    if (MODULE === null) throw new Error("no engine in this build: target/engine/lab.wasm is empty");
    const nav = (realm: string, f: string) => read(`lab-nav/${realm}/${f}`);
    const files = (sites: Buffer, placement: string) => ({
        walk: nav("radium", "walk"),
        cut: nav("radium", "cut"),
        edges: nav("radium", "edges"),
        labels: nav("radium", "lbl"),
        paid: nav("radium", "paid"),
        sites,
        placement,
    });
    const placement = read("lab-place/radium.tsv").toString("utf8");
    // As RulerWorld wrote it before its version row and the rules' idle time-out.
    const old = placement
        .split("\n")
        .filter((l) => !l.startsWith("version\t"))
        .map((l) => (l.startsWith("rules\t") ? l.split("\t").slice(0, 8).join("\t") : l))
        .join("\n");
    assert.throws(
        () => new Engine(MODULE).realm(false, files(nav("radium", "sitelist"), old)),
        /^Error: the engine's realm: the placement: no version row before row 2, a file older than version 3$/,
    );
    assert.throws(
        () => new Engine(MODULE).realm(false, files(nav("kimchi", "sitelist"), placement)),
        /^Error: the engine's realm: sitelist: no sites file of version 2 of the walk file's world$/,
    );
    return Promise.resolve();
});

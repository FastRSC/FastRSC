// The lab's side of the engine's conformance test (sandbox's EngineConformanceTest): the lab's two modules on one link
// (engine.ts), a shipped script run by bots, each printed first as `bot <name> <hosted token> <character, base64>` for
// the JVM's side to set up its own so; then each step's commands as `step <n> <hex>`, the bytes the engine answered the
// world's TICK with (none for a step without one). The JVM's side prints fastrsc-hosted's for the same script, seed and
// start, and the test holds the two the same.
//
//     node src/lab/bots/game/conformance.ts <script> <bots> <steps> <seed>
//
// It reads what Gradle puts in target/ for the lab's tests (engineLink.test.ts). A bot that faulted, is not running or
// is not in the world at the end fails it.
import {readFileSync} from "node:fs";
import {irJson} from "../lang/export.ts";
import {compileModules} from "../lang/modules.ts";
import {Engine, EngineLink, engineModule, labToken} from "./engine.ts";
import {loadWorld} from "./module.ts";

const args = process.argv.slice(2);
const [script, botsText, stepsText, seed] = args;
const BOTS = Number(botsText);
const STEPS = Number(stepsText);
if (args.length !== 4 || !(BOTS > 0) || !(STEPS > 0))
    throw new Error("usage: conformance.ts <script> <bots> <steps> <seed>");

const TARGET = new URL("../../../../target/", import.meta.url);
const read = (p: string) => readFileSync(new URL(p, TARGET));
const hex = (b: Uint8Array) => Buffer.from(b.buffer, b.byteOffset, b.byteLength).toString("hex");

const module = await engineModule();
if (module === null) throw new Error("no engine in this build: target/engine/lab.wasm is empty");
const world = await loadWorld(read("sandbox/world-runtime.js").toString("utf8"), read("sandbox/world.wasm"), {
    out: (l) => console.error(l),
    err: (l) => console.error(l),
});
const bundle = read("lab-bundle/radium/world.bundle");
await world.boot(
    new Int8Array(bundle.buffer, bundle.byteOffset, bundle.byteLength),
    "uranium.conf",
    `lockstep=true\nboot_seed=${seed}\nclock_origin=1735689600000\ndigest=false\nnpc_sleep=true`,
);
await world.seed(seed);
const engine = new Engine(module);
engine.realm(false, {
    walk: read("lab-nav/radium/walk"),
    cut: read("lab-nav/radium/cut"),
    edges: read("lab-nav/radium/edges"),
    labels: read("lab-nav/radium/lbl"),
    paid: read("lab-nav/radium/paid"),
    sites: read("lab-nav/radium/sitelist"),
    placement: read("lab-place/radium.tsv").toString("utf8"),
});
const source = readFileSync(new URL(`../scripts/${script}.ts`, import.meta.url), "utf8");
const compiled = compileModules(new Map([[`${script}.ts`, source]]), `${script}.ts`);
if (!compiled.ok) throw new Error(compiled.errors.map((e) => e.message).join("; "));
const program = engine.program(irJson(compiled.program));
const link = new EngineLink(world, engine, "radium");
for (let i = 0; i < BOTS; i++) {
    const name = `Labbot${String(i)}`;
    const character = `username=${name}\npassword=lab\ngroup=10\nx=${String(120 + i)}\ny=648\nlevel=\ninventory=87:1\nbank=`;
    world.character(character);
    if (!world.hostedToken(name, labToken(i))) throw new Error(`no character ${name}`);
    engine.add(i + 1, program, "lab", name, labToken(i));
    // The JVM's side sets its characters up so.
    console.log(`bot ${name} ${labToken(i)} ${Buffer.from(character).toString("base64")}`);
}
for (let n = 0; n < STEPS; n++) console.log(`step ${String(n)} ${hex(await link.tick())}`);
for (let i = 0; i < BOTS; i++) {
    const r = engine.report(i + 1);
    if (r?.fault != null || r?.life !== "running" || !r.inWorld)
        throw new Error(`bot ${String(i)}: ${JSON.stringify(r && {life: r.life, fault: r.fault, inWorld: r.inWorld})}`);
}

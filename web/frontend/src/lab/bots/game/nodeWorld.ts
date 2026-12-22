// The lab's worlds on Node, for its tests: the module, its runtime and each realm's lab bundle as the build puts them in
// target/ (:web:frontend:worldModule, :web:frontend:labBundle), and the hosted engine its bots run on with the realm's
// walker files and placement (:web:frontend:engineWasm, :realm-bake's labNav and labPlace).
import {appendFileSync, existsSync, mkdirSync, readFileSync} from "node:fs";
import {join} from "node:path";
import {type TestContext, test} from "node:test";
import type {Realm} from "../lang/api.ts";
import {Engine, engineModule} from "./engine.ts";
import {loadWorld} from "./module.ts";
import type {WorldSource} from "./session.ts";

const TARGET = new URL("../../../../target/", import.meta.url);

function read(path: string): Buffer {
    const url = new URL(path, TARGET);
    try {
        return readFileSync(url);
    } catch (e) {
        throw new Error(`${url.pathname} is not there: Gradle's :web:frontend:worldTest puts it there`, {cause: e});
    }
}

const PUBLIC = process.env.FASTRSC_PUBLIC === "true";
/** The engine's module, null in a build without it (engine.ts). */
const ENGINE = await engineModule();

/**
 * In the public mode (-Pfastrsc.public), with no test data root, there is no lab bundle, and in a snapshot's build no
 * engine: the tests that boot the world are skipped, and listed for the build's report (buildSrc's MissingInputsReport).
 * Else a missing file fails the test.
 */
const MISSING = !PUBLIC
    ? null
    : !existsSync(new URL("lab-bundle/radium/world.bundle", TARGET))
      ? "fastrsc.dataRoot"
      : ENGINE === null
        ? "the hosted engine (bot-lang-rs/engine/lab)"
        : null;
export const NO_WORLD = MISSING !== null;

/**
 * What the hosted engine does not do yet that a test of the lab's holds it to, by the tests' names: such a test runs and
 * is reported to do, with what it lacks, not failed.
 */
const ENGINE_GAPS: [RegExp, string][] = [];

/** The options of a test of `name`: to do where it holds the engine to what it does not do yet. */
export function engineGap(name: string): {todo?: string} {
    const gap = ENGINE_GAPS.find(([re]) => re.test(name));
    return gap ? {todo: `engine: ${gap[1]}`} : {};
}

/**
 * A test that boots the world, skipped when there is {@link NO_WORLD}; past `timeout` ms, when given, it fails in place
 * of the run's own limit.
 */
export function worldTest(name: string, fn: (t: TestContext) => Promise<void>, timeout?: number): Promise<void> {
    if (!NO_WORLD) return test(name, {...(timeout === undefined ? {} : {timeout}), ...engineGap(name)}, fn);
    const dir = process.env.FASTRSC_MISSING_INPUTS;
    if (dir !== undefined && dir !== "") {
        mkdirSync(dir, {recursive: true});
        appendFileSync(join(dir, `node-${String(process.pid)}.tsv`), `${MISSING ?? ""}\t${name}\n`);
    }
    return test(name, {skip: `no ${MISSING ?? ""} (-Pfastrsc.public)`}, fn);
}

/** Each realm's world as the lab's tests boot it: its conf on the test data root. */
const CONFS: Record<Realm, string> = {radium: "uranium.conf", kimchi: "rsccoleslaw.conf"};

/** Each realm's engine, its files loaded once, for the runs of a test file one after another. */
const ENGINES = new Map<Realm, Engine>();

/** An engine of `realm`'s, its walker files and placement loaded. */
export function nodeEngine(realm: Realm): Engine {
    if (ENGINE === null) throw new Error("no engine in this build: target/engine/lab.wasm is empty");
    const e = new Engine(ENGINE);
    const nav = (f: string) => new Uint8Array(read(`lab-nav/${realm}/${f}`));
    const [walk, cut, edges, labels, paid, sites] = ["walk", "cut", "edges", "lbl", "paid", "sitelist"].map(nav);
    const placement = read(`lab-place/${realm}.tsv`).toString("utf8");
    e.realm(realm === "kimchi", {walk, cut, edges, labels, paid, sites, placement});
    return e;
}

/**
 * The realm's world as the lab's runs boot it (session.ts), a fresh instance of the module each, its conf's keys
 * `overrides` set over it; its bots on the realm's one engine, or with `own`, on an engine of their own, as a worker of
 * its own has: one run at a time on each.
 */
export function nodeWorldSource(realm: Realm = "radium", own = false, overrides?: Record<string, string>): WorldSource {
    const runtime = read("sandbox/world-runtime.js").toString("utf8");
    const wasm = read("sandbox/world.wasm");
    let engine = own ? undefined : ENGINES.get(realm);
    if (engine === undefined) {
        engine = nodeEngine(realm);
        if (!own) ENGINES.set(realm, engine);
    }
    return {
        load: () => loadWorld(runtime, wasm),
        realm,
        bundle: read(`lab-bundle/${realm}/world.bundle`),
        conf: CONFS[realm],
        overrides,
        engine,
    };
}

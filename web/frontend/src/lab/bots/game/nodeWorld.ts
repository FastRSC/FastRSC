// The lab's worlds on Node, for its tests: the module, its runtime and each realm's lab bundle as the build puts them in
// target/ (:web:frontend:worldModule, :web:frontend:labBundle), and the client's collision from the stock bake.
import {appendFileSync, existsSync, mkdirSync, readFileSync} from "node:fs";
import {join} from "node:path";
import {type TestContext, test} from "node:test";
import {gunzipSync} from "node:zlib";
import {type Collision, type CollisionJson, layoutOf} from "../../../world/play/collision.ts";
import type {Landscape} from "../../../world/stock/minimapLoad.ts";
import type {Realm} from "../lang/api.ts";
import {LabWorld} from "./lab.ts";
import {loadWorld} from "./module.ts";
import type {WorldSource} from "./session.ts";

const TARGET = new URL("../../../../target/", import.meta.url);

function read(path: string): Buffer {
    const url = new URL(path, TARGET);
    try {
        return readFileSync(url);
    } catch (e) {
        throw new Error(`${url.pathname} is not there: Gradle's :web:frontend:test puts it there`, {cause: e});
    }
}

/**
 * In the public mode (-Pfastrsc.public), with no test data root, there is no lab bundle: the tests that boot the world
 * are skipped, and listed for the build's report (buildSrc's MissingInputsReport). Else a missing file fails the test.
 */
export const NO_WORLD =
    process.env.FASTRSC_PUBLIC === "true" && !existsSync(new URL("lab-bundle/radium/world.bundle", TARGET));

/** A test that boots the world, skipped when there is {@link NO_WORLD}. */
export function worldTest(name: string, fn: (t: TestContext) => Promise<void>): Promise<void> {
    if (!NO_WORLD) return test(name, fn);
    const dir = process.env.FASTRSC_MISSING_INPUTS;
    if (dir !== undefined && dir !== "") {
        mkdirSync(dir, {recursive: true});
        appendFileSync(join(dir, `node-${String(process.pid)}.tsv`), `fastrsc.dataRoot\t${name}\n`);
    }
    return test(name, {skip: "no test data root (-Pfastrsc.public)"}, fn);
}

/** The landscape's collision, every floor read on its first ask. */
export function nodeCollision(landscape: Landscape): Collision {
    const defs = JSON.parse(read("stock/collision.json").toString("utf8")) as CollisionJson;
    const floors = new Map<number, Uint8Array>();
    return {
        layout: layoutOf(defs, landscape),
        defs,
        floor(plane) {
            let f = floors.get(plane);
            if (f === undefined && plane >= 0 && plane < 4) {
                f = new Uint8Array(gunzipSync(read(`stock/collision-${landscape}-${plane}.bin`)));
                floors.set(plane, f);
            }
            return f ?? null;
        },
    };
}

/** Each realm's world as the lab's tests boot it: its conf on the test data root, and its landscape. */
const WORLDS: Record<Realm, {conf: string; landscape: Landscape}> = {
    radium: {conf: "uranium.conf", landscape: "authentic"},
    kimchi: {conf: "rsccoleslaw.conf", landscape: "custom"},
};

/** The realm's world as the lab's tests boot it, `overrides` its conf's settings past those. */
export async function bootLabWorld(realm: Realm = "radium", overrides: Record<string, string> = {}): Promise<LabWorld> {
    const world = await loadWorld(read("sandbox/world-runtime.js").toString("utf8"), read("sandbox/world.wasm"));
    const {conf, landscape} = WORLDS[realm];
    const bundle = read(`lab-bundle/${realm}/world.bundle`);
    return LabWorld.boot(world, realm, bundle, conf, nodeCollision(landscape), overrides);
}

/** The realm's world as the lab's runs boot it (session.ts), a fresh instance of the module each. */
export function nodeWorldSource(realm: Realm = "radium"): WorldSource {
    const runtime = read("sandbox/world-runtime.js").toString("utf8");
    const wasm = read("sandbox/world.wasm");
    const {conf, landscape} = WORLDS[realm];
    return {
        load: () => loadWorld(runtime, wasm),
        realm,
        bundle: read(`lab-bundle/${realm}/world.bundle`),
        conf,
        collision: nodeCollision(landscape),
    };
}

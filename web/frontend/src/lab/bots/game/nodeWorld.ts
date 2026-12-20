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
import {crossingsOf, readWalkCrossings} from "../../../world/play/walkFile.ts";
import type {RouteSource} from "./route.ts";
import {labDoors} from "./doors.ts";
import type {WorldSource} from "./session.ts";
import {Walker, walkerModule} from "./walker.ts";

const TARGET = new URL("../../../../target/", import.meta.url);

function read(path: string): Buffer {
    const url = new URL(path, TARGET);
    try {
        return readFileSync(url);
    } catch (e) {
        throw new Error(`${url.pathname} is not there: Gradle's :web:frontend:test puts it there`, {cause: e});
    }
}

const PUBLIC = process.env.FASTRSC_PUBLIC === "true";
/** The walker's module, null in a build without it (walker.ts). */
const WALKER = await walkerModule();

/**
 * In the public mode (-Pfastrsc.public), with no test data root, there is no lab bundle, and in a snapshot's build no
 * walker: the tests that boot the world are skipped, and listed for the build's report (buildSrc's MissingInputsReport).
 * Else a missing file fails the test.
 */
const MISSING = !PUBLIC
    ? null
    : !existsSync(new URL("lab-bundle/radium/world.bundle", TARGET))
      ? "fastrsc.dataRoot"
      : WALKER === null
        ? "the walker (bot-lang-rs/walk)"
        : null;
export const NO_WORLD = MISSING !== null;

/**
 * A test that boots the world, skipped when there is {@link NO_WORLD}; past `timeout` ms, when given, it fails in place
 * of the run's own limit.
 */
export function worldTest(name: string, fn: (t: TestContext) => Promise<void>, timeout?: number): Promise<void> {
    if (!NO_WORLD) return test(name, timeout === undefined ? {} : {timeout}, fn);
    const dir = process.env.FASTRSC_MISSING_INPUTS;
    if (dir !== undefined && dir !== "") {
        mkdirSync(dir, {recursive: true});
        appendFileSync(join(dir, `node-${String(process.pid)}.tsv`), `${MISSING ?? ""}\t${name}\n`);
    }
    return test(name, {skip: `no ${MISSING ?? ""} (-Pfastrsc.public)`}, fn);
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

/** Each realm's routes, as the lab's tests route: its walker file (:realm-bake's labNav) and its crossings, read once. */
const ROUTES = new Map<Realm, RouteSource>();

function routes(realm: Realm): RouteSource {
    let r = ROUTES.get(realm);
    if (r === undefined) {
        r = newRoutes(realm);
        ROUTES.set(realm, r);
    }
    return r;
}

/** The realm's routes over a walker of their own. */
function newRoutes(realm: Realm): RouteSource {
    if (WALKER === null) return "no walker in this build";
    const [walk, cut, edges, labels, paid, sites] = ["walk", "cut", "edges", "lbl", "paid", "sitelist"].map(
        (f) => new Uint8Array(read(`lab-nav/${realm}/${f}`)),
    );
    const file = crossingsOf(readWalkCrossings(walk));
    const files = {walk, cut, edges, labels, paid, sites};
    return {planner: new Walker(WALKER, files, file, labDoors(realm))};
}

/** The realm's world as the lab's tests boot it, `overrides` its conf's settings past those. */
export async function bootLabWorld(realm: Realm = "radium", overrides: Record<string, string> = {}): Promise<LabWorld> {
    const world = await loadWorld(read("sandbox/world-runtime.js").toString("utf8"), read("sandbox/world.wasm"));
    const {conf, landscape} = WORLDS[realm];
    const bundle = read(`lab-bundle/${realm}/world.bundle`);
    const lab = await LabWorld.boot(world, realm, bundle, conf, nodeCollision(landscape), overrides);
    lab.routes = routes(realm);
    return lab;
}

/**
 * The realm's world as the lab's runs boot it (session.ts), a fresh instance of the module each; routing over the
 * realm's one walker, or with `own`, over a walker of its own, as a worker of its own has.
 */
export function nodeWorldSource(realm: Realm = "radium", own = false): WorldSource {
    const runtime = read("sandbox/world-runtime.js").toString("utf8");
    const wasm = read("sandbox/world.wasm");
    const {conf, landscape} = WORLDS[realm];
    return {
        load: () => loadWorld(runtime, wasm),
        realm,
        bundle: read(`lab-bundle/${realm}/world.bundle`),
        conf,
        collision: nodeCollision(landscape),
        routes: own ? newRoutes(realm) : routes(realm),
    };
}

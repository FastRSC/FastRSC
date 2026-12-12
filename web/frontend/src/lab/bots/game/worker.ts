// The lab's worker: one run of the world at a time (session.ts), ticked on demand. The page sends what it wants
// (protocol.ts) and draws each tick's snapshot; how fast the worker ticks is the page's to say, what happens in a tick
// is the run's.
import {asset, fetchScenery, setAssetRoot} from "@world3d/api";
import {fetchDoorData} from "@world3d/World3DDoors";
import {EMPTY_WORLD} from "@livemap/worldPools";
import {BakedPlaces, drawnWorld} from "../../../world/ownWorld.ts";
import {loadCollision} from "../../../world/play/collisionLoad.ts";
import type {Collision} from "../../../world/play/collision.ts";
import {TICK_MS} from "./lab.ts";
import {loadWorld} from "./module.ts";
import type {FromWorker, Snapshot, ToWorker} from "./protocol.ts";
import {LIBRARY_COMPILED} from "../scriptSources.ts";
import {LabSession, type WorldSource} from "./session.ts";

const FLOOR_ROWS = 944;
const HITS = 3;
/** At most one snapshot this often while running, ms: a 64× world ticks faster than a page draws. */
const SNAPSHOT_MS = 30;

const post = (m: FromWorker) => postMessage(m);

let source: WorldSource | null = null;
let session: LabSession | null = null;
let baked = BakedPlaces.NONE;
let running = false;
let speed = 1;
let timer: ReturnType<typeof setTimeout> | undefined;
/** The work in hand, in order: a start, a tick. One at a time, so no message lands in the middle of a tick. */
let queue: Promise<void> = Promise.resolve();
let lastPost = 0;

async function boot(m: Extract<ToWorker, {k: "boot"}>): Promise<void> {
    const t0 = performance.now();
    setAssetRoot(m.root, true);
    const fetched = async (path: string) => {
        const r = await fetch(asset(path));
        if (!r.ok) throw new Error(`${path}: ${String(r.status)}`);
        return r;
    };
    const bytes = async (path: string) => new Uint8Array(await (await fetched(path)).arrayBuffer());
    const [runtime, wasm, bundle, about, collision] = await Promise.all([
        fetched("/api/lab/world-runtime.js").then((r) => r.text()),
        bytes("/api/lab/world.wasm"),
        bytes("/api/lab/world.bundle"),
        fetched("/api/lab/world.json").then((r) => r.json() as Promise<{conf: string}>),
        everyFloor(),
    ]);
    // The world logs what it does on its standard error (GameWorld.log): the page's console has it as its log.
    const load = () => loadWorld(runtime, wasm, {out: (l) => console.log(l), err: (l) => console.log(l)});
    source = {load, bundle, conf: about.conf, collision};
    void Promise.all([fetchScenery(), fetchDoorData()]).then(([scenery, doors]) => {
        baked = new BakedPlaces(
            scenery.map((p) => ({id: p.id, x: p.x, z: p.floor * FLOOR_ROWS + p.z, dir: p.dir})),
            (doors?.boundaries ?? []).map((p) => ({id: p.id, x: p.x, z: p.floor * FLOOR_ROWS + p.z, dir: p.dir})),
        );
    });
    post({k: "booted", ms: Math.round(performance.now() - t0)});
}

/** The landscape's collision, every floor in: a floor that came in during a run would change what its bot can walk. */
async function everyFloor(): Promise<Collision> {
    let wake: () => void = () => undefined;
    const c = await loadCollision("authentic", () => wake());
    while ([0, 1, 2, 3].some((p) => c.floor(p) === null)) {
        await new Promise<void>((resolve) => {
            wake = resolve;
        });
    }
    return c;
}

/** `work` after what is in hand; a failure stops the run and the page is told why. */
function then(work: () => Promise<void>): void {
    queue = queue.then(work).catch((e: unknown) => {
        running = false;
        console.error(e);
        post({k: "error", message: `the world stopped: ${String(e)}`});
        snapshot();
    });
}

function schedule(): void {
    clearTimeout(timer);
    if (!running) return;
    const due = performance.now() + TICK_MS / speed;
    then(async () => {
        if (!running || !session) return;
        await session.step();
        if (session.bot.stopped !== null) running = false;
        if (performance.now() - lastPost >= SNAPSHOT_MS || !running) snapshot();
        timer = setTimeout(schedule, Math.max(0, due - performance.now()));
    });
}

function snapshot(): void {
    if (!session) return;
    lastPost = performance.now();
    const {bot, script} = session;
    const v = bot.client.view;
    const hits = v?.client.stats ? {current: v.client.stats.current[HITS], max: v.client.stats.base[HITS]} : null;
    const s: Snapshot = {
        k: "tick",
        tick: bot.tick,
        seed: session.origin.seed,
        world: v ? drawnWorld({...EMPTY_WORLD, tick: v.tick}, [{view: v, tickOffset: 0}], baked) : EMPTY_WORLD,
        name: bot.client.name,
        at: v ? {x: v.self.x, y: v.self.y} : null,
        hits,
        inventory: (v?.client.inventory ?? []).map((i) => ({id: i.id, amount: i.amount, wielded: i.wielded})),
        log: bot.log.slice(-40),
        evals: bot.evals.slice(-40),
        run: bot.runFor === script ? bot.run : null,
        runSource: bot.runFor === script ? script.program.source : null,
        state: script.state,
        stopped: bot.stopped,
        running,
    };
    post(s);
}

onmessage = (e: MessageEvent<ToWorker>) => {
    const m = e.data;
    switch (m.k) {
        case "boot":
            then(() => boot(m));
            break;
        case "open":
            running = false;
            clearTimeout(timer);
            then(async () => {
                if (!source) return;
                session = null;
                session = await LabSession.start(
                    source,
                    {seed: m.seed, template: m.template, source: m.source},
                    LIBRARY_COMPILED,
                );
                snapshot();
            });
            break;
        case "edit": {
            const why = session?.input({k: "edit", source: m.source});
            if (why) post({k: "error", message: why});
            break;
        }
        case "poke":
            session?.input({k: "poke", poke: m.poke});
            break;
        case "run":
            running = m.on && session !== null && session.bot.stopped === null;
            schedule();
            snapshot();
            break;
        case "speed":
            speed = m.times;
            break;
        case "step":
            if (!running)
                then(async () => {
                    await session?.step();
                    snapshot();
                });
            break;
    }
};
post({k: "listening"});

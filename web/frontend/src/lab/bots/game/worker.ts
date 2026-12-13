// The lab's worker: one run of the world at a time (session.ts), ticked on demand. The page sends what it wants
// (protocol.ts) and draws each tick's snapshot; how fast the worker ticks is the page's to say, what happens in a tick
// is the run's.
import {asset, fetchScenery, setAssetRoot} from "@world3d/api";
import {fetchDoorData} from "@world3d/World3DDoors";
import {EMPTY_WORLD} from "@livemap/worldPools";
import {BakedPlaces, drawnWorld} from "../../../world/ownWorld.ts";
import {loadCollision} from "../../../world/play/collisionLoad.ts";
import type {Collision} from "../../../world/play/collision.ts";
import type {Landscape} from "../../../world/stock/minimapLoad.ts";
import type {Realm} from "../lang/api.ts";
import {TICK_MS} from "./lab.ts";
import {loadWorld} from "./module.ts";
import type {FromWorker, Snapshot, ToWorker} from "./protocol.ts";
import {LIBRARY_COMPILED} from "../scriptSources.ts";
import {randomSeed} from "./seed.ts";
import {LabSession, type Booted, type WorldSource} from "./session.ts";
import {StartRefused} from "./start.ts";

const FLOOR_ROWS = 944;
const HITS = 3;
/** At most one snapshot this often while running, ms: a 64× world ticks faster than a page draws. */
const SNAPSHOT_MS = 30;
/** How far behind its schedule the world may fall and still catch up, ms. */
const BEHIND_MS = 100;

const post = (m: FromWorker) => postMessage(m);

/** Each realm's world, once booted, and its scenery and doors as baked, once in. */
const worlds = new Map<Realm, {source: WorldSource; baked: BakedPlaces}>();
let session: LabSession | null = null;
let running = false;
let speed = 1;
let timer: ReturnType<typeof setTimeout> | undefined;
/** The work in hand, in order: a start, a tick. One at a time, so no message lands in the middle of a tick. */
let queue: Promise<void> = Promise.resolve();
let lastPost = 0;
/**
 * The first run's world, booted from a seed of its own while the page loads: the first open takes it when it names no
 * seed and is of its realm, and lets it go else. No other world is booted ahead.
 */
let early: {realm: Realm; booted: Promise<Booted>} | null = null;
/** When the next tick is due, `performance.now()`'s ms. */
let due = 0;

/** The realm's world, fetched from its bake at `root` the first time. */
async function boot(realm: Realm, root: string): Promise<{source: WorldSource; baked: BakedPlaces}> {
    const known = worlds.get(realm);
    if (known) return known;
    setAssetRoot(root, true);
    const fetched = async (path: string) => {
        const r = await fetch(asset(path));
        if (!r.ok) throw new Error(`${path}: ${String(r.status)}`);
        return r;
    };
    const bytes = async (path: string) => new Uint8Array(await (await fetched(path)).arrayBuffer());
    const about = fetched("/api/lab/world.json").then((r) => r.json() as Promise<{conf: string; landscape: Landscape}>);
    const [runtime, wasm, bundle, collision, {conf}] = await Promise.all([
        fetched("/api/lab/world-runtime.js").then((r) => r.text()),
        bytes("/api/lab/world.wasm"),
        bytes("/api/lab/world.bundle"),
        about.then((a) => everyFloor(a.landscape)),
        about,
    ]);
    // The world logs what it does on its standard error (GameWorld.log): the page's console has it as its log.
    const load = () => loadWorld(runtime, wasm, {out: (l) => console.log(l), err: (l) => console.log(l)});
    const world = {source: {load, realm, bundle, conf, collision}, baked: BakedPlaces.NONE};
    worlds.set(realm, world);
    void Promise.all([fetchScenery(), fetchDoorData()]).then(([scenery, doors]) => {
        world.baked = new BakedPlaces(
            scenery.map((p) => ({id: p.id, x: p.x, z: p.floor * FLOOR_ROWS + p.z, dir: p.dir})),
            (doors?.boundaries ?? []).map((p) => ({id: p.id, x: p.x, z: p.floor * FLOOR_ROWS + p.z, dir: p.dir})),
        );
    });
    return world;
}

/** The landscape's collision, every floor in: a floor that came in during a run would change what its bot can walk. */
async function everyFloor(landscape: Landscape): Promise<Collision> {
    let wake: () => void = () => undefined;
    const c = await loadCollision(landscape, () => wake());
    while ([0, 1, 2, 3].some((p) => c.floor(p) === null)) {
        await new Promise<void>((resolve) => {
            wake = resolve;
        });
    }
    return c;
}

/** A world of `realm` booting for the first run. */
function bootEarly(realm: Realm, source: WorldSource): void {
    const booted = LabSession.boot(source, randomSeed());
    // A failure is the run's that takes it.
    void booted.catch(() => undefined);
    early = {realm, booted};
}

/** `work` after what is in hand; a failure stops the run and the page is told why. */
function then(work: () => Promise<void>): void {
    queue = queue.then(work).catch((e: unknown) => {
        running = false;
        console.error(e);
        post({k: "error", message: `the world stopped: ${String(e)}`});
        return snapshot();
    });
}

function schedule(): void {
    clearTimeout(timer);
    if (!running) return;
    const interval = TICK_MS / speed;
    const now = performance.now();
    // Each tick is due a tick after the last one was, not after it ran, so a timer firing late costs the rate nothing;
    // one too far behind, or due later than a tick from now, starts the count afresh.
    if (due < now - BEHIND_MS || due > now + interval) due = now;
    due += interval;
    then(async () => {
        if (!running || !session) return;
        await session.step();
        if (session.bot.stopped !== null) running = false;
        if (performance.now() - lastPost >= SNAPSHOT_MS || !running) await snapshot();
        timer = setTimeout(schedule, Math.max(0, due - performance.now()));
    });
}

async function snapshot(): Promise<void> {
    if (!session) return;
    lastPost = performance.now();
    const at = session;
    const character = await at.character();
    if (session !== at) return;
    const {bot, script} = at;
    const v = bot.client.view;
    const hits = v?.client.stats ? {current: v.client.stats.current[HITS], max: v.client.stats.base[HITS]} : null;
    const s: Snapshot = {
        k: "tick",
        tick: bot.tick,
        seed: at.origin.seed,
        world: v
            ? drawnWorld({...EMPTY_WORLD, tick: v.tick}, [{view: v, tickOffset: 0}], worlds.get(at.world.realm)?.baked)
            : EMPTY_WORLD,
        name: bot.client.name,
        at: v ? {x: v.self.x, y: v.self.y} : null,
        hits,
        held: bot.client.held(),
        character,
        answers: at.answers(),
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

/**
 * A paused run is at a tick boundary: an input on the world is made now, as the next tick would make it first, and
 * shown to the bot's client and the page at once.
 */
function madeWhilePaused(): void {
    if (running) return;
    then(async () => {
        await session?.applyInputs();
        await snapshot();
    });
}

onmessage = (e: MessageEvent<ToWorker>) => {
    const m = e.data;
    switch (m.k) {
        case "boot":
            then(async () => {
                const t0 = performance.now();
                const {source} = await boot(m.realm, m.root);
                post({k: "booted", ms: Math.round(performance.now() - t0)});
                bootEarly(m.realm, source);
            });
            break;
        case "open":
            running = false;
            clearTimeout(timer);
            then(async () => {
                session = null;
                const {source} = await boot(m.realm, m.root);
                const taken = early;
                early = null;
                const ready = m.seed === null && taken?.realm === m.realm ? await taken.booted : null;
                const seed = m.seed ?? ready?.seed ?? randomSeed();
                try {
                    session = await LabSession.start(source, {seed, source: m.source}, LIBRARY_COMPILED, false, ready);
                } catch (e) {
                    if (!(e instanceof StartRefused)) throw e;
                    post({k: "error", message: e.message});
                    return;
                }
                const {fatigue, openpkPoints} = session.world.flags;
                post({k: "started", quests: session.quests(), traits: {fatigue, openpkPoints}});
                await snapshot();
            });
            break;
        case "edit": {
            const why = session?.input({k: "edit", source: m.source});
            if (why) post({k: "error", message: why});
            break;
        }
        case "poke":
            session?.input({k: "poke", poke: m.poke});
            madeWhilePaused();
            break;
        case "character":
            session?.input({k: "character", n: m.n, edit: m.edit});
            madeWhilePaused();
            break;
        case "run":
            running = m.on && session !== null && session.bot.stopped === null;
            schedule();
            then(snapshot);
            break;
        case "speed":
            speed = m.times;
            break;
        case "step":
            if (!running)
                then(async () => {
                    await session?.step();
                    await snapshot();
                });
            break;
    }
};
post({k: "listening"});

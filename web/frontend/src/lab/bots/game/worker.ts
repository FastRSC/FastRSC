// The lab's worker: one run of the world at a time (session.ts), ticked on demand. The page sends what it wants
// (protocol.ts) and draws each tick's snapshot; how fast the worker ticks is the page's to say, what happens in a tick
// is the run's.
import {asset, fetchScenery, setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import {fetchDoorData} from "@rsc-map-renderer/world3d/World3DDoors.ts";
import {EMPTY_WORLD, type WorldPools} from "@rsc-map-renderer/livemap/worldPools.ts";
import {BakedPlaces, drawnWorld} from "../../../world/ownWorld.ts";
import {loadCollision} from "../../../world/play/collisionLoad.ts";
import type {Collision} from "../../../world/play/collision.ts";
import {crossingsOf, readWalkCrossings} from "../../../world/play/walkFile.ts";
import {routesAnswer} from "../../planner/answer.ts";
import type {RoutesAnswer} from "../../planner/routes.ts";
import {routeViewOf} from "./facts.ts";
import type {Landscape} from "../../../world/stock/minimapLoad.ts";
import {item, npc} from "../gamedata/index.ts";
import type {Realm} from "../lang/api.ts";
import {memoryChanged, memoryShown, profile, shown} from "../lang/machine.ts";
import {TICK_MS} from "./lab.ts";
import {loadWorld} from "./module.ts";
import {LAB_BOT, type FromWorker, type MemoryShown, type Snapshot, type ToWorker} from "./protocol.ts";
import type {RouteSource} from "./route.ts";
import {labDoors} from "./doors.ts";
import {randomSeed} from "./seed.ts";
import {LabSession, type Booted, type WorldSource} from "./session.ts";
import {StartRefused} from "./start.ts";
import {accountOf, Walker, walkerModule, type WalkFiles} from "./walker.ts";
import {openWindows} from "./windows.ts";

const FLOOR_ROWS = 944;
const HITS = 3;
/** At most one snapshot this often while running, ms: a 64× world ticks faster than a page draws. */
const SNAPSHOT_MS = 30;
/** At most one word of a replay's catching up this often, ms. */
const PROGRESS_MS = 100;
/** How far behind its schedule the world may fall and still catch up, ms. */
const BEHIND_MS = 100;

const post = (m: FromWorker) => postMessage(m);

// Each tick keeps what its run took, call by call, for its record (ticks.ts): a tick looked at is shown so.
profile(true);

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
 * Whether the page has drawn the last snapshot posted: a running world's next waits for it, so a page slower than the
 * world draws its latest state, not a queue of older ones. `owed`: one was wanted meanwhile, posted once the page has
 * drawn. A paused world's goes at once: a pause shows without waiting on a snapshot of the run before it.
 */
let drawn = true;
let owed = false;
/**
 * The first run's world, booted from a seed of its own while the page loads: the first open takes it when it names no
 * seed and is of its realm, and lets it go else. No other world is booted ahead.
 */
let early: {realm: Realm; booted: Promise<Booted>} | null = null;
/** When the next tick is due, `performance.now()`'s ms. */
let due = 0;
/** Whether the next snapshot shows memory whether or not it changed: a run's first. */
let memoryOwed = true;

/** The memory changed since the last snapshot and all of it as shown; null for no change, unless a run's first. */
function memorySnapshot(): Snapshot["memory"] {
    const saved = memoryChanged();
    if (saved.length === 0 && !memoryOwed) return null;
    memoryOwed = false;
    const shownOf: MemoryShown = {
        bot: memoryShown("bot", LAB_BOT),
        world: memoryShown("world", ""),
        user: memoryShown("user", ""),
    };
    return {saved, shown: shownOf};
}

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
    // The walker over the realm's hosted files, its world loaded here, ahead of any tick: where the build has the
    // walker and the bake the files. Without either the world's bots have no routes, and say why.
    const routes = walkerModule().then(async (module): Promise<RouteSource> => {
        if (module === null) return "no walker in this build";
        const part = async (name: string) => {
            const r = await fetch(asset(`/api/nav/${realm}.${name}`));
            if (r.status === 404) return null;
            if (!r.ok) throw new Error(`/api/nav/${realm}.${name}: ${String(r.status)}`);
            return new Uint8Array(await r.arrayBuffer());
        };
        const [walk, cut, edges, labels, paid, sites] = await Promise.all(
            ["walk", "cut", "edges", "lbl", "paid", "sitelist"].map(part),
        );
        if (walk === null || cut === null || edges === null || labels === null || paid === null || sites === null)
            return "no route planner files in this realm's bake";
        const files: WalkFiles = {walk, cut, edges, labels, paid, sites};
        const planner = new Walker(module, files, crossingsOf(readWalkCrossings(walk)), labDoors(realm));
        planner.load();
        return {planner};
    });
    const [runtime, wasm, bundle, collision, {conf}, walk] = await Promise.all([
        fetched("/api/lab/world-runtime.js").then((r) => r.text()),
        bytes("/api/lab/world.wasm"),
        bytes("/api/lab/world.bundle"),
        about.then((a) => everyFloor(a.landscape)),
        about,
        routes,
    ]);
    // The world logs what it does on its standard error (GameWorld.log): the page's console has it as its log.
    const load = () => loadWorld(runtime, wasm, {out: (l) => console.log(l), err: (l) => console.log(l)});
    const world = {source: {load, realm, bundle, conf, collision, routes: walk}, baked: BakedPlaces.NONE};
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

/** Whether `s` runs on: its script, if stopped, resumed at the next tick boundary, unless it cannot be. */
function resume(s: LabSession): boolean {
    if (!s.resumable()) return false;
    if (s.bot.stopped !== null) s.input({k: "resume"});
    return true;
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
        if (!running) return;
        timer = setTimeout(schedule, Math.max(0, due - performance.now()));
    });
}

async function snapshot(): Promise<void> {
    if (!session) return;
    if (!drawn && running) {
        owed = true;
        return;
    }
    owed = false;
    lastPost = performance.now();
    const at = session;
    const character = await at.character();
    const respawns = await at.world.respawns();
    if (session !== at) return;
    const {bot, script} = at;
    const v = bot.client.view;
    const hits = v?.client.stats ? {current: v.client.stats.current[HITS], max: v.client.stats.base[HITS]} : null;
    const s: Snapshot = {
        k: "tick",
        realm: at.world.realm,
        tick: bot.tick,
        seed: at.origin.seed,
        world: v
            ? npcsNamed(
                  drawnWorld(
                      {...EMPTY_WORLD, tick: v.tick},
                      [{view: v, tickOffset: 0, serverIndices: true}],
                      worlds.get(at.world.realm)?.baked,
                  ),
                  at.world.realm,
              )
            : EMPTY_WORLD,
        respawns,
        name: bot.client.name,
        at: v ? {x: v.self.x, y: v.self.y} : null,
        hits,
        held: bot.client.held(),
        screens: v ? openWindows(v.client, v.looks) : null,
        character,
        answers: at.answers(),
        log: bot.log.slice(-40),
        evals: bot.evals,
        uses: bot.uses.slice(),
        run: at.run(),
        runSource: at.runSource(),
        state: script ? shown(script.state) : {},
        stopped: bot.stopped,
        resumable: at.resumable(),
        running,
        memory: memorySnapshot(),
    };
    drawn = false;
    post(s);
}

/** `world` with each NPC named by its realm's def, as the live map's feed names one (BotLiveEncoder). */
function npcsNamed(world: WorldPools, realm: Realm): WorldPools {
    return {...world, npcs: world.npcs.map((n) => (n.name != null ? n : {...n, name: npc(n.id, realm).name}))};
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
                    const origin = {seed, files: m.files, entry: m.entry, memory: m.memory};
                    session = await LabSession.start(source, origin, false, ready);
                    memoryOwed = true;
                } catch (e) {
                    if (!(e instanceof StartRefused)) throw e;
                    post({k: "error", message: e.message});
                    return;
                }
                const {fatigue, openpkPoints} = session.world.flags;
                post({k: "started", quests: session.quests(), traits: {fatigue, openpkPoints}});
                running = m.run && resume(session);
                schedule();
                await snapshot();
            });
            break;
        case "edit": {
            const why = session?.input({k: "edit", files: m.files, entry: m.entry});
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
            // A pause stops the ticks now; a run starts after what is in hand, a run opening included. A stopped script
            // is paused: a run resumes it.
            if (!m.on) running = false;
            then(async () => {
                running = m.on && session !== null && resume(session);
                schedule();
                await snapshot();
            });
            break;
        case "speed":
            speed = m.times;
            break;
        case "drawn":
            drawn = true;
            if (owed) then(snapshot);
            break;
        case "route":
            then(() => {
                const s = session;
                const routes = s ? worlds.get(s.world.realm)?.source.routes : undefined;
                const answer = (a: RoutesAnswer | null, failed: string | null) =>
                    post({k: "routed", id: m.id, answer: a, failed});
                const hint = m.hint === null ? null : (s?.bot.hints.get(m.hint) ?? null);
                if (!s || (m.hint === null && !s.bot.client.view)) answer(null, "No bot logged in to plan for");
                else if (m.hint !== null && hint === null) answer(null, "The hint's state is no longer kept");
                else if (routes === undefined || typeof routes === "string") answer(null, routes ?? "No routes");
                else {
                    const realm = s.world.realm;
                    try {
                        const account = hint
                            ? accountOf(hint.state, (id) => item(id, realm).stackable)
                            : routeViewOf(s.bot.client, s.bot.refs, s.bot.followed).account();
                        answer(routesAnswer(routes.planner, realm, account, m.from, m.to, hint), null);
                    } catch (e) {
                        answer(null, e instanceof Error ? e.message : String(e));
                    }
                }
                return Promise.resolve();
            });
            break;
        case "inspect": {
            // Answered at once, between two ticks, not after the work in hand.
            const s = session;
            const record = s?.origin.seed === m.seed ? s.ticks.at(m.tick) : null;
            post({k: "inspected", seed: m.seed, tick: m.tick, record});
            break;
        }
        case "history": {
            const s = session;
            if (s) post({k: "history", origin: s.origin, log: s.log, end: s.tick});
            break;
        }
        case "replay":
            running = false;
            clearTimeout(timer);
            then(async () => {
                session = null;
                const t0 = performance.now();
                const {source} = await boot(m.realm, m.root);
                let s: LabSession;
                try {
                    s = await LabSession.start(source, m.origin);
                } catch (e) {
                    if (!(e instanceof StartRefused)) throw e;
                    post({k: "error", message: e.message});
                    return;
                }
                memoryOwed = true;
                const bootMs = Math.round(performance.now() - t0);
                const t1 = performance.now();
                let ticks = 0;
                const said = () =>
                    post({
                        k: "replaying",
                        tick: s.bot.tick,
                        to: m.to,
                        bootMs,
                        ms: Math.round(performance.now() - t1),
                        ticks,
                    });
                said();
                s.follow(m.log);
                await s.catchUp(m.to, m.end, () => {
                    ticks++;
                    if (performance.now() - lastPost >= PROGRESS_MS) {
                        lastPost = performance.now();
                        said();
                    }
                });
                said();
                session = s;
                const {fatigue, openpkPoints} = s.world.flags;
                post({k: "started", quests: s.quests(), traits: {fatigue, openpkPoints}});
                schedule();
                await snapshot();
            });
            break;
        case "cut":
            session?.follow([]);
            break;
        case "forget":
            session?.input({k: "forget", kind: m.kind});
            madeWhilePaused();
            break;
        case "step":
            if (!running)
                then(async () => {
                    if (session && resume(session)) await session.step();
                    await snapshot();
                });
            break;
    }
};
post({k: "listening"});

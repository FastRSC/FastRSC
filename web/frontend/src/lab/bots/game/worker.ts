// The lab's worker: one run of the world at a time (session.ts), its bots the hosted engine's, ticked on demand. The page
// sends what it wants (protocol.ts) and draws each tick's snapshot of the bot it shows; how fast the worker ticks is the
// page's to say, what happens in a tick is the run's.
import {asset, setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import {crossingsOf, readWalkCrossings} from "../../../world/play/walkFile.ts";
import {routesAnswer} from "../../planner/answer.ts";
import type {RoutesAnswer} from "../../planner/routes.ts";
import {accountOf, Walker, walkerModule} from "../../planner/walker.ts";
import {item} from "../gamedata/index.ts";
import type {Realm} from "../lang/api.ts";
import {drawnWorld, heldOf, screensOf} from "./drawn.ts";
import {Engine, engineModule, type RealmFiles} from "./engine.ts";
import {TICK_MS} from "./lab.ts";
import {loadWorld} from "./module.ts";
import type {FromWorker, MemoryShown, Snapshot, ToWorker} from "./protocol.ts";
import {randomSeed} from "./seed.ts";
import {LabSession, type Booted, type WorldSource} from "./session.ts";
import {StartRefused} from "./start.ts";

const HITS = 3;
/** At most one snapshot this often while running, ms: a 64× world ticks faster than a page draws. */
const SNAPSHOT_MS = 30;
/** How far behind its schedule the world may fall and still catch up, ms. */
const BEHIND_MS = 100;

const post = (m: FromWorker) => postMessage(m);

/** A realm's world once fetched, and the Route panel's planner over its files, made at its first ask. */
interface Fetched {
    source: WorldSource;
    files: RealmFiles;
    planner: Promise<Walker | string> | null;
}

/** Each realm's world, once fetched. */
const worlds = new Map<Realm, Fetched>();
/** The engine the bots run on, each realm's files loaded once; null in a build without it. */
let engine: Promise<Engine | null> | null = null;
let session: LabSession | null = null;
/** The bot the snapshots show. */
let shown = "";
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
/** Whether the next snapshot shows memory whether or not it changed: a run's first, or another bot's. */
let memoryOwed = true;

/** The memory changed since the last snapshot and all of it as shown; null for no change, unless owed. */
function memorySnapshot(s: LabSession): Snapshot["memory"] {
    const saved = s.engine.memoryChanged();
    if (saved.length === 0 && !memoryOwed) return null;
    memoryOwed = false;
    const shownOf: MemoryShown = {
        bot: s.engine.memoryShown("bot", shown),
        world: s.engine.memoryShown("world", ""),
        user: s.engine.memoryShown("user", ""),
    };
    return {saved, shown: shownOf};
}

/** The engine, its module compiled once; null in a build without it. */
function engineOf(): Promise<Engine | null> {
    engine ??= engineModule().then((m) => (m === null ? null : new Engine(m)));
    return engine;
}

/** The realm's world, fetched from its bake at `root` the first time; null in a build with no engine. */
async function boot(realm: Realm, root: string): Promise<Fetched | null> {
    const known = worlds.get(realm);
    if (known) return known;
    const e = await engineOf();
    if (e === null) return null;
    setAssetRoot(root, true);
    const fetched = async (path: string) => {
        const r = await fetch(asset(path));
        if (!r.ok) throw new Error(`${path}: ${String(r.status)}`);
        return r;
    };
    const bytes = async (path: string) => new Uint8Array(await (await fetched(path)).arrayBuffer());
    const nav = (part: string) => bytes(`/api/nav/${realm}.${part}`);
    const [runtime, wasm, bundle, {conf}, walk, cut, edges, labels, paid, sites, placement] = await Promise.all([
        fetched("/api/lab/world-runtime.js").then((r) => r.text()),
        bytes("/api/lab/world.wasm"),
        bytes("/api/lab/world.bundle"),
        fetched("/api/lab/world.json").then((r) => r.json() as Promise<{conf: string}>),
        nav("walk"),
        nav("cut"),
        nav("edges"),
        nav("lbl"),
        nav("paid"),
        nav("sitelist"),
        fetched("/api/lab/placement.tsv").then((r) => r.text()),
    ]);
    const files: RealmFiles = {walk, cut, edges, labels, paid, sites, placement};
    e.realm(realm === "kimchi", files);
    // The world logs what it does on its standard error (GameWorld.log): the page's console has it as its log.
    const load = () => loadWorld(runtime, wasm, {out: (l) => console.log(l), err: (l) => console.log(l)});
    const world: Fetched = {source: {load, realm, bundle, conf, engine: e}, files, planner: null};
    worlds.set(realm, world);
    return world;
}

/** The Route panel's planner over the realm's hosted files, made at its first ask; why there is none, else. */
function plannerOf(w: Fetched): Promise<Walker | string> {
    w.planner ??= walkerModule().then((module) => {
        if (module === null) return "no walker in this build";
        const {walk, cut, edges, labels, paid, sites} = w.files;
        const files = {walk, cut, edges, labels, paid, sites};
        const planner = new Walker(module, files, crossingsOf(readWalkCrossings(walk)));
        planner.load();
        return planner;
    });
    return w.planner;
}

/** A world of `realm` booting for the first run. */
function bootEarly(realm: Realm, source: WorldSource): void {
    const booted = LabSession.boot(source, randomSeed());
    // A failure is the run's that takes it.
    void booted.catch(() => undefined);
    early = {realm, booted};
}

/** Whether the bot shown runs on: its script, if stopped, resumed at the next tick boundary, unless it cannot be. */
function resume(s: LabSession): boolean {
    const b = s.bot(shown);
    if (!b?.resumable) return s.bots.some((x) => x.stopped === null);
    if (b.stopped !== null) s.input({k: "resume", name: b.name});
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
        if (!session.bots.some((b) => b.stopped === null)) running = false;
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
    const b = at.bot(shown) ?? at.bots.at(0) ?? null;
    const name = b?.name ?? shown;
    const character = b ? await at.character(name) : null;
    const respawns = await at.world.respawns();
    const looks = await at.world.looks();
    if (session !== at) return;
    const r = b?.report ?? null;
    const realm = at.world.realm;
    const tick = at.tick;
    const s: Snapshot = {
        k: "tick",
        realm,
        tick,
        seed: at.origin.seed,
        world: r
            ? drawnWorld(r, at.engine.world().places, tick, realm, new Set(respawns.map((n) => n.index)), looks)
            : {...drawnWorld0, tick},
        respawns,
        fleet: at.bots.map((x) => ({
            name: x.name,
            entry: x.entry,
            stopped: x.stopped,
            inWorld: x.report?.inWorld === true,
        })),
        name,
        at: r?.inWorld ? {x: r.at[0], y: r.at[1]} : null,
        hits: r?.inWorld ? {current: r.levels[HITS][0], max: r.levels[HITS][1]} : null,
        held: heldOf(r, at.world.flags.equipmentTab),
        screens: r ? screensOf(r) : null,
        character,
        answers: at.answers(name),
        log: b?.log.slice(-40) ?? [],
        evals: b?.evals ?? [],
        wake: b?.wake ?? null,
        slots: b?.slots ?? [],
        uses: b?.uses.slice() ?? [],
        run: b?.run ?? null,
        runSource: b?.runSource ?? null,
        state: b?.state ?? {},
        status: b?.status ?? null,
        notes: b?.notes.slice() ?? [],
        templates: b?.templates ?? null,
        stopped: b?.stopped ?? null,
        parked: b?.parked ?? null,
        resumable: b?.resumable ?? false,
        running,
        memory: memorySnapshot(at),
    };
    drawn = false;
    post(s);
}

const drawnWorld0 = {npcs: [], players: [], objects: [], wallObjects: [], groundItems: []};

/**
 * A paused run is at a tick boundary: an input on the world is made now, as the next tick would make it first, and
 * shown to the bots and the page at once.
 */
function madeWhilePaused(): void {
    if (running) return;
    then(async () => {
        await session?.applyInputs();
        await snapshot();
    });
}

/** `s` the run, its first bot shown unless it has the one shown. */
async function opened(s: LabSession): Promise<void> {
    session = s;
    if (!s.bot(shown)) shown = s.bots.at(0)?.name ?? "";
    memoryOwed = true;
    const {fatigue, openpkPoints} = s.world.flags;
    post({k: "started", quests: s.quests(), traits: {fatigue, openpkPoints}});
    schedule();
    await snapshot();
}

onmessage = (e: MessageEvent<ToWorker>) => {
    const m = e.data;
    switch (m.k) {
        case "boot":
            then(async () => {
                const t0 = performance.now();
                const w = await boot(m.realm, m.root);
                if (w === null) {
                    post({k: "nobots"});
                    return;
                }
                post({k: "booted", ms: Math.round(performance.now() - t0)});
                bootEarly(m.realm, w.source);
            });
            break;
        case "open":
            running = false;
            clearTimeout(timer);
            then(async () => {
                session?.close();
                session = null;
                const w = await boot(m.realm, m.root);
                if (w === null) return;
                const taken = early;
                early = null;
                const ready = m.seed === null && taken?.realm === m.realm ? await taken.booted : null;
                const seed = m.seed ?? ready?.seed ?? randomSeed();
                let s: LabSession;
                try {
                    s = await LabSession.start(
                        w.source,
                        {seed, files: m.files, bots: m.bots, memory: m.memory},
                        false,
                        ready,
                    );
                } catch (e) {
                    if (!(e instanceof StartRefused)) throw e;
                    post({k: "error", message: e.message});
                    return;
                }
                shown = m.bots.at(0)?.name ?? "";
                running = m.run && resume(s);
                await opened(s);
            });
            break;
        case "edit": {
            const why = session?.input({k: "edit", files: m.files});
            if (why) post({k: "error", message: why});
            break;
        }
        case "add": {
            const why = session?.input({k: "add", bot: m.bot});
            if (why) post({k: "error", message: why});
            madeWhilePaused();
            break;
        }
        case "remove":
            session?.input({k: "remove", name: m.name});
            madeWhilePaused();
            break;
        case "select":
            shown = m.name;
            memoryOwed = true;
            then(snapshot);
            break;
        case "poke":
            session?.input({k: "poke", name: shown, poke: m.poke});
            madeWhilePaused();
            break;
        case "character":
            session?.input({k: "character", name: shown, n: m.n, edit: m.edit});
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
            then(async () => {
                const s = session;
                const answer = (a: RoutesAnswer | null, failed: string | null): void => {
                    post({k: "routed", id: m.id, answer: a, failed});
                };
                const b = s?.bot(shown);
                const w = s ? worlds.get(s.world.realm) : undefined;
                const hint = m.hint === null ? null : (s?.engine.hint(m.hint) ?? null);
                if (!s || !w || (m.hint === null && !b?.report?.inWorld)) {
                    answer(null, "No bot logged in to plan for");
                    return;
                }
                if (m.hint !== null && hint === null) {
                    answer(null, "The hint's state is no longer kept");
                    return;
                }
                const planner = await plannerOf(w);
                if (typeof planner === "string") {
                    answer(null, planner);
                    return;
                }
                const state = hint?.state ?? (b ? s.engine.account(b.seat) : null);
                if (state === null) {
                    answer(null, "No bot logged in to plan for");
                    return;
                }
                const realm = s.world.realm;
                try {
                    const account = accountOf(state, (id) => item(id, realm).stackable);
                    answer(routesAnswer(planner, realm, account, m.from, m.to, hint), null);
                } catch (e) {
                    answer(null, e instanceof Error ? e.message : String(e));
                }
            });
            break;
        case "inspect": {
            // Answered at once, between two ticks, not after the work in hand.
            const s = session;
            const record = s?.origin.seed === m.seed ? (s.bot(shown)?.ticks.at(m.tick) ?? null) : null;
            post({k: "inspected", seed: m.seed, tick: m.tick, record});
            break;
        }
        case "forget":
            session?.input({k: "forget", name: shown, kind: m.kind});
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

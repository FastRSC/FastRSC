import {memo, useEffect, useMemo, useRef, useState} from "react";
import {
    fetchFloorComponents,
    type SharedCamera,
    type TileMenu,
    type TileMenuEntry,
    type World3DHandle,
    World3DView,
    overlay,
    world3dTogglesFromUrl,
} from "@rsc-map-renderer/world3d";
import type {NpcRespawn} from "@rsc-map-renderer/world3d/api.ts";
import {setAssetRoot} from "@rsc-map-renderer/world3d/api.ts";
import {BotWindows} from "@rsc-map-renderer/livemap/BotWindows.tsx";
import type {ItemDefs} from "@rsc-map-renderer/livemap/api.ts";
import {CharacterPanel} from "./CharacterPanel.tsx";
import {QuotaStrip} from "./QuotaStrip.tsx";
import {TickProfile} from "./TickProfile.tsx";
import "./bots.css";
import {clock} from "./world.ts";
import {TICK_MS, type LogLine} from "./game/lab.ts";
import type {TickUse} from "./game/budget.ts";
import {useStable} from "../../useStable.ts";
import {isSeed} from "./game/seed.ts";
import {
    LAB_BOT,
    type Answer,
    type FromWorker,
    type MemoryShown,
    type Poke,
    type Snapshot,
    type ToWorker,
} from "./game/protocol.ts";
import type {MemoryKind, MemoryPart} from "./lang/machine.ts";
import {keepMemory, keptMemory, type Kept} from "./memory.ts";
import type {Logged, Origin} from "./game/session.ts";
import {steadied} from "./game/steady.ts";
import {answered, beside, lookAt, shownRun, type Looked, type TickRecord} from "./game/ticks.ts";
import LabWorker from "./game/worker.ts?worker";
import type {StaffEdit} from "../../staff/api.ts";
import {Recenter} from "../../world/Recenter.tsx";
import {ALL_TRAITS, type Traits} from "../../character/traits.ts";
import type {QuestRow} from "../../character/Progress.tsx";
import {BUILT_INS, CodePane, LIBRARY_TAB, type TypeCheck} from "./CodePane.tsx";
import {ScriptChart} from "./ScriptChart.tsx";
import {REALMS, type Realm} from "./lang/api.ts";
import {fnKey} from "./lang/names.ts";
import type {Compiled} from "./lang/ir.ts";
import {checkModule, compileModules, type FileError, type Files, importedFiles, isRunnable} from "./lang/modules.ts";
import {FIRST} from "./scriptSources.ts";
import {defCount, defName, npc} from "./gamedata/index.ts";
import type {Folder} from "./folder.ts";
import {FileTree} from "./FileTree.tsx";
import {UpgradeNotice} from "./UpgradeNotice.tsx";
import type {UpgradeNotice as UpgradeNoticeOf} from "./upgrade.ts";
import {NpcPicker} from "./NpcPicker.tsx";
import {Workspace} from "./workspace.ts";
import {RoutePanel, type HintShown, type RouteEnd, type RouteShown} from "../planner/RoutePanel.tsx";
import {routeMarksOverlay} from "../planner/marks.ts";
import {routePoints, type RoutesAnswer} from "../planner/routes.ts";
import type {Tile} from "./game/route.ts";

const SPEEDS = [1, 2, 4, 16, 64];
/** The view's height in tiles as it opens on the bot. */
const ZOOM = 24;
const FLOOR_ROWS = 944;
/** The route panel's margins over the world view (bots.css `.bl-route`). */
const ROUTE_PANEL_MARGIN = 16;
/** The most tiles from a transport's entry its landing is shown with. */
const TRANSPORT_FIT = 40;
/** The most tiles across a route is shown at, from its goal back. */
const ROUTE_FIT = 160;

/** Whether the files' tree is shown, as the page was last left. */
const TREE_KEY = "fastrsc.lab.tree";

function treeStored(): boolean {
    try {
        return localStorage.getItem(TREE_KEY) !== "closed";
    } catch {
        return true;
    }
}

function storeTree(open: boolean): void {
    store(TREE_KEY, open ? "open" : "closed");
}

function stored(key: string): string | null {
    try {
        return localStorage.getItem(key);
    } catch {
        return null;
    }
}

function store(key: string, value: string): void {
    try {
        localStorage.setItem(key, value);
    } catch {
        // A browser without storage starts as new each time.
    }
}

/** The browser's storage, for the bots' memory. */
const KEPT: Kept = {getItem: stored, setItem: store};

/** The editor of a folder as the page last left it: its tabs, the one shown, and the script Run runs (null: the file shown). */
interface Editor {
    tabs: string[];
    active: string | null;
    run: string | null;
}

function editorStored(key: string, files: Files): Editor {
    const there = (t: unknown): t is string => typeof t === "string" && (files.has(t) || BUILT_INS.includes(t));
    let saved: {tabs?: unknown; active?: unknown} = {};
    try {
        saved = JSON.parse(stored(`${key}tabs`) ?? "{}") as typeof saved;
    } catch {
        // Not ours: started again.
    }
    const tabs = Array.isArray(saved.tabs) ? saved.tabs.filter(there) : [];
    const run = stored(`${key}run`);
    return {
        tabs,
        active: there(saved.active) && tabs.includes(saved.active) ? saved.active : (tabs[0] ?? null),
        run: run !== null && files.has(run) ? run : null,
    };
}

/** A replay catching up in a worker of its own: to the bot's tick `to`, at `at`, its boot's ms and its ticks' so far. */
interface Catching {
    worker: Worker;
    off: () => void;
    to: number;
    at: number;
    bootMs: number;
    ms: number;
    ticks: number;
}

/** A replay caught up, shown in the live run's place: its latest snapshot. */
interface Replay {
    worker: Worker;
    off: () => void;
    snap: Snapshot;
}

/** The realms by name, as the lab offers them. */
const REALM_NAMES: Record<Realm, string> = {radium: "Radium", kimchi: "Kimchi"};

const under = (path: string, dir: string) => path === dir || path.startsWith(`${dir}/`);

/** Whether `a` and `b` hold the same texts. */
function same(a: Files | null, b: Files): boolean {
    if (a?.size !== b.size) return false;
    for (const [p, t] of b) if (a.get(p) !== t) return false;
    return true;
}

/** The realms a script runs on, by the texts of the files it reads: compiled once for each. */
const realmsKnown = new Map<string, readonly Realm[] | null>();

/** The realms the script at `path` runs on, as its scriptConfig's `realms` names them; null for every realm. */
function realmsOf(files: Files, path: string): readonly Realm[] | null {
    const key = [...importedFiles(files, path)].map((p) => `${p}\0${files.get(p) ?? ""}`).join("\0");
    const known = realmsKnown.get(key);
    if (known !== undefined) return known;
    const r = compileModules(files, path);
    const config = r.ok ? r.program.config : undefined;
    const named =
        typeof config === "object" && !Array.isArray(config) && "realms" in config ? config.realms : undefined;
    const realms = Array.isArray(named) ? REALMS.filter((x) => named.includes(x)) : null;
    if (realmsKnown.size > 500) realmsKnown.clear();
    realmsKnown.set(key, realms);
    return realms;
}

/** "Kimchi only": the realms a script runs on, when it names some. */
const onlyText = (realms: readonly Realm[]) => `${realms.map((r) => REALM_NAMES[r]).join(", ")} only`;

/** The bot compiler's errors in the script at `path` and the files it imports. */
function compileErrors(files: Files, path: string): FileError[] {
    const r = compileModules(files, path);
    return r.ok ? [] : r.errors;
}

/** TypeScript's errors in `check` in the files a run of `path` reads. */
function typeErrorsOf(check: TypeCheck | null, path: string | null): FileError[] {
    if (!check || path === null) return [];
    const reads = importedFiles(check.files, path);
    return check.errors.filter((e) => reads.has(e.file));
}

/**
 * The lab: the files of `folder`, a tree of them beside the editor, a script of them running a bot in the real world of
 * a realm of `roots`, each the root its bake is at, in a worker of its own. A run is in the realm picked, the first the
 * lab has to start. `upgrade` is what the page rewrote of the folder for the current bot API as it loaded.
 */
export function BotsLab({
    folder,
    roots,
    upgrade = null,
}: {
    folder: Folder;
    roots: Partial<Record<Realm, string>>;
    upgrade?: UpgradeNoticeOf | null;
}) {
    const realms = REALMS.filter((r) => roots[r] !== undefined);
    const [ws, setWs] = useState<Workspace | null>(null);
    // The workspace and the world as the handlers see them, before the page has drawn them.
    const wsRef = useRef<Workspace | null>(null);
    const bootedRef = useRef(false);
    // The files' texts as the page has them.
    const [files, setFiles] = useState<Files>(() => new Map());
    // The files open in the editor, in their order, by path or by the lab's names, and the one shown.
    const [tabs, setTabs] = useState<readonly string[]>([]);
    const [active, setActive] = useState<string | null>(null);
    // What Run runs: a script picked, or, while none is (null), the file shown when it is a script. A run once started
    // is the one Step steps, until Run or Reset starts another.
    const [runConfig, setRunConfig] = useState<string | null>(null);
    // The editor as the folder was last left, until the first script opens.
    const restoredRef = useRef<Editor | null>(null);
    // The script the bot runs: its path, the latest text of the files that compiled, and their errors when they do not.
    const [entry, setEntry] = useState<string | null>(null);
    const [program, setProgram] = useState<Compiled | null>(null);
    const [errors, setErrors] = useState<FileError[]>([]);
    // The script's own errors, and its files': while there are any, the bot has no new text to run.
    const [broken, setBroken] = useState<FileError[]>([]);
    const [latest, setLatest] = useState<Snapshot | null>(null);
    // The tick of the run of `seed` looked at, its column picked in the CPU strip, and what it left once the worker
    // answers: the code's marks, the chain, the variables and the strip's numbers are its, until Live. Null: live.
    const [inspect, setInspect] = useState<Looked | null>(null);
    const [quests, setQuests] = useState<readonly QuestRow[]>([]);
    const [traits, setTraits] = useState<Traits>(ALL_TRAITS);
    const [booted, setBooted] = useState(false);
    const [failed, setFailed] = useState<string | null>(null);
    const [speed, setSpeed] = useState(1);
    // Whether the camera follows the bot: a drag lets go of it, Recenter, a realm switch or a Reset takes it again.
    const [pinned, setPinned] = useState(true);
    // The world view's layers as the live map shows them: nameplates on, a ghost's with its respawn countdown.
    const [toggles] = useState(world3dTogglesFromUrl);
    // Why the world view's menu did nothing, until the next pick from it.
    const [menuSaid, setMenuSaid] = useState<string | null>(null);
    // The tile Spawn NPC… was chosen on, while its picker is open.
    const [spawnAt, setSpawnAt] = useState<{x: number; y: number} | null>(null);
    // The Route panel: whether it is open, its trip's ends, the end the next click on the world picks, and what it has
    // drawn.
    const [routeOpen, setRouteOpen] = useState(false);
    // The log's route hint whose state the panel plans for; null for the bot's now.
    const [routeHint, setRouteHint] = useState<HintShown | null>(null);
    const [routeEnds, setRouteEnds] = useState<{from: Tile | null; to: Tile | null}>({from: null, to: null});
    const [picking, setPicking] = useState<RouteEnd | null>(null);
    const [routeShown, setRouteShown] = useState<RouteShown | null>(null);
    const routeMarks = useMemo(() => routeMarksOverlay(FLOOR_ROWS), []);
    // The Route panel's asks, each answered by the world's worker by its number.
    const routeAsksRef = useRef({
        next: 0,
        waiting: new Map<number, [(r: RoutesAnswer) => void, (e: Error) => void]>(),
    });
    const viewRef = useRef<World3DHandle>(null);
    const mapRef = useRef<HTMLDivElement>(null);
    // The edits of the bot's character, numbered for their answers: the panel's and the world view's menu's.
    const editsRef = useRef(0);
    // The seed a run starts from, as typed: blank for a random one. The run's own is in its snapshots.
    const [seedText, setSeedText] = useState("");
    // On a phone the script and the bot take turns.
    const [pane, setPane] = useState<"prog" | "world">("prog");
    const [scriptView, setScriptView] = useState<"code" | "chart">("code");
    /** A line the tick's profile went to. */
    const [goTo, setGoTo] = useState<{tab: string; line: number; n: number} | null>(null);
    const [openedFn, setOpenedFn] = useState("onTick");
    const [treeOpen, setTreeOpen] = useState(treeStored);
    // The realm of the runs: its world is the one drawn, and the editor shows the API as its.
    const [realm, setRealm] = useState<Realm>(realms[0]);
    const realmRef = useRef(realm);
    // TypeScript's latest check of the files. A script runs only once it has checked them as they are, with no error in
    // the files the script reads; until then the bot keeps the text it has.
    const [types, setTypes] = useState<TypeCheck | null>(null);
    const typesRef = useRef<TypeCheck | null>(null);
    // The files that compiled, not sent to the run yet: sent once TypeScript finds them clean.
    const unsentRef = useRef<{files: Files; entry: string} | null>(null);
    // A run or a step asked for while TypeScript checks the files: done once it finds the script's clean.
    const waitingRef = useRef<{path: string; act: () => void} | null>(null);
    // The tabs of files still there, the one shown, and the person's file it is.
    const shownTabs = useMemo(() => tabs.filter((t) => files.has(t) || BUILT_INS.includes(t)), [tabs, files]);
    const shownActive = active !== null && shownTabs.includes(active) ? active : null;
    const openPath = shownActive !== null && files.has(shownActive) ? shownActive : null;

    // The live run's worker; a replay's, once it has caught up (`replay`), is the one the page tells (`activeRef`).
    const [worker, setWorker] = useState(() => new LabWorker({name: "lab world"}));
    const activeRef = useRef<Worker>(worker);
    // A replay catching up, in a worker of its own: the tick it goes to, and where it is.
    const [catching, setCatching] = useState<Catching | null>(null);
    const catchingRef = useRef<Catching | null>(null);
    // A replay caught up and shown in the live run's place, its latest snapshot; `off` its listener's end.
    const [replay, setReplay] = useState<Replay | null>(null);
    const replayRef = useRef<Replay | null>(null);
    /** The memory the latest replay holds, by part, and the realm it runs in. */
    const replayMemoryRef = useRef<{worker: Worker; realm: Realm; memory: Map<string, MemoryPart>} | null>(null);
    // The latest snapshot, a replay's while one is shown, while it is of the realm picked: after a switch, nothing until
    // the new run's first.
    const shownSnap = replay?.snap ?? latest;
    const snap = shownSnap?.realm === realm ? shownSnap : null;
    // The tick a replay was asked for, until the run's history comes.
    const replayAskRef = useRef<number | null>(null);
    const beginReplayRef = useRef<(origin: Origin, log: Logged[], to: number, end: number) => void>(() => undefined);
    const speedRef = useRef(1);
    // The camera the view opens with: on the bot, where its first snapshot puts it.
    const cameraRef = useRef<SharedCamera | null>(null);
    // The worker told to pause, until a snapshot of it paused comes: one of it running, posted before it paused, is
    // passed over, so the pause shows with the next snapshot drawn.
    const pausingRef = useRef<Worker | null>(null);
    const tell = (m: ToWorker) => {
        if (m.k === "run" || m.k === "open") pausingRef.current = m.k === "run" && !m.on ? activeRef.current : null;
        activeRef.current.postMessage(m);
    };
    /** Whether `m` from `from` is passed over: a snapshot of it running after it was told to pause. */
    const passedOver = (from: Worker, m: Snapshot) => {
        if (pausingRef.current !== from) return false;
        if (!m.running) pausingRef.current = null;
        else from.postMessage({k: "drawn"} satisfies ToWorker);
        return m.running;
    };
    // The first script opens once the world is up and the folder read, whichever is last.
    const firstOpenRef = useRef(() => undefined as unknown);
    /** What any run's worker says of itself: a run started, a tick looked at, a route asked, a failure. */
    const heardOfRun = (from: Worker, m: FromWorker) => {
        if (m.k === "started") {
            setRouteHint(null);
            setQuests(m.quests);
            setTraits(m.traits);
        } else if (m.k === "inspected") {
            if (from === activeRef.current) setInspect((now) => answered(now, m.seed, m.tick, m.record));
        } else if (m.k === "routed") {
            const w = routeAsksRef.current.waiting.get(m.id);
            routeAsksRef.current.waiting.delete(m.id);
            if (m.answer === null) w?.[1](new Error(m.failed ?? "No answer"));
            else w?.[0](m.answer);
        } else if (m.k === "history") {
            const to = replayAskRef.current;
            replayAskRef.current = null;
            if (to !== null) beginReplayRef.current(m.origin, m.log, to, m.end);
        } else if (m.k === "error") setFailed(m.message);
    };
    const heardRef = useRef(heardOfRun);
    useEffect(() => {
        heardRef.current = heardOfRun;
    });
    // Each worker's snapshot the page has taken and not yet drawn: the worker is told once a render has drawn it
    // (worker.ts `drawn`).
    const undrawnRef = useRef(new Map<Worker, Snapshot>());
    // Each worker's last snapshot taken: the next keeps its parts that did not change (steady.ts).
    const takenRef = useRef(new WeakMap<Worker, Snapshot>());
    const take = (from: Worker, m: Snapshot) => {
        const last = takenRef.current.get(from) ?? null;
        // Memory comes when it changed: shown as the last said it until then.
        const memory = m.memory ?? (last?.memory ? {saved: [], shown: last.memory.shown} : null);
        const s = steadied(last, {...m, memory});
        takenRef.current.set(from, s);
        undrawnRef.current.set(from, s);
        return s;
    };
    useEffect(() => {
        for (const [w, s] of undrawnRef.current) {
            if (s !== latest && s !== replay?.snap) continue;
            w.postMessage({k: "drawn"} satisfies ToWorker);
            undrawnRef.current.delete(w);
        }
    });
    useEffect(() => {
        const heard = (e: MessageEvent<FromWorker>) => {
            const m = e.data;
            if (m.k === "tick") {
                if (m.memory) keepMemory(KEPT, m.memory.saved, m.realm);
                if (passedOver(worker, m)) return;
                if (m.at && !cameraRef.current) cameraRef.current = {x: m.at.x, z: m.at.y % FLOOR_ROWS, zoom: ZOOM};
                setLatest(take(worker, m));
            } else if (m.k === "listening") {
                worker.postMessage({k: "boot", realm, root: roots[realm] ?? ""} satisfies ToWorker);
            } else if (m.k === "booted") {
                bootedRef.current = true;
                setBooted(true);
                firstOpenRef.current();
            } else heardRef.current(worker, m);
        };
        // A worker whose code did not load says nothing of itself.
        const lost = () => setFailed("The world could not start");
        worker.addEventListener("message", heard);
        worker.addEventListener("error", lost);
        return () => {
            worker.removeEventListener("message", heard);
            worker.removeEventListener("error", lost);
            worker.terminate();
        };
        // The worker is the page's, as are the roots.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [worker]);

    /** The replay caught up or catching up ended: the live run's worker the page's again. */
    const endReplay = () => {
        for (const r of [catchingRef.current, replayRef.current]) {
            r?.off();
            r?.worker.terminate();
        }
        catchingRef.current = null;
        replayRef.current = null;
        setCatching(null);
        setReplay(null);
        activeRef.current = worker;
        setInspect(null);
    };
    /** The run of `origin` and `log`, the world's ticks to `end` its own, replayed to the bot's tick `to`. */
    const beginReplay = (origin: Origin, log: Logged[], to: number, end: number) => {
        const old = catchingRef.current;
        old?.off();
        old?.worker.terminate();
        const w = new LabWorker({name: "lab replay"});
        const runRealm = realmRef.current;
        // The memory the replay holds, kept should it go on as the live run (`continueReplay`).
        const memory = new Map<string, MemoryPart>();
        const held = (parts: readonly MemoryPart[]) => {
            for (const p of parts) memory.set(`${p.kind} ${p.name}`, p);
        };
        held(origin.memory ?? []);
        replayMemoryRef.current = {worker: w, realm: runRealm, memory};
        const heard = (e: MessageEvent<FromWorker>) => {
            const m = e.data;
            if (m.k === "tick" && m.memory) held(m.memory.saved);
            if (m.k === "listening") {
                w.postMessage({
                    k: "replay",
                    realm: runRealm,
                    root: roots[runRealm] ?? "",
                    origin,
                    log,
                    to,
                    end,
                } satisfies ToWorker);
                w.postMessage({k: "speed", times: speedRef.current} satisfies ToWorker);
            } else if (m.k === "replaying") {
                const c = catchingRef.current;
                if (c?.worker !== w) return;
                const next = {...c, at: m.tick, ms: m.ms, ticks: m.ticks, bootMs: m.bootMs};
                catchingRef.current = next;
                setCatching(next);
            } else if (m.k === "tick") {
                if (passedOver(w, m)) return;
                const c = catchingRef.current;
                if (c?.worker === w) {
                    // Caught up: shown in place of what was, the page's words now its.
                    console.info(
                        `replay: booted in ${String(c.bootMs)} ms, ${String(c.ticks)} ticks in ${String(c.ms)} ms`,
                    );
                    const before = replayRef.current;
                    before?.off();
                    before?.worker.terminate();
                    catchingRef.current = null;
                    setCatching(null);
                    activeRef.current = w;
                    setInspect(null);
                }
                if (activeRef.current !== w) return;
                const next = {worker: w, off, snap: take(w, m)};
                replayRef.current = next;
                setReplay(next);
            } else if (m.k === "error") {
                setFailed(m.message);
                if (catchingRef.current?.worker === w) endReplay();
            } else if (m.k !== "booted") heardRef.current(w, m);
        };
        const lost = () => {
            setFailed("The replay could not start");
            endReplay();
        };
        w.addEventListener("message", heard);
        w.addEventListener("error", lost);
        const off = () => {
            w.removeEventListener("message", heard);
            w.removeEventListener("error", lost);
        };
        const c: Catching = {worker: w, off, to, at: 0, ms: 0, ticks: 0, bootMs: 0};
        catchingRef.current = c;
        setCatching(c);
    };
    useEffect(() => {
        beginReplayRef.current = beginReplay;
    });
    /** The run shown replayed to the bot's tick `to`: paused, its history asked for. */
    const replayTo = (to: number) => {
        replayAskRef.current = to;
        tell({k: "run", on: false});
        tell({k: "history"});
    };
    /** The replay shown goes on as the live run, the run it replayed and its later ticks gone. */
    const continueReplay = () => {
        const r = replayRef.current;
        if (!r) return;
        const kept = replayMemoryRef.current;
        if (kept?.worker === r.worker) keepMemory(KEPT, [...kept.memory.values()], kept.realm);
        r.worker.postMessage({k: "cut"} satisfies ToWorker);
        r.off();
        replayRef.current = null;
        setReplay(null);
        activeRef.current = r.worker;
        setLatest(r.snap);
        setInspect(null);
        setWorker(r.worker);
        // The files as the editor has them, to the run, as any edit.
        sentRef.current = null;
        const w = wsRef.current;
        if (w && entry !== null && w.all.has(entry)) {
            unsentRef.current = {files: w.all, entry};
            sendClean();
        }
    };

    // The files last sent to the run: an edit sends them again only when a text changed.
    const sentRef = useRef<Files | null>(null);
    // The run was started from files that did not compile: its bot has no script, and stands where none says.
    const scriptlessRef = useRef(false);
    const changedRef = useRef(() => undefined as unknown);

    useEffect(() => {
        let live = true;
        let opened: Workspace | null = null;
        let stop = () => undefined as unknown;
        Workspace.open(folder).then(
            (w) => {
                if (!live) {
                    w.close();
                    return;
                }
                opened = w;
                wsRef.current = w;
                setWs(w);
                setFiles(w.all);
                const restored = editorStored(w.folder.key, w.all);
                restoredRef.current = restored;
                setTabs(restored.tabs);
                setActive(restored.active);
                setRunConfig(restored.run);
                stop = w.subscribe(() => changedRef.current());
                firstOpenRef.current();
            },
            (e: unknown) => setFailed(`The files could not be read: ${String(e)}`),
        );
        // A page closed with an edit not saved yet saves it, and asks first.
        const leaving = (e: BeforeUnloadEvent) => {
            if (!opened || ![...opened.files.keys()].some((p) => opened?.dirty(p))) return;
            void opened.flush();
            e.preventDefault();
        };
        window.addEventListener("beforeunload", leaving);
        return () => {
            live = false;
            window.removeEventListener("beforeunload", leaving);
            stop();
            opened?.close();
        };
    }, [folder]);

    /**
     * A new run, its bot running the script at `path` from the start, paused unless `play`: from the seed typed, else a
     * random one, or `seed` when given; in `runIn`, the realm picked. Files that do not compile start the world all the
     * same, the bot with no script until they do.
     */
    const restart = (path: string, runIn: Realm = realm, play = false, seed?: string) => {
        const typed = seed ?? seedText.trim();
        if (typed !== "" && !isSeed(typed)) {
            setFailed(`The seed is a whole number from ${String(-(2n ** 63n))} to ${String(2n ** 63n - 1n)}`);
            return;
        }
        const w = wsRef.current;
        if (!w) return;
        setFailed(null);
        endReplay();
        setEntry(path);
        setOpenedFn("onTick");
        const all = w.all;
        const r = compileModules(all, path);
        setErrors(r.ok ? [] : r.errors);
        setBroken(r.ok ? [] : r.errors);
        setProgram(r.ok ? r.program : null);
        scriptlessRef.current = !r.ok;
        sentRef.current = all;
        unsentRef.current = null;
        waitingRef.current = null;
        const root = roots[runIn] ?? "";
        setAssetRoot(root, true);
        tell({
            k: "open",
            realm: runIn,
            root,
            files: all,
            entry: path,
            seed: typed === "" ? null : typed,
            run: false,
            memory: keptMemory(KEPT, LAB_BOT, runIn),
        });
        if (play && r.ok) whenClean(path, () => tell({k: "run", on: true}));
    };
    /** Whether TypeScript's latest check is of the files as they are now, in the realm of the runs. */
    const checkedNow = (c: TypeCheck | null): c is TypeCheck => {
        const all = wsRef.current?.all;
        return c !== null && all !== undefined && c.realm === realmRef.current && same(c.files, all);
    };
    /** The files waiting to be sent, sent if TypeScript has checked them and found the script's clean. */
    const sendClean = () => {
        const u = unsentRef.current;
        const c = typesRef.current;
        if (!u || c?.realm !== realmRef.current || !same(c.files, u.files)) return;
        if (typeErrorsOf(c, u.entry).length > 0) return;
        unsentRef.current = null;
        if (same(sentRef.current, u.files)) return;
        sentRef.current = u.files;
        tell({k: "edit", files: u.files, entry: u.entry});
    };
    /** `act`, a run or a step of the script at `path`, done now or once TypeScript has checked it: if it is clean. */
    const whenClean = (path: string, act: () => void) => {
        const c = typesRef.current;
        if (!checkedNow(c)) {
            waitingRef.current = {path, act};
            return;
        }
        waitingRef.current = null;
        sendClean();
        if (typeErrorsOf(c, path).length === 0) act();
    };
    const typed = (c: TypeCheck) => {
        typesRef.current = c;
        setTypes(c);
        sendClean();
        const w = waitingRef.current;
        if (w && checkedNow(c)) {
            waitingRef.current = null;
            if (typeErrorsOf(c, w.path).length === 0) w.act();
        }
    };
    /**
     * The files compiled as they are now: the script running, whose new text the bot runs from its next tick, keeping
     * the variables still declared; and the file open, for its errors.
     */
    const compiled = (all: Files, run: string | null, open: string | null) => {
        const errs: FileError[] = [];
        if (run !== null && all.has(run)) {
            const r = compileModules(all, run);
            setBroken(r.ok ? [] : r.errors);
            if (!r.ok) errs.push(...r.errors);
            // A run that started with no script starts again with it, from the same seed, where its scriptConfig puts
            // the bot.
            else if (scriptlessRef.current) restart(run, realm, false, snap?.seed);
            else {
                setProgram(r.program);
                if (!same(sentRef.current, all)) {
                    unsentRef.current = {files: all, entry: run};
                    sendClean();
                }
            }
        }
        if (open !== null && open !== run) errs.push(...checkModule(all, open));
        setErrors(errs);
    };
    useEffect(() => {
        changedRef.current = () => {
            if (!ws) return;
            const all = ws.all;
            setFiles(all);
            compiled(all, entry, openPath);
        };
    });

    // The editor kept for the next visit.
    useEffect(() => {
        if (ws) store(`${ws.folder.key}tabs`, JSON.stringify({tabs: shownTabs, active: shownActive}));
    }, [ws, shownTabs, shownActive]);

    /** `tab` shown, opened at the tabs' end when it is not open. */
    const openTab = (tab: string) => {
        setTabs((t) => (t.includes(tab) ? t : [...t, tab]));
        setActive(tab);
        const w = wsRef.current;
        if (!w) return;
        const mine = w.all.has(tab);
        if (mine) w.folder.opened(tab);
        compiled(w.all, entry, mine ? tab : null);
    };
    const closeTab = (tab: string) => {
        const i = shownTabs.indexOf(tab);
        const next = shownTabs.filter((t) => t !== tab);
        setTabs(next);
        if (tab === shownActive) {
            const now = next.at(Math.min(i, next.length - 1)) ?? null;
            setActive(now);
            const w = wsRef.current;
            if (w) compiled(w.all, entry, now !== null && w.all.has(now) ? now : null);
        }
    };
    const moveTab = (tab: string, to: number) => {
        const next = shownTabs.filter((t) => t !== tab);
        next.splice(shownTabs.indexOf(shownTabs[to]), 0, tab);
        setTabs(next);
    };
    const pickRun = (path: string | null) => {
        setRunConfig(path);
        if (ws) store(`${ws.folder.key}run`, path ?? "");
    };
    /** The editor's "Run this script": picked for Run, and run. */
    const runScript = (path: string) => {
        pickRun(path);
        restart(path, realm, true);
    };
    const pickRealm = (r: Realm) => {
        realmRef.current = r;
        setRealm(r);
        setPinned(true);
        setSpawnAt(null);
        setRouteEnds({from: null, to: null});
        setRouteShown(null);
        setRouteHint(null);
        if (entry !== null) restart(entry, r);
    };
    const firstDoneRef = useRef(false);
    useEffect(() => {
        firstOpenRef.current = () => {
            const w = wsRef.current;
            if (!bootedRef.current || !w || firstDoneRef.current) return;
            firstDoneRef.current = true;
            const all = w.all;
            const restored = restoredRef.current;
            // A file the folder names that is not open yet, as `fastrsc run <script>` names one, is opened and shown.
            const asked = w.open !== null && all.has(w.open) && !restored?.tabs.includes(w.open) ? w.open : null;
            const first = [restored?.run, asked, restored?.active, w.open, FIRST, ...all.keys()].find(
                (p) => p != null && all.has(p) && isRunnable(all.get(p) ?? ""),
            );
            const shown = asked ?? restored?.active ?? first ?? [...all.keys()].at(0);
            if ((asked !== null || !restored?.tabs.length) && shown !== undefined) openTab(shown);
            else if (shown !== undefined && all.has(shown)) compiled(all, null, shown);
            if (first != null) restart(first, realm, false);
        };
    });

    /** `from` moved to `to`: the script running and the file open move with it. */
    const moved = async (from: string, to: string) => {
        if (!ws) return;
        await ws.rename(from, to);
        const follow = (p: string | null) => (p !== null && under(p, from) ? to + p.slice(from.length) : p);
        const run = follow(entry);
        const open = follow(openPath);
        setEntry(run);
        setTabs(shownTabs.map((t) => follow(t) ?? t));
        setActive(follow(shownActive));
        if (runConfig !== null) pickRun(follow(runConfig));
        if (open !== null) ws.folder.opened(open);
        compiled(ws.all, run, open);
    };
    const deleted = async (path: string) => {
        if (!ws) return;
        await ws.remove(path);
        if (entry !== null && under(entry, path)) setEntry(null);
        if (runConfig !== null && under(runConfig, path)) pickRun(null);
        const i = shownActive === null ? -1 : shownTabs.indexOf(shownActive);
        const next = shownTabs.filter((t) => !under(t, path));
        setTabs(next);
        if (shownActive !== null && under(shownActive, path)) setActive(next.at(Math.min(i, next.length - 1)) ?? null);
    };
    const created = async (path: string, dir: boolean) => {
        if (!ws) return;
        if (dir) return ws.mkdir(path);
        await ws.create(path);
        openTab(path);
    };

    const runnable = useMemo(() => new Set([...files].filter(([, t]) => isRunnable(t)).map(([p]) => p)), [files]);
    const scripts = useMemo(() => [...runnable].sort(), [runnable]);
    // The version only changes with the files, so the conflicts are read as they come.
    const wsFiles = ws?.files;
    const conflicts = useMemo(
        () => new Set([...(wsFiles ?? [])].filter(([, f]) => f.conflict).map(([p]) => p)),
        [wsFiles],
    );
    const paths = useMemo(() => [...files.keys()], [files]);
    const conflict = openPath === null ? null : (ws?.files.get(openPath)?.conflict ?? null);
    const poke = (p: Poke) => tell({k: "poke", poke: p});
    const editCharacter = useStable((edit: StaffEdit) => {
        const n = ++editsRef.current;
        tell({k: "character", n, edit});
        return n;
    });
    const respawns = snap?.respawns;
    const npcRespawns = useMemo<NpcRespawn[]>(
        () => (respawns ?? []).map((r) => ({serverIndex: r.index, id: r.id, name: null, x: r.x, z: r.y, t: r.ticks})),
        [respawns],
    );
    // The world view's menu: the bot killed or set upon, an NPC killed, a dead one's spawn respawned now, the bot moved
    // to a tile it could stand on, an NPC picked by name spawned on one.
    const botName = snap?.name;
    const tileMenu = useMemo<TileMenu>(() => {
        const said = (run: () => void) => () => {
            setMenuSaid(null);
            run();
        };
        // `then` with the tile, once known to be one a character can stand on; else said not to be.
        const walkable = (tile: {x: number; z: number; floor: number}, then: () => void) =>
            void fetchFloorComponents(tile.floor).then((c) => {
                const x = tile.x;
                const z = tile.z % FLOOR_ROWS;
                const inside = c !== null && x >= 0 && z >= 0 && x < c.width && z < c.height;
                if (c !== null && (!inside || c.ids[z * c.width + x] === 0))
                    setMenuSaid(`(${String(tile.x)}, ${String(tile.z)}): not walkable`);
                else then();
            });
        return (tile, under) => {
            const out: TileMenuEntry[] = [];
            if (under?.kind === "player" && under.name === botName) {
                out.push({verb: "Kill", target: under.name, run: said(() => poke({k: "die"}))});
                out.push({verb: "Attack now", target: under.name, run: said(() => poke({k: "attack"}))});
            } else if (under?.kind === "npc" && under.serverIndex != null) {
                const index = under.serverIndex;
                const name = under.name ?? (under.npcId != null ? npc(under.npcId, realm).name : undefined);
                if (under.ghost)
                    out.push({verb: "Force spawn", target: name, run: said(() => poke({k: "respawn", index}))});
                else out.push({verb: "Kill", target: name, run: said(() => poke({k: "killNpc", index}))});
            }
            out.push({
                verb: "Teleport here",
                run: said(() => walkable(tile, () => editCharacter({kind: "location", x: tile.x, y: tile.z}))),
            });
            out.push({
                verb: "Spawn NPC…",
                run: said(() => walkable(tile, () => setSpawnAt({x: tile.x, y: tile.z}))),
            });
            for (const end of ["from", "to"] as const)
                out.push({
                    verb: end === "from" ? "Route from here" : "Route to here",
                    run: said(() => {
                        setRouteOpen(true);
                        setRouteEnds((e) => ({...e, [end]: {x: tile.x, y: tile.z}}));
                    }),
                });
            return out;
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps -- tell and its wrappers post to the one worker
    }, [botName, realm]);
    const closePicker = useMemo(() => () => setSpawnAt(null), []);
    /** A route hint's "no route" in the Route panel: its ends, every route known, judged for its tick's state. */
    const openHint = (n: number, tick: number, ends: {from: Tile; to: Tile} | undefined) => {
        if (!ends) return;
        setRouteEnds({from: ends.from, to: ends.to});
        setRouteHint({n, when: clock(tick, TICK_MS)});
        setPicking(null);
        setRouteOpen(true);
    };
    /**
     * A route drawn, the camera let go of the bot and moved to show it: on the goal's floor, its walks there back from
     * the goal as far as they fit in ROUTE_FIT tiles, so a teleport or a long voyage shows where it lands.
     */
    const showRoute = (shown: RouteShown, fit: boolean) => {
        setRouteShown(shown);
        const tiles = shown.route;
        if (!fit || tiles === null || tiles.length === 0) return;
        const floorOf = (t: Tile) => Math.floor(t.y / FLOOR_ROWS);
        const floor = floorOf(tiles[tiles.length - 1]);
        let [x0, x1, z0, z1] = [Infinity, -Infinity, Infinity, -Infinity];
        for (let i = tiles.length - 1; i >= 0; i--) {
            const t = tiles[i];
            if (floorOf(t) !== floor) continue;
            const z = t.y % FLOOR_ROWS;
            const [a0, a1, b0, b1] = [Math.min(x0, t.x), Math.max(x1, t.x), Math.min(z0, z), Math.max(z1, z)];
            if (Math.max(a1 - a0, b1 - b0) > ROUTE_FIT) break;
            [x0, x1, z0, z1] = [a0, a1, b0, b1];
        }
        showTiles({x0, x1, z0, z1}, floor);
    };
    /**
     * The camera let go of the bot and moved to show the tiles of `box` (z floor-local) on `floor`, in the part of the
     * view left of the route panel, which covers its east (its lower x).
     */
    const showTiles = (box: {x0: number; x1: number; z0: number; z1: number}, floor: number) => {
        const view = mapRef.current;
        if (view === null) return;
        const panel = (view.querySelector(".bl-route")?.clientWidth ?? 0) + ROUTE_PANEL_MARGIN;
        const free = Math.max(1, view.clientWidth - panel);
        const {x0, x1, z0, z1} = box;
        const high = Math.max(24, Math.max(z1 - z0, ((x1 - x0) * view.clientHeight) / free) * 1.2 + 8);
        const east = (panel / 2) * (high / Math.max(1, view.clientHeight));
        setPinned(false);
        const at = {x: (x0 + x1) / 2 - east, z: (z0 + z1) / 2};
        requestAnimationFrame(() => {
            viewRef.current?.panTo({x: Math.round(at.x), z: Math.round(at.z) + floor * FLOOR_ROWS, floor});
            void viewRef.current?.easeTo({...at, zoom: high});
        });
    };
    /** The map moved to `from`, with `to` where that is on its floor and near; to `to` alone without `from`. */
    const showTransport = (from: Tile | null, to: Tile) => {
        const first = from ?? to;
        const floor = Math.floor(first.y / FLOOR_ROWS);
        const tiles = [first];
        const near = Math.max(Math.abs(to.x - first.x), Math.abs(to.y - first.y)) <= TRANSPORT_FIT;
        if (from && near) tiles.push(to);
        const xs = tiles.map((t) => t.x);
        const zs = tiles.map((t) => t.y - floor * FLOOR_ROWS);
        showTiles({x0: Math.min(...xs), x1: Math.max(...xs), z0: Math.min(...zs), z1: Math.max(...zs)}, floor);
    };
    const itemNames = useMemo(() => itemDefs(), []);
    const running = snap?.running ?? false;
    // A stopped script is paused, but for a bot the world logged out, which only a Reset brings back.
    const stuck = snap ? !snap.resumable : false;
    // The tick looked at, while it is of this run; its record once the worker has answered.
    const looked = snap && inspect?.seed === snap.seed ? inspect : null;
    const record = looked?.record ?? null;
    const lookedUse = record?.use ?? snap?.uses.find((u) => u.tick === looked?.tick) ?? null;
    const entryText = entry === null ? undefined : files.get(entry);
    const run = shownRun(entryText, snap, record);
    /** Tick `tick` looked at; the one looked at already, or null, live. */
    const look = (tick: number | null) => {
        if (!snap) return;
        const next = lookAt(looked, snap.seed, tick);
        // A tick looked at pauses the run, so that it stays in the strip.
        if (next && running) tell({k: "run", on: false});
        setInspect(next);
        if (next) tell({k: "inspect", seed: next.seed, tick: next.tick});
    };
    // What the memoized panes are given to call: the same functions while the page lasts.
    const stableLook = useStable(look);
    const stableOpenHint = useStable(openHint);
    const forget = useStable((kind: MemoryKind) => tell({k: "forget", kind}));
    const stableOpenTab = useStable(openTab);
    const stableCreated = useStable(created);
    const stableMoved = useStable(moved);
    const stableDeleted = useStable(deleted);
    // Esc goes back to live; the arrows look at the tick before or after, where the strip has it.
    const keysRef = useRef({look, ticks: snap?.uses ?? [], tick: looked?.tick ?? null});
    useEffect(() => {
        keysRef.current = {look, ticks: snap?.uses ?? [], tick: looked?.tick ?? null};
    });
    const looking = looked !== null;
    useEffect(() => {
        if (!looking) return;
        const key = (e: KeyboardEvent) => {
            const t = e.target;
            const typing = t instanceof HTMLElement && (t.isContentEditable || t.closest("input, textarea, select"));
            const k = keysRef.current;
            if (e.defaultPrevented || typing || k.tick === null) return;
            if (e.key === "Escape") k.look(null);
            else if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
                const next = beside(k.ticks, k.tick, e.key === "ArrowLeft" ? -1 : 1);
                if (next === null) return;
                e.preventDefault();
                k.look(next);
            }
        };
        window.addEventListener("keydown", key);
        return () => window.removeEventListener("keydown", key);
    }, [looking]);
    const doing = run && run.doing !== "" ? run.doing : "Idle";
    // The script Run runs: the one picked, or the file shown when it is a script.
    const shownScript = openPath !== null && runnable.has(openPath) ? openPath : null;
    const target = runConfig === null ? shownScript : files.has(runConfig) ? runConfig : null;
    // The errors of the script running, and of the one Run would start: its own compile's, and TypeScript's as it last
    // checked them, in it and the files it imports. A click while TypeScript checks waits for it.
    // The realms each script runs on, where it names them: Run is off for one that does not run in the realm picked.
    const {targetBroken, targetRealms, scriptRealms} = useMemo(
        () => ({
            targetBroken: target === null || target === entry ? broken : compileErrors(files, target),
            targetRealms: target === null ? null : realmsOf(files, target),
            scriptRealms: new Map(scripts.map((p) => [p, realmsOf(files, p)] as const)),
        }),
        [files, target, entry, broken, scripts],
    );
    const entryBlocked = broken.length > 0 || typeErrorsOf(types, entry).length > 0;
    const targetBlocked = targetBroken.length > 0 || typeErrorsOf(types, target).length > 0;
    // The script whose errors are said: the one running, or the one Run would start instead.
    const said = running || target === null ? entry : target;
    const saidBroken = said === entry ? broken : targetBroken;
    const saidTypes = typeErrorsOf(types, said);
    const targetElsewhere = targetRealms !== null && !targetRealms.includes(realm);
    const saidElsewhere = !running && said === target && targetElsewhere;
    const reset = () => {
        setPinned(true);
        setSpawnAt(null);
        const path = target !== null && !targetElsewhere ? target : entry;
        if (path !== null) restart(path, realm, true);
    };

    return (
        <div className="ov bl">
            <header className="bl-bar">
                <span className="bl-title">Bots</span>
                {realms.length > 1 && (
                    <select
                        aria-label="Realm"
                        className="bl-realm"
                        value={realm}
                        onChange={(e) => {
                            const r = realms.find((x) => x === e.target.value);
                            if (r) pickRealm(r);
                        }}
                    >
                        {realms.map((r) => (
                            <option key={r} value={r}>
                                {REALM_NAMES[r]}
                            </option>
                        ))}
                    </select>
                )}
                <select
                    aria-label="Run configuration"
                    className="bl-runconfig"
                    value={runConfig ?? ""}
                    onChange={(e) => pickRun(e.target.value === "" ? null : e.target.value)}
                >
                    <option value="">
                        {shownActive === null
                            ? "Current file: none open"
                            : shownScript === null
                              ? "Current file: not a script"
                              : runConfig === null && targetRealms !== null && targetElsewhere
                                ? `Current file: ${onlyText(targetRealms)}`
                                : "Current file"}
                    </option>
                    {[...new Set([...scripts, ...(target !== null && runConfig !== null ? [target] : [])])].map((p) => (
                        <option key={p} value={p}>
                            {p}
                            {scriptRealms.get(p)
                                ? ` · ${(scriptRealms.get(p) ?? []).map((r) => REALM_NAMES[r]).join(", ")}`
                                : ""}
                        </option>
                    ))}
                </select>
                <button
                    type="button"
                    className="bl-primary"
                    disabled={
                        !snap ||
                        (!running &&
                            (target === null || targetBlocked || targetElsewhere || (target === entry && stuck)))
                    }
                    onClick={() => {
                        if (running) tell({k: "run", on: false});
                        else if (target === null || targetElsewhere) return;
                        else if (target === entry) whenClean(target, () => tell({k: "run", on: true}));
                        else restart(target, realm, true);
                    }}
                >
                    {running ? "Pause" : "Run"}
                </button>
                <button
                    type="button"
                    disabled={running || !snap || entryBlocked || stuck}
                    onClick={() => {
                        if (entry !== null) whenClean(entry, () => tell({k: "step"}));
                    }}
                >
                    Step
                </button>
                <button type="button" disabled={!snap} onClick={() => reset()}>
                    Reset
                </button>
                <span className="bl-speed" role="group" aria-label="Speed">
                    {SPEEDS.map((x) => (
                        <button
                            type="button"
                            key={x}
                            className={x === speed ? "on" : ""}
                            onClick={() => {
                                setSpeed(x);
                                speedRef.current = x;
                                tell({k: "speed", times: x});
                            }}
                        >
                            {x}×
                        </button>
                    ))}
                </span>
                <label className="bl-seed">
                    Seed
                    <input
                        value={seedText}
                        placeholder={snap?.seed ?? "random"}
                        spellCheck={false}
                        onChange={(e) => setSeedText(e.target.value)}
                    />
                </label>
                <span className="bl-clock">
                    {snap && <span className="bl-dim">seed {snap.seed} · </span>}
                    {clock(snap?.tick ?? 0, TICK_MS)}
                </span>
            </header>
            <main className={`bl-main pane-${pane}`}>
                <section className="bl-prog">
                    <FileTree
                        hidden={!treeOpen}
                        files={paths}
                        dirs={ws?.dirs ?? NO_DIRS}
                        open={shownActive}
                        running={entry}
                        runnable={runnable}
                        builtIns={BUILT_INS}
                        library={LIBRARY_TAB}
                        conflicts={conflicts}
                        error={ws?.error ?? null}
                        onOpen={stableOpenTab}
                        onCreate={stableCreated}
                        onRename={stableMoved}
                        onDelete={stableDeleted}
                    />
                    <div className="bl-script">
                        <div className="bl-head">
                            <button
                                type="button"
                                className={`bl-tree-toggle${treeOpen ? " on" : ""}`}
                                aria-expanded={treeOpen}
                                onClick={() => {
                                    setTreeOpen(!treeOpen);
                                    storeTree(!treeOpen);
                                }}
                            >
                                Files
                            </button>
                            <nav className="bl-crumbs" aria-label="Running">
                                {[
                                    "onTick",
                                    ...(run?.chain.map((c) =>
                                        c.f < 0 || !program ? c.fn : fnKey(program, program.fns[c.f]),
                                    ) ?? []),
                                ].map((f, i) => (
                                    <span key={i} className="bl-crumb">
                                        {i > 0 && <span className="bl-sep">›</span>}
                                        <button
                                            type="button"
                                            className={scriptView === "chart" && f === openedFn ? "on" : ""}
                                            onClick={() => {
                                                setOpenedFn(f);
                                                setScriptView("chart");
                                            }}
                                        >
                                            {f.slice(f.lastIndexOf("/") + 1)}
                                        </button>
                                    </span>
                                ))}
                                <span className="bl-speed sc-views">
                                    {(["code", "chart"] as const).map((v) => (
                                        <button
                                            key={v}
                                            type="button"
                                            className={scriptView === v ? "on" : ""}
                                            onClick={() => setScriptView(v)}
                                        >
                                            {v === "code" ? "Code" : "Chart"}
                                        </button>
                                    ))}
                                </span>
                            </nav>
                        </div>
                        {upgrade && (
                            <UpgradeNotice
                                notice={upgrade}
                                before={() => wsRef.current?.flush() ?? Promise.resolve()}
                                after={() => wsRef.current?.refresh() ?? Promise.resolve()}
                            />
                        )}
                        <EvalStrip
                            evals={snap?.evals ?? []}
                            looked={looked ? {tick: looked.tick, record} : null}
                            edited={record?.run != null && record.runSource !== entryText}
                            onLive={() => look(null)}
                            replay={
                                catching
                                    ? {catching}
                                    : replay
                                      ? {at: replay.snap.uses.at(-1)?.tick ?? replay.snap.tick}
                                      : null
                            }
                            onReplay={looked?.record ? () => replayTo(looked.tick) : null}
                            onCancel={() => {
                                const c = catchingRef.current;
                                c?.off();
                                c?.worker.terminate();
                                catchingRef.current = null;
                                setCatching(null);
                            }}
                            onContinue={continueReplay}
                            onBack={endReplay}
                        />
                        <QuotaStrip uses={snap?.uses ?? NO_USES} pinned={lookedUse} onPick={stableLook} />
                        {looked && lookedUse && (
                            <TickProfile
                                use={lookedUse}
                                profile={record?.profile ?? null}
                                program={program}
                                onGo={(p) => {
                                    const tab = program?.files[p.file];
                                    if (tab === undefined) return;
                                    setScriptView("code");
                                    setGoTo((g) => ({tab, line: p.line + 1, n: (g?.n ?? 0) + 1}));
                                }}
                            />
                        )}
                        {scriptView === "chart" && program && (
                            <ScriptChart program={program} opened={openedFn} onOpen={setOpenedFn} run={run} />
                        )}
                        <CodePane
                            hidden={scriptView === "chart" && program !== null}
                            goTo={goTo}
                            onTypes={typed}
                            files={files}
                            tabs={shownTabs}
                            active={shownActive}
                            onOpen={openTab}
                            onClose={closeTab}
                            onMove={moveTab}
                            scripts={runnable}
                            onRunScript={runScript}
                            onText={(path, text) => ws?.edit(path, text)}
                            errors={errors}
                            run={run}
                            program={run ? program : null}
                            realm={realm}
                            conflict={
                                conflict && ws
                                    ? {elsewhere: ws.folder.elsewhere, theirs: conflict.theirs?.text ?? null}
                                    : null
                            }
                            onResolve={(take) => {
                                if (openPath !== null) void ws?.resolve(openPath, take);
                            }}
                        />
                    </div>
                </section>
                <section className="bl-world">
                    <div className="bl-map" ref={mapRef}>
                        {snap?.at && (
                            <World3DView
                                ref={viewRef}
                                key={realm}
                                world={snap.world}
                                worldReady
                                follow={pinned ? snap.name : null}
                                onFollowBreak={() => setPinned(false)}
                                tileMenu={tileMenu}
                                npcRespawns={npcRespawns}
                                spawnGhosts="respawning"
                                sharedView={cameraRef}
                                tickMs={TICK_MS / speed}
                                toolbar={false}
                                writeUrl={false}
                                rail={false}
                                plainLabels
                                toggles={toggles}
                                onPickEntity={() => undefined}
                                route={routeOpen && routeShown?.route ? routePoints(routeShown.route) : null}
                                plan={routeOpen && routeShown?.hover ? routePoints(routeShown.hover) : null}
                                overlays={[
                                    ...(routeOpen && routeShown
                                        ? [overlay("route-marks", routeMarks, routeShown.marks)]
                                        : []),
                                ]}
                                pickTool={routeOpen && picking !== null}
                                onTilePick={(tile) => {
                                    if (!routeOpen || picking === null) return;
                                    setRouteEnds((e) => ({...e, [picking]: {x: tile.x, y: tile.z}}));
                                    // The first click on an unset trip goes on to its goal.
                                    setPicking(picking === "from" && routeEnds.to === null ? "to" : null);
                                }}
                            />
                        )}
                        {snap &&
                            (routeOpen ? (
                                <RoutePanel
                                    from={routeEnds.from}
                                    to={routeEnds.to}
                                    hint={routeHint}
                                    onLive={() => setRouteHint(null)}
                                    picking={picking}
                                    onPick={setPicking}
                                    onSet={(end, tile) => setRouteEnds((e) => ({...e, [end]: tile}))}
                                    onShow={showRoute}
                                    onGo={showTransport}
                                    onClose={() => {
                                        setRouteOpen(false);
                                        setPicking(null);
                                    }}
                                    ask={(from, to) =>
                                        new Promise((resolve, reject) => {
                                            const id = routeAsksRef.current.next++;
                                            routeAsksRef.current.waiting.set(id, [resolve, reject]);
                                            tell({k: "route", id, from, to, hint: routeHint?.n ?? null});
                                        })
                                    }
                                />
                            ) : (
                                <button type="button" className="bl-route-open" onClick={() => setRouteOpen(true)}>
                                    Route
                                </button>
                            ))}
                        {!snap && (
                            <p className="bl-booting">{failed ?? (booted ? "Logging in" : "Booting the world")}</p>
                        )}
                        {snap && spawnAt && (
                            <NpcPicker
                                realm={realm}
                                onClose={closePicker}
                                onPick={(id) => {
                                    poke({k: "spawnNpc", id, x: spawnAt.x, y: spawnAt.y});
                                    setSpawnAt(null);
                                }}
                            />
                        )}
                        {snap?.screens && (
                            <BotWindows
                                windows={snap.screens.windows}
                                pack={snap.screens.pack}
                                bank={snap.screens.bank}
                                bankCapacity={snap.screens.bankCapacity}
                                defs={itemNames}
                            />
                        )}
                        {snap && !pinned && (
                            <div className="bl-recenter">
                                <Recenter compact onClick={() => setPinned(true)} />
                            </div>
                        )}
                    </div>
                    <div
                        className={`bl-status${snap?.stopped || saidBroken.length > 0 || saidTypes.length > 0 || saidElsewhere ? " stopped" : ""}`}
                    >
                        {snap?.stopped
                            ? `Stopped: ${snap.stopped}`
                            : saidBroken.length > 0
                              ? errorText(saidBroken, files)
                              : types && saidTypes.length > 0
                                ? errorText(saidTypes, types.files)
                                : saidElsewhere
                                  ? onlyText(targetRealms)
                                  : (menuSaid ?? failed ?? doing)}
                    </div>
                    <div className="bl-side">
                        <dl className="bl-vars">
                            {Object.entries((record ?? snap)?.state ?? {}).map(([k, v]) => (
                                <div key={k}>
                                    <dt>{k}</dt>
                                    <dd>{v}</dd>
                                </div>
                            ))}
                        </dl>
                        <MemoryPanel shown={snap?.memory?.shown ?? null} onClear={forget} />
                        <LogList log={snap?.log ?? NO_LOG} onHint={stableOpenHint} />
                    </div>
                </section>
                <section className="bl-char">
                    <CharacterPanel
                        key={realm}
                        root={roots[realm] ?? ""}
                        character={snap?.character ?? null}
                        equipmentTab={snap?.held.equipment != null}
                        quests={quests}
                        traits={traits}
                        answers={snap?.answers ?? NO_ANSWERS}
                        send={editCharacter}
                    />
                </section>
            </main>
            <nav className="bl-tabs" aria-label="Panes">
                {(
                    [
                        ["prog", "Program"],
                        ["world", "Bot"],
                    ] as const
                ).map(([k, label]) => (
                    <button key={k} type="button" className={pane === k ? "on" : ""} onClick={() => setPane(k)}>
                        {label}
                    </button>
                ))}
            </nav>
        </div>
    );
}

const NO_ANSWERS: readonly Answer[] = [];

const MEMORY_PARTS = [
    ["bot", "bot.memory"],
    ["world", "memory.world"],
    ["user", "memory.user"],
] as const;

/** The bots' memory: each part's entries, and a Clear for it. */
const MemoryPanel = memo(function MemoryPanel({
    shown,
    onClear,
}: {
    shown: MemoryShown | null;
    onClear: (kind: MemoryKind) => void;
}) {
    if (shown === null) return null;
    return (
        <div className="bl-memory">
            {MEMORY_PARTS.map(([kind, label]) => (
                <section key={kind} aria-label={label}>
                    <header>
                        <span>{label}</span>
                        <button type="button" disabled={shown[kind].length === 0} onClick={() => onClear(kind)}>
                            Clear
                        </button>
                    </header>
                    <dl className="bl-vars">
                        {shown[kind].map(([k, v]) => (
                            <div key={k}>
                                <dt>{k}</dt>
                                <dd>{v}</dd>
                            </div>
                        ))}
                    </dl>
                </section>
            ))}
        </div>
    );
});
const NO_USES: readonly TickUse[] = [];
const NO_LOG: readonly LogLine[] = [];

/** The bot's log, the latest line first, a line with a route hint offering it. */
const LogList = memo(function LogList({
    log,
    onHint,
}: {
    log: readonly LogLine[];
    onHint: (n: number, tick: number, ends: {from: Tile; to: Tile} | undefined) => void;
}) {
    return (
        <ol className="bl-log">
            {log
                .slice()
                .reverse()
                .map((l) => (
                    <LogItem key={l.n} line={l} onHint={onHint} />
                ))}
        </ol>
    );
});

const LogItem = memo(function LogItem({
    line: l,
    onHint,
}: {
    line: LogLine;
    onHint: (n: number, tick: number, ends: {from: Tile; to: Tile} | undefined) => void;
}) {
    return (
        <li>
            <span className="bl-t">{clock(l.tick, TICK_MS)}</span> {l.text}
            {l.hint && (
                <>
                    {" "}
                    <button type="button" className="bl-hint" onClick={() => onHint(l.n, l.tick, l.hint)}>
                        [hint]
                    </button>
                </>
            )}
        </li>
    );
});

/** The first error as `file:line: message`, and how many more there are. */
function errorText(errors: readonly FileError[], files: Files): string {
    const e = errors[0];
    const line = (files.get(e.file) ?? "").slice(0, e.at).split("\n").length;
    const more = errors.length > 1 ? ` (+${String(errors.length - 1)} more)` : "";
    return `${e.file}:${String(line)}: ${e.message}${more}`;
}
const NO_DIRS: readonly string[] = [];

/**
 * Why the last tick ran the script or did not, and how many of the recent ticks ran it; or, a tick `looked` at, why it
 * did, the tick whose run and variables are shown for it, whether the code was `edited` since, and that the map is live.
 * A replay catching up says how far it is; one shown, its tick, and leads on as the run or back to it.
 */
function EvalStrip({
    evals,
    looked,
    edited,
    onLive,
    replay,
    onReplay,
    onCancel,
    onContinue,
    onBack,
}: {
    evals: Snapshot["evals"];
    looked: {tick: number; record: TickRecord | null} | null;
    edited: boolean;
    onLive: () => void;
    replay: {catching: Catching} | {at: number} | null;
    onReplay: (() => void) | null;
    onCancel: () => void;
    onContinue: () => void;
    onBack: () => void;
}) {
    const ticks = evals;
    const r = looked?.record;
    const last = looked ? (r ? {why: r.why, out: r.out} : undefined) : ticks.at(-1);
    const n = ticks.filter((t) => t.why != null).length;
    const shown = replay !== null && "at" in replay;
    return (
        <div className={`bl-evals${looked ? " looked" : ""}`}>
            {replay &&
                ("catching" in replay ? (
                    <span className="bl-look replaying" role="group" aria-label="Replay">
                        <span className="bl-look-tick">Replay</span>
                        <span
                            className="bl-replay-bar"
                            role="progressbar"
                            aria-valuemin={0}
                            aria-valuemax={replay.catching.to}
                            aria-valuenow={replay.catching.at}
                        >
                            <b
                                style={{
                                    width: `${String(Math.min(100, (100 * replay.catching.at) / Math.max(1, replay.catching.to)))}%`,
                                }}
                            />
                        </span>
                        <span className="bl-replay-n">
                            {replay.catching.bootMs === 0
                                ? "Booting the world"
                                : `${String(replay.catching.at)} / ${String(replay.catching.to)}`}
                        </span>
                        <button type="button" onClick={onCancel}>
                            Cancel
                        </button>
                    </span>
                ) : (
                    <span className="bl-look replay" role="group" aria-label="Replay">
                        <span className="bl-look-tick">Replay · Tick {replay.at}</span>
                        <button type="button" onClick={onContinue}>
                            Continue from here
                        </button>
                        <button type="button" onClick={onBack}>
                            Live
                        </button>
                    </span>
                ))}
            {looked && (
                <span className="bl-look" role="group" aria-label="Tick shown">
                    <span className="bl-look-tick">Tick {looked.tick}</span>
                    {onReplay && (
                        <button type="button" onClick={onReplay}>
                            Replay
                        </button>
                    )}
                    {!shown && (
                        <button type="button" onClick={onLive}>
                            Live
                        </button>
                    )}
                </span>
            )}
            <span className="bl-evaltext">
                {last
                    ? last.out
                        ? "Out of CPU"
                        : last.why != null
                          ? `Ran: ${last.why}`
                          : "Skipped: nothing changed"
                    : looked
                      ? "…"
                      : "Not started"}
                {r && r.ranAt !== null && r.ranAt !== r.tick && <span className="bl-dim"> · as of tick {r.ranAt}</span>}
                {r && edited && <span className="bl-dim"> · code edited since</span>}
                {ticks.length > 0 && (
                    <span className="bl-dim">
                        {" "}
                        · {n} of {ticks.length}
                    </span>
                )}
            </span>
            {looked && <span className="bl-look-map">Map: live</span>}
        </div>
    );
}

/** Every item's name by id, as the map's game windows take them. */
function itemDefs(): ItemDefs {
    const out: Record<string, string> = {};
    for (let id = 0; id < defCount("item"); id++) out[id] = defName("item", id);
    return out;
}

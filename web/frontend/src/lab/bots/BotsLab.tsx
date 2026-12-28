import {
    type ComponentType,
    memo,
    type ReactNode,
    useEffect,
    useEffectEvent,
    useMemo,
    useRef,
    useState,
    useSyncExternalStore,
} from "react";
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
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import type {ItemDefs} from "@rsc-map-renderer/livemap/api.ts";
import {CharacterPanel} from "./CharacterPanel.tsx";
import {QuotaLine, QuotaStrip} from "./QuotaStrip.tsx";
import {WakeView} from "./WakeView.tsx";
import {TickProfile} from "./TickProfile.tsx";
import "./bots.css";
import {clock} from "./world.ts";
import {TICK_MS, type LogLine} from "./game/lab.ts";
import type {TickUse} from "./game/cpu.ts";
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
import type {MemoryKind} from "./game/engine.ts";
import {keepMemory, keptMemory, type Kept} from "./memory.ts";
import {MAX_BOTS, nameRefused, type BotSpec} from "./game/session.ts";
import {steadied} from "./game/steady.ts";
import {answered, lookAt, shownRun, steps, type Looked, type TickRecord} from "./game/ticks.ts";
import LabWorker from "./game/worker.ts?worker";
import type {StaffEdit} from "../../staff/api.ts";
import {Recenter} from "../../world/Recenter.tsx";
import {ALL_TRAITS, type Traits} from "../../character/traits.ts";
import type {QuestRow} from "../../character/Progress.tsx";
import {BUILT_INS, CodePane, LIBRARY_TAB, type TypeCheck} from "./CodePane.tsx";
import {ScriptChart} from "./ScriptChart.tsx";
import {REALMS, type DefKind, type Realm} from "./lang/api.ts";
import {LogList as NoteLog, StatusLines} from "../../home/bots/NoteViews.tsx";
import {fnKey, fnOfKey} from "./lang/names.ts";
import {lineOf, lineStarts} from "./lang/code.ts";
import type {Compiled} from "./lang/ir.ts";
import {checkModule, compileModules, type FileError, type Files, importedFiles, isRunnable} from "./lang/modules.ts";
import {FIRST} from "./scriptSources.ts";
import {freeName, isExample} from "./examples.ts";
import type {AccountFiles, SyncState} from "./account.ts";
import {loginHref, SiteBrand, SiteNav, SiteTabBar, SiteUser, StaffLink} from "../../home/SiteBar";
import {UseOnBot, type BotAct} from "../../home/bots/UseOnBot";
import {useMe, useSite} from "../../home/boot";
import {RealmSwitch} from "../../home/RealmSwitch";
import {PageIcon} from "../../home/icons";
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
import type {Tile} from "../planner/walker.ts";
import {Select} from "../../ui/Select";
import {readStored, writeStored} from "../../stored.ts";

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

const treeStored = (): boolean => readStored(TREE_KEY) !== "closed";
const storeTree = (open: boolean): void => writeStored(TREE_KEY, open ? "open" : "closed");

/** How much of the run's diagnostics shows: the CPU strip and the last tick's numbers, all of it, or a line. */
type DiagSize = "compact" | "full" | "closed";
const DIAG_KEY = "fastrsc.lab.diag";

function diagStored(): DiagSize {
    const s = readStored(DIAG_KEY);
    return s === "full" || s === "closed" ? s : "compact";
}

/** The browser's storage, for the bots' memory. */
const KEPT: Kept = {getItem: readStored, setItem: writeStored};

/** The bots a folder's runs start with, in their order, as the page last left them: a name and a script each. */
function fleetStored(key: string): BotSpec[] {
    try {
        const saved = JSON.parse(readStored(`${key}fleet`) ?? "[]") as unknown;
        if (!Array.isArray(saved)) return [];
        return saved.flatMap((b: unknown) => {
            const {name, entry} = (b ?? {}) as Partial<BotSpec>;
            return typeof name === "string" && typeof entry === "string" ? [{name, entry}] : [];
        });
    } catch {
        // Not ours: started again.
        return [];
    }
}

/** The editor of a folder as the page last left it: its tabs, the one shown, and the script picked to run. */
interface Editor {
    tabs: string[];
    active: string | null;
    run: string | null;
}

function editorStored(key: string, files: Files): Editor {
    const there = (t: unknown): t is string => typeof t === "string" && (files.has(t) || BUILT_INS.includes(t));
    let saved: {tabs?: unknown; active?: unknown} = {};
    try {
        saved = JSON.parse(readStored(`${key}tabs`) ?? "{}") as typeof saved;
    } catch {
        // Not ours: started again.
    }
    const tabs = Array.isArray(saved.tabs) ? saved.tabs.filter(there) : [];
    const run = readStored(`${key}run`);
    return {
        tabs,
        active: there(saved.active) && tabs.includes(saved.active) ? saved.active : (tabs[0] ?? null),
        run: run !== null && files.has(run) ? run : null,
    };
}

/** The realm the page's address names (`?realm=`), where the lab has it; else the first. */
function realmAsked(realms: readonly Realm[]): Realm {
    const asked = new URLSearchParams(location.search).get("realm");
    return realms.find((r) => r === asked) ?? realms[0];
}

const NO_SUBSCRIBE = () => () => undefined;
const NO_SYNC: SyncState = {state: "synced", pending: new Set(), refused: new Map(), conflicts: []};
const noSync = () => NO_SYNC;

/**
 * Where the run is: its world loading; its script not started yet, or another picked to run; running; paused, by the
 * user or by its script's stop (resumable); or ended, its bot gone from the world, which only a Restart brings back.
 */
type Phase = "loading" | "ready" | "running" | "paused" | "stopped" | "ended";

/** The primary button in each phase: one thing to do. */
const PRIMARY: Record<Phase, {label: string; icon: "play" | "pause" | "restart"}> = {
    loading: {label: "Run", icon: "play"},
    ready: {label: "Run", icon: "play"},
    running: {label: "Pause", icon: "pause"},
    paused: {label: "Resume", icon: "play"},
    stopped: {label: "Resume", icon: "play"},
    ended: {label: "Restart", icon: "restart"},
};

const PHASE_TEXT: Record<Exclude<Phase, "stopped" | "ended">, string> = {
    loading: "Loading",
    ready: "Not started",
    running: "Running",
    paused: "Paused",
};

/**
 * What the run made of the edits of its script, which it runs from its next tick: taken; waiting for TypeScript's
 * check; not taken, the script having errors; or the scriptConfig's, which only a run from the start reads.
 */
type EditState = "live" | "applying" | "blocked" | "config";

const EDIT_TEXT: Record<EditState, string> = {
    live: "Edits live",
    applying: "Applying edit",
    blocked: "Edit not applied",
    config: "Config: Restart to apply",
};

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
 * The engine's page's part in its lab: its top bar; its bot action; the folder's sync with the account, null while off;
 * and what it says of the file shown (`path`), `before` saving the edits in hand and `after` reading the folder again.
 */
export interface LocalLab {
    bar: ReactNode;
    does: BotAct;
    sync: SyncState | null;
    Notice: ComponentType<{path: string | null; before: () => Promise<void>; after: () => Promise<void>}>;
}

/**
 * The lab: the files of `folder`, a tree of them beside the editor, a script of them running a bot in the real world of
 * a realm of `roots`, each the root its bake is at, in a worker of its own. A run is in the realm picked, the first the
 * lab has to start. `upgrade` is what the page rewrote of the folder for the current bot API as it loaded. `local` the
 * engine's page's (docs/self-hosted-bots.md §5.1): its own top bar, and no world in the page: the folder's scripts, its
 * own alone, run on the user's machine.
 */
export function BotsLab({
    folder,
    roots,
    upgrade = null,
    account = null,
    local = null,
}: {
    folder: Folder;
    roots: Partial<Record<Realm, string>>;
    upgrade?: UpgradeNoticeOf | null;
    /** The signed-in user's files, which `folder` holds: their sync with the account. Null signed out. */
    account?: AccountFiles | null;
    local?: LocalLab | null;
}) {
    const realms = REALMS.filter((r) => roots[r] !== undefined);
    const alone = local !== null;
    const {data: me, signedOut} = useMe();
    const site = useSite();
    const sync = useSyncExternalStore(account?.subscribe ?? NO_SUBSCRIBE, account?.state ?? noSync);
    const [ws, setWs] = useState<Workspace | null>(null);
    // The workspace and the world as the handlers see them, before the page has drawn them.
    const wsRef = useRef<Workspace | null>(null);
    // With no world in the page (`local`), the first script opens once the folder is read.
    const bootedRef = useRef(alone);
    // The files' texts as the page has them.
    const [files, setFiles] = useState<Files>(() => new Map());
    // The files open in the editor, in their order, by path or by the lab's names, and the one shown.
    const [tabs, setTabs] = useState<readonly string[]>([]);
    const [active, setActive] = useState<string | null>(null);
    // The script picked to run: the run's, but for one picked that does not run in the realm. Null until one is: the
    // run's. Opening another file never changes it.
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
    const [booted, setBooted] = useState(alone);
    const [failed, setFailed] = useState<string | null>(null);
    // The build has no engine (`nobots`): the page runs no bots.
    const [noBots, setNoBots] = useState(false);
    // The bots the runs start with, the first running the script Run runs; the run's own are in its snapshots.
    const [fleet, setFleet] = useState<BotSpec[]>([]);
    const [adding, setAdding] = useState<{name: string; entry: string} | null>(null);
    const [speed, setSpeed] = useState(1);
    // Whether the camera follows the bot: a drag lets go of it, Recenter, a realm switch or a Restart takes it again.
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
    const [wakeOpen, setWakeOpen] = useState(false);
    const [diagSize, setDiagSize] = useState<DiagSize>(diagStored);
    const sizeDiag = (d: DiagSize) => {
        setDiagSize(d);
        writeStored(DIAG_KEY, d);
    };
    // The run's scriptConfig as it started, which its ticks never read again: an edit of it waits for a Restart.
    const [startConfig, setStartConfig] = useState<string | null>(null);
    // The run has taken an edit since it started; an edit is waiting for TypeScript to check it.
    const [editedLive, setEditedLive] = useState(false);
    const [applying, setApplying] = useState(false);
    // The realm of the runs: its world is the one drawn, and the editor shows the API as its.
    const [realm, setRealm] = useState<Realm>(() => realmAsked(realms));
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

    // The run's worker.
    const [worker] = useState(() => new LabWorker({name: "lab world"}));
    // The latest snapshot, while it is of the realm picked: after a switch, nothing until the new run's first.
    const snap = latest?.realm === realm ? latest : null;
    // The camera the view opens with: on the bot, where its first snapshot puts it.
    const cameraRef = useRef<SharedCamera | null>(null);
    // The worker told to pause, until a snapshot of the run paused comes: one of it running, posted before it paused,
    // is passed over, so the pause shows with the next snapshot drawn.
    const pausingRef = useRef(false);
    const tell = (m: ToWorker) => {
        if (alone) return;
        if (m.k === "run" || m.k === "open") pausingRef.current = m.k === "run" && !m.on;
        worker.postMessage(m);
    };
    /** Whether `m` is passed over: a snapshot of the run running after it was told to pause. */
    const passedOver = (m: Snapshot) => {
        if (!pausingRef.current) return false;
        if (!m.running) pausingRef.current = false;
        else worker.postMessage({k: "drawn"} satisfies ToWorker);
        return m.running;
    };
    // The first script opens once the world is up and the folder read, whichever is last.
    const firstOpenRef = useRef(() => undefined as unknown);
    /** What the worker says of its run: a run started, a tick looked at, a route asked, a failure. */
    const heardOfRun = (m: FromWorker) => {
        if (m.k === "started") {
            setRouteHint(null);
            setQuests(m.quests);
            setTraits(m.traits);
        } else if (m.k === "inspected") {
            setInspect((now) => answered(now, m.seed, m.tick, m.record));
        } else if (m.k === "routed") {
            const w = routeAsksRef.current.waiting.get(m.id);
            routeAsksRef.current.waiting.delete(m.id);
            if (m.answer === null) w?.[1](new Error(m.failed ?? "No answer"));
            else w?.[0](m.answer);
        } else if (m.k === "error") setFailed(m.message);
    };
    // The snapshot the page has taken and not yet drawn: the worker is told once a render has drawn it (worker.ts
    // `drawn`).
    const undrawnRef = useRef<Snapshot | null>(null);
    // The last snapshot taken: the next keeps its parts that did not change (steady.ts).
    const takenRef = useRef<Snapshot | null>(null);
    const take = (m: Snapshot) => {
        const last = takenRef.current;
        // Memory comes when it changed: shown as the last said it until then.
        const memory = m.memory ?? (last?.memory ? {saved: [], shown: last.memory.shown} : null);
        const s = steadied(last, {...m, memory});
        takenRef.current = s;
        undrawnRef.current = s;
        return s;
    };
    useEffect(() => {
        if (undrawnRef.current === null || undrawnRef.current !== latest) return;
        worker.postMessage({k: "drawn"} satisfies ToWorker);
        undrawnRef.current = null;
    });
    // What the worker says, read with the page as it is when it comes: the realm, the roots, the run's callbacks.
    const heard = useEffectEvent((m: FromWorker) => {
        if (m.k === "tick") {
            if (m.memory) keepMemory(KEPT, m.memory.saved, m.realm);
            if (passedOver(m)) return;
            if (m.at && !cameraRef.current) cameraRef.current = {x: m.at.x, z: m.at.y % FLOOR_ROWS, zoom: ZOOM};
            setLatest(take(m));
        } else if (m.k === "listening") {
            if (!alone) worker.postMessage({k: "boot", realm, root: roots[realm] ?? ""} satisfies ToWorker);
        } else if (m.k === "nobots") {
            setNoBots(true);
        } else if (m.k === "booted") {
            bootedRef.current = true;
            setBooted(true);
            firstOpenRef.current();
        } else heardOfRun(m);
    });
    useEffect(() => {
        const onMessage = (e: MessageEvent<FromWorker>) => heard(e.data);
        // A worker whose code did not load says nothing of itself.
        const lost = () => setFailed("The world could not start");
        worker.addEventListener("message", onMessage);
        worker.addEventListener("error", lost);
        return () => {
            worker.removeEventListener("message", onMessage);
            worker.removeEventListener("error", lost);
            worker.terminate();
        };
    }, [worker]);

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
                setFleet(fleetStored(w.folder.key));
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

    /** The bots of the runs to come, kept for the folder's next visit. */
    const fleetNow = () => {
        const w = wsRef.current;
        return w ? fleetStored(w.folder.key) : [];
    };
    const keepFleet = (next: BotSpec[]) => {
        setFleet(next);
        const w = wsRef.current;
        if (w) writeStored(`${w.folder.key}fleet`, JSON.stringify(next));
    };
    /**
     * A new run, its first bot running the script at `path` from the start, the others theirs, paused unless `play`: from the seed typed, else a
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
        setEntry(path);
        setOpenedFn("onTick");
        const all = w.all;
        const kept = fleetNow().filter((b, i) => i === 0 || all.has(b.entry));
        const bots =
            kept.length === 0
                ? [{name: LAB_BOT, entry: path}]
                : kept.map((b, i) => (i === 0 ? {...b, entry: path} : b));
        keepFleet(bots);
        const r = compileModules(all, path);
        setErrors(r.ok ? [] : r.errors);
        setBroken(r.ok ? [] : r.errors);
        setProgram(r.ok ? r.program : null);
        setStartConfig(r.ok ? JSON.stringify(r.program.config ?? null) : null);
        setEditedLive(false);
        setApplying(false);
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
            bots,
            seed: typed === "" ? null : typed,
            run: false,
            memory: keptMemory(
                KEPT,
                bots.map((b) => b.name),
                runIn,
            ),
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
        setApplying(false);
        if (same(sentRef.current, u.files)) return;
        sentRef.current = u.files;
        setEditedLive(true);
        tell({k: "edit", files: u.files});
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
                    setApplying(true);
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
        if (ws) writeStored(`${ws.folder.key}tabs`, JSON.stringify({tabs: shownTabs, active: shownActive}));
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
        if (ws) writeStored(`${ws.folder.key}run`, path ?? "");
    };
    /** The script at `path` picked to run: a new run of it, not started, where it runs in the realm. */
    const loadScript = (path: string) => {
        pickRun(path);
        const realms = realmsOf(wsRef.current?.all ?? files, path);
        if (realms !== null && !realms.includes(realm)) return;
        setPinned(true);
        setSpawnAt(null);
        restart(path, realm, false);
    };
    /** The editor's "Run this file": picked to run, and run from its start. */
    const runScript = (path: string) => {
        pickRun(path);
        setPinned(true);
        setSpawnAt(null);
        restart(path, realm, true);
    };
    const pickRealm = (r: Realm) => {
        realmRef.current = r;
        setRealm(r);
        const url = new URL(location.href);
        url.searchParams.set("realm", r);
        history.replaceState(history.state, "", url);
        setPinned(true);
        setSpawnAt(null);
        setRouteEnds({from: null, to: null});
        setRouteShown(null);
        setRouteHint(null);
        // The script picked, where it runs in the realm: one picked for this realm alone runs once it is switched to.
        const picked = runConfig !== null && wsRef.current?.all.has(runConfig) ? runConfig : null;
        const pickedRealms = picked === null ? null : realmsOf(wsRef.current?.all ?? files, picked);
        const first =
            picked !== null && (pickedRealms === null || pickedRealms.includes(r))
                ? picked
                : (fleetNow().at(0)?.entry ?? entry);
        if (first !== null) restart(first, r);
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
    /** The example at `path` copied into the person's files, under a name they have no file or folder of, and shown. */
    const copied = async (path: string) => {
        if (!ws) return;
        const to = freeName(path.slice(path.lastIndexOf("/") + 1), (p) => ws.all.has(p) || ws.dirs.includes(p));
        await ws.create(to, ws.all.get(path) ?? "");
        openTab(to);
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
    const poke = useStable((p: Poke) => tell({k: "poke", poke: p}));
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
    }, [botName, realm, poke, editCharacter]);
    const closePicker = useMemo(() => () => setSpawnAt(null), []);
    /** A route hint's "no route" in the Route panel: its ends, every route known, judged for its tick's state. */
    const openHint = (tick: number, hint: NonNullable<LogLine["hint"]>) => {
        setRouteEnds({from: hint.from, to: hint.to});
        setRouteHint({n: hint.n, when: clock(tick, TICK_MS)});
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
    // The script of the run's first bot: the one Run runs when it is the run's.
    const runEntry = fleet.at(0)?.entry ?? entry;
    /** The bot named `name` shown: its log, its run and its script's code. */
    const select = (name: string) => {
        tell({k: "select", name});
        const spec = snap?.fleet.find((b) => b.name === name);
        const w = wsRef.current;
        if (!spec || !w || spec.entry === entry) return;
        setEntry(spec.entry);
        setOpenedFn("onTick");
        const r = compileModules(w.all, spec.entry);
        setBroken(r.ok ? [] : r.errors);
        setProgram(r.ok ? r.program : null);
    };
    const addBot = (spec: BotSpec) => {
        const why = nameRefused(spec.name, snap?.fleet.map((b) => b.name) ?? []);
        if (why !== null) {
            setFailed(why);
            return;
        }
        setFailed(null);
        setAdding(null);
        tell({k: "add", bot: spec});
        keepFleet([...fleetNow(), spec]);
    };
    const removeBot = (name: string) => {
        tell({k: "remove", name});
        keepFleet(fleetNow().filter((b) => b.name !== name));
        const next = snap?.fleet.find((b) => b.name !== name);
        if (snap?.name === name && next) select(next.name);
    };
    /** A name for the next bot: the first's, numbered. */
    const nextName = () => {
        const taken = new Set(snap?.fleet.map((b) => b.name.toLowerCase()) ?? []);
        for (let n = 2; ; n++) {
            const name = `${LAB_BOT}${String(n)}`;
            if (!taken.has(name.toLowerCase())) return name;
        }
    };
    // A stopped script is paused, and a bot the world logged out parked: but for a bot whose seat is gone, which only a
    // Restart brings back.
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
    // Where the tick profile's buttons and the arrows step to: the strip's columns beside the one looked at.
    const step = looked && snap ? steps(snap.uses, looked.tick) : {back: null, on: null};
    const stableOpenHint = useStable(openHint);
    const forget = useStable((kind: MemoryKind) => tell({k: "forget", kind}));
    const stableOpenTab = useStable(openTab);
    const stableCreated = useStable(created);
    const stableMoved = useStable(moved);
    const stableDeleted = useStable(deleted);
    const stableCopied = useStable(copied);
    // Esc goes back to live; the arrows look at the tick before or after, where the strip has it.
    const keysRef = useRef({look, step});
    useEffect(() => {
        keysRef.current = {look, step};
    });
    const looking = looked !== null;
    useEffect(() => {
        if (!looking) return;
        const key = (e: KeyboardEvent) => {
            const t = e.target;
            const typing = t instanceof HTMLElement && (t.isContentEditable || t.closest("input, textarea, select"));
            const k = keysRef.current;
            if (e.defaultPrevented || typing) return;
            if (e.key === "Escape") k.look(null);
            else if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
                const next = e.key === "ArrowLeft" ? k.step.back : k.step.on;
                if (next === null) return;
                e.preventDefault();
                k.look(next);
            }
        };
        window.addEventListener("keydown", key);
        return () => window.removeEventListener("keydown", key);
    }, [looking]);
    const doing = run && run.doing !== "" ? run.doing : "Idle";
    // The script Run runs: the one picked, else the run's. The file shown is only the editor's.
    const target = runConfig !== null && files.has(runConfig) ? runConfig : runEntry;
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
    /** The script picked run again from its start, the world as it starts, running at once. */
    const restartRun = () => {
        setPinned(true);
        setSpawnAt(null);
        const path = target !== null && !targetElsewhere ? target : runEntry;
        if (path !== null) restart(path, realm, true);
    };
    // Where the run is: what the primary button does, and what the toolbar says of it.
    const phase: Phase = !snap
        ? "loading"
        : running
          ? "running"
          : target !== runEntry
            ? "ready"
            : !snap.resumable
              ? "ended"
              : snap.stopped !== null
                ? "stopped"
                : snap.evals.length === 0
                  ? "ready"
                  : "paused";
    const started = phase === "running" || phase === "paused" || phase === "stopped" || phase === "ended";
    // What the run makes of the edits of its script: run from the next tick, or not yet, or not until a Restart.
    const runsEntry = entry !== null && entry === runEntry;
    const configEdited =
        started &&
        runsEntry &&
        program !== null &&
        startConfig !== null &&
        JSON.stringify(program.config ?? null) !== startConfig;
    const editState: EditState | null =
        !started || !runsEntry
            ? null
            : entryBlocked
              ? "blocked"
              : applying
                ? "applying"
                : configEdited
                  ? "config"
                  : editedLive
                    ? "live"
                    : null;
    /** A line of the program, from 0, in the code. */
    const goToPlace = (p: {file: number; line: number}) => {
        const tab = program?.files[p.file];
        if (tab === undefined) return;
        setScriptView("code");
        setGoTo((g) => ({tab, line: p.line + 1, n: (g?.n ?? 0) + 1}));
    };
    /** A breadcrumb's function: its code, or its chart in the chart. */
    const openFn = (key: string) => {
        setOpenedFn(key);
        if (scriptView === "chart" || !program) return;
        const fn = fnOfKey(program, key) ?? program.fns[program.main];
        const tab = program.files[fn.file];
        const line = lineOf(lineStarts(program.sources[fn.file]), fn.at) + 1;
        setGoTo((g) => ({tab, line, n: (g?.n ?? 0) + 1}));
    };

    // "Use on a bot": the script Run would run, an example as shipped or the user's own once it is on their account.
    const usable =
        target !== null &&
        (local ? !isExample(target) : isExample(target) || (sync.state !== "out" && !sync.refused.has(target)));
    const runLocked =
        !snap || (phase !== "running" && phase !== "ended" && (target === null || targetBlocked || targetElsewhere));

    return (
        <div className="ov bl">
            {local ? (
                local.bar
            ) : (
                <header className="topbar surface bl-site">
                    <SiteBrand inApp={false} />
                    <SiteNav tab="bots" inApp={false} />
                    <span className="spacer" />
                    {me?.session.staff && <StaffLink on={false} inApp={false} />}
                    <SiteUser me={me} signedOut={signedOut} on={false} inApp={false} />
                </header>
            )}
            <div className="bl-bar" role="toolbar" aria-label="Run">
                <div className="bl-group">
                    {realms.length > 1 && (
                        <RealmSwitch
                            realms={realms.map((r) => ({key: r, name: REALM_NAMES[r]}))}
                            shown={realm}
                            href={(r) => `?realm=${r}`}
                            onPick={(key) => {
                                const r = realms.find((x) => x === key);
                                if (r && r !== realm) pickRealm(r);
                            }}
                        />
                    )}
                    <Select
                        className="bl-select"
                        label="Run configuration"
                        value={target ?? ""}
                        onChange={(v) => {
                            if (v !== "") loadScript(v);
                        }}
                    >
                        {target === null && <option value="">No script</option>}
                        {[...new Set([...scripts, ...(target !== null ? [target] : [])])].map((p) => (
                            <option key={p} value={p}>
                                {p}
                                {scriptRealms.get(p)
                                    ? ` · ${(scriptRealms.get(p) ?? []).map((r) => REALM_NAMES[r]).join(", ")}`
                                    : ""}
                            </option>
                        ))}
                    </Select>
                </div>
                {!alone && (
                    <div className="bl-group">
                        <button
                            type="button"
                            className="btn primary bl-primary"
                            disabled={runLocked}
                            onClick={() => {
                                if (running) tell({k: "run", on: false});
                                else if (phase === "ended") restartRun();
                                else if (target === null || targetElsewhere) return;
                                else if (target === runEntry) whenClean(target, () => tell({k: "run", on: true}));
                                else restart(target, realm, true);
                            }}
                        >
                            <PageIcon name={PRIMARY[phase].icon} />
                            {PRIMARY[phase].label}
                        </button>
                        <button
                            type="button"
                            className="btn"
                            disabled={running || !snap || entryBlocked || stuck || target !== runEntry}
                            onClick={() => {
                                if (entry !== null) whenClean(entry, () => tell({k: "step"}));
                            }}
                        >
                            Step
                        </button>
                        <button
                            type="button"
                            className={`btn${configEdited ? " bl-due" : ""}`}
                            disabled={!started}
                            onClick={restartRun}
                        >
                            Restart
                        </button>
                    </div>
                )}
                {!alone && (
                    <>
                        <span className={`bl-phase ${phase}`} role="status">
                            {phase === "stopped" || phase === "ended"
                                ? (snap?.parked ?? (snap?.stopped != null ? `Stopped: ${snap.stopped}` : "Ended"))
                                : PHASE_TEXT[phase]}
                        </span>
                        <span className="bl-clock">{clock(snap?.tick ?? 0, TICK_MS)}</span>
                        <span className="seg bl-speed" role="group" aria-label="Speed">
                            {SPEEDS.map((x) => (
                                <button
                                    type="button"
                                    key={x}
                                    aria-pressed={x === speed}
                                    onClick={() => {
                                        setSpeed(x);
                                        tell({k: "speed", times: x});
                                    }}
                                >
                                    {x}×
                                </button>
                            ))}
                        </span>
                        <label className="field bl-seed">
                            <span>Seed</span>
                            <input
                                value={seedText}
                                placeholder={snap?.seed ?? "random"}
                                spellCheck={false}
                                onChange={(e) => setSeedText(e.target.value)}
                            />
                        </label>
                    </>
                )}
                {editState && <span className={`bl-editstate ${editState}`}>{EDIT_TEXT[editState]}</span>}
                <span className="spacer" />
                {local ? (
                    <UseOnBot entry={target} me={me ?? undefined} signIn="/" ready={usable} does={local.does} />
                ) : (
                    <UseOnBot
                        entry={target}
                        me={account === null || signedOut ? null : (me ?? undefined)}
                        signIn={loginHref(site)}
                        ready={usable}
                    />
                )}
                {!alone && (
                    <span className="seg bl-panes" role="group" aria-label="Pane">
                        {(
                            [
                                ["prog", "Script"],
                                ["world", "World"],
                            ] as const
                        ).map(([k, label]) => (
                            <button key={k} type="button" aria-pressed={pane === k} onClick={() => setPane(k)}>
                                {label}
                            </button>
                        ))}
                    </span>
                )}
            </div>
            <main className={`bl-main pane-${alone ? "prog" : pane}${alone ? " bl-alone" : ""}`}>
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
                        sync={account ? sync : (local?.sync ?? null)}
                        kept={local?.sync === null ? "On disk" : undefined}
                        copyIs={local ? "the account's" : undefined}
                        onDismiss={account ? (copy) => account.dismiss(copy) : undefined}
                        error={ws?.error ?? null}
                        onOpen={stableOpenTab}
                        onCreate={stableCreated}
                        onRename={stableMoved}
                        onDelete={stableDeleted}
                        onCopy={stableCopied}
                    />
                    <div className="bl-script">
                        <div className="bl-head">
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
                                            onClick={() => openFn(f)}
                                        >
                                            {f.slice(f.lastIndexOf("/") + 1)}
                                        </button>
                                    </span>
                                ))}
                                <span className="seg sc-views" role="group" aria-label="View">
                                    {(["code", "chart"] as const).map((v) => (
                                        <button
                                            key={v}
                                            type="button"
                                            aria-pressed={scriptView === v}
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
                        {local && (
                            <local.Notice
                                path={active}
                                before={() => wsRef.current?.flush() ?? Promise.resolve()}
                                after={() => wsRef.current?.refresh() ?? Promise.resolve()}
                            />
                        )}
                        {!alone && (
                            <section className={`bl-diag ${diagSize}`} aria-label="Diagnostics">
                                <div className="bl-diag-head">
                                    <button
                                        type="button"
                                        className="bl-diag-toggle"
                                        aria-label="Diagnostics"
                                        aria-expanded={diagSize !== "closed"}
                                        onClick={() => sizeDiag(diagSize === "closed" ? "compact" : "closed")}
                                    >
                                        <Icon name="chev" />
                                    </button>
                                    <EvalStrip
                                        evals={snap?.evals ?? []}
                                        looked={looked ? {tick: looked.tick, record} : null}
                                        edited={record?.run != null && record.runSource !== entryText}
                                        onLive={() => look(null)}
                                    />
                                    {diagSize === "closed" && (
                                        <QuotaLine uses={snap?.uses ?? NO_USES} pinned={lookedUse} />
                                    )}
                                    <span className="spacer" />
                                    <button
                                        type="button"
                                        className={`bl-diag-more${wakeOpen ? " on" : ""}`}
                                        aria-expanded={wakeOpen}
                                        onClick={() => setWakeOpen(!wakeOpen)}
                                    >
                                        Woken by
                                    </button>
                                    {diagSize !== "closed" && (
                                        <button
                                            type="button"
                                            className={`bl-diag-more${diagSize === "full" ? " on" : ""}`}
                                            aria-expanded={diagSize === "full"}
                                            onClick={() => sizeDiag(diagSize === "full" ? "compact" : "full")}
                                        >
                                            {diagSize === "full" ? "Less" : "More"}
                                        </button>
                                    )}
                                </div>
                                {diagSize !== "closed" && (
                                    <QuotaStrip
                                        uses={snap?.uses ?? NO_USES}
                                        pinned={lookedUse}
                                        onPick={stableLook}
                                        compact={diagSize === "compact"}
                                    />
                                )}
                                {wakeOpen && (
                                    <WakeView
                                        wake={looked ? (record?.wake ?? null) : (snap?.wake ?? null)}
                                        why={looked ? (record?.why ?? null) : (snap?.evals.at(-1)?.why ?? null)}
                                        slots={snap?.slots ?? NO_SLOTS}
                                        evals={snap?.evals ?? NO_EVALS}
                                        program={program}
                                        onGo={goToPlace}
                                    />
                                )}
                                {looked && lookedUse && (
                                    <TickProfile
                                        use={lookedUse}
                                        step={step}
                                        onLook={stableLook}
                                        profile={record?.profile ?? null}
                                        program={program}
                                        onGo={goToPlace}
                                    />
                                )}
                            </section>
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
                            running={runEntry}
                            onRunScript={runScript}
                            tree={treeOpen}
                            onTree={() => {
                                setTreeOpen(!treeOpen);
                                storeTree(!treeOpen);
                            }}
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
                {!alone && (
                    <>
                        <section className="bl-world">
                            <div className="bl-map" ref={mapRef}>
                                {snap && (
                                    <div className="bl-fleet" role="group" aria-label="Bots">
                                        {snap.fleet.map((b) => (
                                            <span
                                                key={b.name}
                                                className={`bl-chip${b.name === snap.name ? " on" : ""}${b.stopped ? " stopped" : ""}`}
                                            >
                                                <button type="button" onClick={() => select(b.name)}>
                                                    {b.name}
                                                </button>
                                                <button
                                                    type="button"
                                                    aria-label={`Remove ${b.name}`}
                                                    onClick={() => removeBot(b.name)}
                                                >
                                                    ×
                                                </button>
                                            </span>
                                        ))}
                                        {adding ? (
                                            <form
                                                onSubmit={(e) => {
                                                    e.preventDefault();
                                                    addBot({name: adding.name.trim(), entry: adding.entry});
                                                }}
                                            >
                                                <input
                                                    aria-label="Name"
                                                    value={adding.name}
                                                    maxLength={12}
                                                    spellCheck={false}
                                                    onChange={(e) => setAdding({...adding, name: e.target.value})}
                                                />
                                                <Select
                                                    sm
                                                    className="bl-add-script"
                                                    label="Script"
                                                    value={adding.entry}
                                                    onChange={(entry) => setAdding({...adding, entry})}
                                                >
                                                    {scripts.map((p) => (
                                                        <option key={p} value={p}>
                                                            {p}
                                                        </option>
                                                    ))}
                                                </Select>
                                                <button type="submit" disabled={!files.has(adding.entry)}>
                                                    Add
                                                </button>
                                                <button type="button" onClick={() => setAdding(null)}>
                                                    Cancel
                                                </button>
                                            </form>
                                        ) : (
                                            <button
                                                type="button"
                                                disabled={snap.fleet.length >= MAX_BOTS || scripts.length === 0}
                                                onClick={() =>
                                                    setAdding({name: nextName(), entry: target ?? scripts[0]})
                                                }
                                            >
                                                Add bot
                                            </button>
                                        )}
                                    </div>
                                )}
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
                                        <button
                                            type="button"
                                            className="btn surface bl-route-open"
                                            onClick={() => setRouteOpen(true)}
                                        >
                                            Route
                                        </button>
                                    ))}
                                {!snap && (
                                    <p
                                        className={`bl-booting${failed !== null || noBots ? " failed" : ""}`}
                                        role="status"
                                    >
                                        {failed === null && !noBots && <span className="spin" aria-hidden="true" />}
                                        {noBots
                                            ? "No bots in this build"
                                            : (failed ?? (booted ? "Logging in" : "Booting the world"))}
                                    </p>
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
                                className={`bl-status${snap?.stopped || failed !== null || saidBroken.length > 0 || saidTypes.length > 0 || saidElsewhere ? " stopped" : running ? " running" : ""}`}
                            >
                                {snap?.stopped
                                    ? (snap.parked ?? `Stopped: ${snap.stopped}`)
                                    : saidBroken.length > 0
                                      ? errorText(saidBroken, files)
                                      : types && saidTypes.length > 0
                                        ? errorText(saidTypes, types.files)
                                        : saidElsewhere
                                          ? onlyText(targetRealms)
                                          : (menuSaid ?? failed ?? doing)}
                            </div>
                            <div className="bl-side">
                                <NotesPanel snap={snap} />
                                <VarsPanel state={(record ?? snap)?.state ?? null} />
                                <MemoryPanel shown={snap?.memory?.shown ?? null} onClear={forget} />
                                <section className="bl-log-part" aria-label="Log">
                                    <h3 className="bl-label">Log</h3>
                                    <LogList log={snap?.log ?? NO_LOG} onHint={stableOpenHint} />
                                </section>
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
                    </>
                )}
            </main>
            {!local && <SiteTabBar tab="bots" inApp={false} />}
        </div>
    );
}

const NO_ANSWERS: readonly Answer[] = [];

const MEMORY_PARTS = [
    ["bot", "bot.memory"],
    ["world", "bot.worldMemory"],
    ["user", "bot.userMemory"],
] as const;

/** What the script told its owner: its status and its log (`bot.log`), the newest first, as the bot's page shows them. */
const NotesPanel = memo(function NotesPanel({snap}: {snap: Snapshot | null}) {
    if (!snap || (snap.status === null && snap.notes.length === 0)) return null;
    return (
        <>
            <section className="bl-notes-part" aria-label="Status">
                <h3 className="bl-label">Status</h3>
                <StatusLines status={snap.status} templates={snap.templates} names={labDefName} />
            </section>
            {snap.notes.length > 0 && (
                <section className="bl-notes-part" aria-label="Script log">
                    <h3 className="bl-label">bot.log</h3>
                    <NoteLog entries={snap.notes} templates={snap.templates} names={labDefName} />
                </section>
            )}
        </>
    );
});

const labDefName = (kind: string, id: number): string | null => {
    try {
        return defName(kind as DefKind, id);
    } catch {
        return null;
    }
};

/** The script's variables, as the tick shown left them: each name and its value. */
const VarsPanel = memo(function VarsPanel({state}: {state: Readonly<Record<string, string>> | null}) {
    const vars = Object.entries(state ?? {});
    if (vars.length === 0) return null;
    return (
        <section className="bl-vars-part" aria-label="Variables">
            <h3 className="bl-label">Variables</h3>
            <dl className="bl-vars">
                {vars.map(([k, v]) => (
                    <div key={k}>
                        <dt>{k}</dt>
                        <dd>{v}</dd>
                    </div>
                ))}
            </dl>
        </section>
    );
});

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
                        <h3 className="bl-label">{label}</h3>
                        <button
                            type="button"
                            className="btn sm ghost"
                            disabled={shown[kind].length === 0}
                            onClick={() => onClear(kind)}
                        >
                            Clear
                        </button>
                    </header>
                    {shown[kind].length > 0 && (
                        <dl className="bl-vars">
                            {shown[kind].map(([k, v]) => (
                                <div key={k}>
                                    <dt>{k}</dt>
                                    <dd>{v}</dd>
                                </div>
                            ))}
                        </dl>
                    )}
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
    onHint: (tick: number, hint: NonNullable<LogLine["hint"]>) => void;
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
    onHint: (tick: number, hint: NonNullable<LogLine["hint"]>) => void;
}) {
    const hint = l.hint;
    return (
        <li>
            <span className="bl-t">{clock(l.tick, TICK_MS)}</span> {l.text}
            {hint && (
                <>
                    {" "}
                    <button type="button" className="bl-hint" onClick={() => onHint(l.tick, hint)}>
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
const NO_EVALS: Snapshot["evals"] = [];
const NO_SLOTS: Snapshot["slots"] = [];

/**
 * Why the last tick ran the script or did not, and how many of the recent ticks ran it; or, a tick `looked` at, why it
 * did, the tick whose run and variables are shown for it, whether the code was `edited` since, and that the map is live.
 */
function EvalStrip({
    evals,
    looked,
    edited,
    onLive,
}: {
    evals: Snapshot["evals"];
    looked: {tick: number; record: TickRecord | null} | null;
    edited: boolean;
    onLive: () => void;
}) {
    const ticks = evals;
    const r = looked?.record;
    const last = looked ? (r ? {why: r.why, out: r.out} : undefined) : ticks.at(-1);
    const n = ticks.filter((t) => t.why != null).length;
    return (
        <div className={`bl-evals${looked ? " looked" : ""}`}>
            {looked && (
                <span className="bl-look" role="group" aria-label="Tick shown">
                    <span className="bl-look-tick">Tick {looked.tick}</span>
                    <button type="button" onClick={onLive}>
                        Live
                    </button>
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

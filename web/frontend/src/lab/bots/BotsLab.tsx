import {useEffect, useMemo, useRef, useState} from "react";
import {type SharedCamera, World3DView} from "@world3d";
import {setAssetRoot} from "@world3d/api";
import {CharacterPanel} from "./CharacterPanel.tsx";
import "./bots.css";
import {clock} from "./world.ts";
import {TICK_MS} from "./game/lab.ts";
import {isSeed} from "./game/seed.ts";
import type {Answer, FromWorker, Poke, Snapshot, ToWorker} from "./game/protocol.ts";
import LabWorker from "./game/worker.ts?worker";
import {whole} from "../../character/Edits.tsx";
import {ALL_TRAITS, type Traits} from "../../character/Panels.tsx";
import type {QuestRow} from "../../character/Progress.tsx";
import {CodePane} from "./CodePane.tsx";
import {ScriptChart} from "./ScriptChart.tsx";
import {REALMS, type Realm} from "./lang/api.ts";
import {compile} from "./lang/compiler.ts";
import {fnKey} from "./lang/names.ts";
import type {Compiled, CompileError} from "./lang/ir.ts";
import {doingText, show} from "./lang/run.ts";
import {LIBRARY_COMPILED, SCRIPT_TEMPLATES} from "./scriptSources.ts";
import {TEMPLATES, type Folder} from "./folder.ts";

const SPEEDS = [1, 2, 4, 16, 64];
/** The view's height in tiles as it opens on the bot. */
const ZOOM = 24;
const FLOOR_ROWS = 944;
const STRIP = 40;

/** The realms by name, as the lab offers them. */
const REALM_NAMES: Record<Realm, string> = {radium: "Radium", kimchi: "Kimchi"};

/**
 * The lab: a script of `folder`'s, the templates' by default, running a bot in the real world of a realm of `roots`,
 * each the root its bake is at, in a worker of its own. A run is in the realm picked, the first the lab has to start.
 */
export function BotsLab({folder = TEMPLATES, roots}: {folder?: Folder; roots: Partial<Record<Realm, string>>}) {
    const realms = REALMS.filter((r) => roots[r] !== undefined);
    // The folder's scripts, and the one open; the templates' are known up front, a served folder's come in.
    const [names, setNames] = useState(folder === TEMPLATES ? Object.keys(SCRIPT_TEMPLATES) : []);
    const [template, setTemplate] = useState(folder === TEMPLATES ? FIRST : "");
    const templateRef = useRef(template);
    const [snap, setSnap] = useState<Snapshot | null>(null);
    const [quests, setQuests] = useState<readonly QuestRow[]>([]);
    const [traits, setTraits] = useState<Traits>(ALL_TRAITS);
    const [booted, setBooted] = useState(false);
    const [failed, setFailed] = useState<string | null>(null);
    const [speed, setSpeed] = useState(1);
    const [coins, setCoins] = useState("100");
    // The seed a run starts from, as typed: blank for a random one. The run's own is in its snapshots.
    const [seedText, setSeedText] = useState("");
    // On a phone the script and the bot take turns.
    const [pane, setPane] = useState<"prog" | "world">("prog");
    const [code, setCode] = useState(folder === TEMPLATES ? SCRIPT_TEMPLATES[FIRST] : "");
    // The script the bot runs: the latest text that compiled; and the errors of the text, when it does not.
    const [program, setProgram] = useState<Compiled>(FIRST_COMPILED);
    const [errors, setErrors] = useState<CompileError[]>([]);
    const [scriptView, setScriptView] = useState<"code" | "chart">("code");
    const [openedFn, setOpenedFn] = useState("onTick");
    // The realm of the runs: its world is the one drawn, and the editor shows the API as its.
    const [realm, setRealm] = useState<Realm>(realms[0]);

    const worker = useMemo(() => new LabWorker({name: "lab world"}), []);
    // The camera the view opens with: on the bot, where its first snapshot puts it.
    const cameraRef = useRef<SharedCamera | null>(null);
    const tell = (m: ToWorker) => worker.postMessage(m);
    // The templates' first opens once the world is up; a served folder's, once it has listed them.
    const firstOpenRef = useRef(() => undefined as unknown);
    useEffect(() => {
        const heard = (e: MessageEvent<FromWorker>) => {
            const m = e.data;
            if (m.k === "tick") {
                if (m.at && !cameraRef.current) cameraRef.current = {x: m.at.x, z: m.at.y % FLOOR_ROWS, zoom: ZOOM};
                setSnap(m);
            } else if (m.k === "listening") {
                worker.postMessage({k: "boot", realm, root: roots[realm] ?? ""} satisfies ToWorker);
            } else if (m.k === "booted") {
                setBooted(true);
                firstOpenRef.current();
            } else if (m.k === "started") {
                setQuests(m.quests);
                setTraits(m.traits);
            } else setFailed(m.message);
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
    useEffect(() => {
        templateRef.current = template;
    }, [template]);

    /** New text: when it compiles, the bot runs it from its next tick, keeping the variables still declared. */
    const edit = (text: string) => {
        setCode(text);
        const r = compile(text, LIBRARY_COMPILED);
        if (!r.ok) {
            setErrors(r.errors);
            return;
        }
        setErrors([]);
        setProgram(r.program);
        tell({k: "edit", source: text});
    };

    /**
     * A new run, its bot running `text` from the start, paused: from the seed typed, else a random one; in `runIn`, the
     * realm picked.
     */
    const restart = (text: string, runIn: Realm = realm) => {
        const typed = seedText.trim();
        if (typed !== "" && !isSeed(typed)) {
            setFailed(`The seed is a whole number from ${String(-(2n ** 63n))} to ${String(2n ** 63n - 1n)}`);
            return;
        }
        setFailed(null);
        setCode(text);
        const r = compile(text, LIBRARY_COMPILED);
        setErrors(r.ok ? [] : r.errors);
        if (r.ok) setProgram(r.program);
        setOpenedFn("onTick");
        if (!r.ok) return;
        const root = roots[runIn] ?? "";
        setAssetRoot(root, true);
        tell({k: "open", realm: runIn, root, source: text, seed: typed === "" ? null : typed});
    };
    const open = (name: string) => {
        setTemplate(name);
        folder.opened(name);
        void folder.read(name).then((t) => restart(t));
    };
    const pickRealm = (r: Realm) => {
        setRealm(r);
        restart(code, r);
    };
    const reset = () => void folder.read(template).then((t) => restart(t));
    useEffect(() => {
        firstOpenRef.current = () => {
            if (folder === TEMPLATES) restart(code);
        };
    });

    // The folder's list, and its scripts as they change: the one open runs its new text from its next tick.
    const reloadRef = useRef(edit);
    useEffect(() => {
        reloadRef.current = edit;
    });
    useEffect(() => {
        if (folder === TEMPLATES || !booted) return;
        void folder.list().then((l) => {
            setNames(l.names);
            const first = l.open ?? l.names[0];
            if (first) open(first);
        });
        return folder.watch((name) => {
            if (name == null) void folder.list().then((l) => setNames(l.names));
            else if (name === templateRef.current) void folder.read(name).then((t) => reloadRef.current(t));
        });
        // Once per folder, when the world is up; `open` reads only setters and the folder.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [folder, booted]);
    const poke = (p: Poke) => tell({k: "poke", poke: p});
    const coinsAmount = whole(coins);
    const running = snap?.running ?? false;
    const run = snap?.runSource === code ? snap.run : null;
    const doing = run && doingText(run) !== "" ? doingText(run) : "Idle";

    return (
        <div className="ov bl">
            <header className="bl-bar">
                <span className="bl-title">Bots</span>
                <select aria-label="Template" value={template} onChange={(e) => open(e.target.value)}>
                    {names.map((t) => (
                        <option key={t}>{t}</option>
                    ))}
                </select>
                {realms.length > 1 && (
                    <select
                        aria-label="Realm"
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
                <button
                    type="button"
                    className="bl-primary"
                    disabled={!snap}
                    onClick={() => tell({k: "run", on: !running})}
                >
                    {running ? "Pause" : "Run"}
                </button>
                <button type="button" disabled={running || !snap} onClick={() => tell({k: "step"})}>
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
                    <nav className="bl-crumbs" aria-label="Running">
                        {["onTick", ...(run?.chain.map((c) => fnKey(c.fn, c.imported || c.lib)) ?? [])].map((f, i) => (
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
                    <EvalStrip evals={snap?.evals ?? []} />
                    {scriptView === "chart" ? (
                        <ScriptChart
                            program={program}
                            library={LIBRARY_COMPILED}
                            opened={openedFn}
                            onOpen={setOpenedFn}
                            run={run}
                        />
                    ) : (
                        <CodePane
                            label={folder.editable ? "Script" : template}
                            text={code}
                            onText={folder.editable ? (t) => edit(t) : undefined}
                            errors={errors}
                            run={run}
                            program={run ? program : null}
                            library={run ? LIBRARY_COMPILED : null}
                            realm={realm}
                        />
                    )}
                </section>
                <section className="bl-world">
                    <div className="bl-map">
                        {snap?.at && (
                            <World3DView
                                key={realm}
                                world={snap.world}
                                worldReady
                                follow={snap.name}
                                sharedView={cameraRef}
                                tickMs={TICK_MS / speed}
                                toolbar={false}
                                writeUrl={false}
                                rail={false}
                                plainLabels
                                onPickEntity={() => undefined}
                            />
                        )}
                        {!snap && (
                            <p className="bl-booting">{failed ?? (booted ? "Logging in" : "Booting the world")}</p>
                        )}
                    </div>
                    <div className="bl-inject">
                        <button type="button" disabled={!snap} onClick={() => poke({k: "attack"})}>
                            Attack now
                        </button>
                        <button type="button" disabled={!snap} onClick={() => poke({k: "teleport"})}>
                            Teleport
                        </button>
                        <button type="button" disabled={!snap} onClick={() => poke({k: "die"})}>
                            Die
                        </button>
                        <span className="bl-die">
                            <button
                                type="button"
                                disabled={!snap || coinsAmount == null || coinsAmount < 1}
                                onClick={() => {
                                    if (coinsAmount != null) poke({k: "coins", amount: coinsAmount});
                                }}
                            >
                                Give
                            </button>
                            <label>
                                <input type="number" min={1} value={coins} onChange={(e) => setCoins(e.target.value)} />
                                coins
                            </label>
                        </span>
                    </div>
                    <div className={`bl-status${snap?.stopped ? " stopped" : ""}`}>
                        {snap?.stopped ? `Stopped: ${snap.stopped}` : (failed ?? doing)}
                    </div>
                    <div className="bl-side">
                        <dl className="bl-vars">
                            {Object.entries(snap?.state ?? {}).map(([k, v]) => (
                                <div key={k}>
                                    <dt>{k}</dt>
                                    <dd>{show(v)}</dd>
                                </div>
                            ))}
                        </dl>
                        <ol className="bl-log">
                            {(snap?.log ?? [])
                                .slice()
                                .reverse()
                                .map((l) => (
                                    <li key={l.n}>
                                        <span className="bl-t">{clock(l.tick, TICK_MS)}</span> {l.text}
                                    </li>
                                ))}
                        </ol>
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
                        send={(n, edit) => tell({k: "character", n, edit})}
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

const FIRST = Object.keys(SCRIPT_TEMPLATES)[0];
const FIRST_COMPILED = compiledTemplate(FIRST);

function compiledTemplate(name: string): Compiled {
    const r = compile(SCRIPT_TEMPLATES[name], LIBRARY_COMPILED);
    if (!r.ok) throw new Error(`the ${name} template does not compile: ${r.errors.map((e) => e.message).join("; ")}`);
    return r.program;
}

/** The recent ticks: lit when the script ran, dim when nothing it reads changed. */
function EvalStrip({evals}: {evals: Snapshot["evals"]}) {
    const ticks = evals.slice(-STRIP);
    const last = ticks.at(-1);
    const n = ticks.filter((t) => t.why != null).length;
    return (
        <div className="bl-evals">
            <span className="bl-cells" aria-hidden="true">
                {Array.from({length: STRIP - ticks.length}, (_, i) => (
                    <i key={`e${i}`} className="empty" />
                ))}
                {ticks.map((t) => (
                    <i key={t.tick} className={t.why != null ? "on" : ""} />
                ))}
            </span>
            <span className="bl-evaltext">
                {last ? (last.why != null ? `Ran: ${last.why}` : "Skipped: nothing changed") : "Not started"}
                {ticks.length > 0 && (
                    <span className="bl-dim">
                        {" "}
                        · {n} of {ticks.length}
                    </span>
                )}
            </span>
        </div>
    );
}

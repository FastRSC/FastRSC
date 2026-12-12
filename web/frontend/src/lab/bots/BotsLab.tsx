import {useEffect, useMemo, useRef, useState} from "react";
import {type SharedCamera, World3DView} from "@world3d";
import "./bots.css";
import {clock} from "./world.ts";
import {INV_SIZE} from "./game/facts.ts";
import {TICK_MS} from "./game/lab.ts";
import {isSeed, randomSeed} from "./game/seed.ts";
import type {FromWorker, Poke, Snapshot, ToWorker} from "./game/protocol.ts";
import LabWorker from "./game/worker.ts?worker";
import {ItemSprite} from "./sprites.tsx";
import {item} from "./gamedata/index.ts";
import {CodePane} from "./CodePane.tsx";
import {ScriptChart} from "./ScriptChart.tsx";
import {compile} from "./lang/compiler.ts";
import {fnKey} from "./lang/names.ts";
import type {Compiled, CompileError} from "./lang/ir.ts";
import {doingText, show} from "./lang/run.ts";
import {LIBRARY_COMPILED, LIBRARY_ITEMS, SCRIPT_TEMPLATES} from "./scriptSources.ts";
import {TEMPLATES, type Folder} from "./folder.ts";

const SPEEDS = [1, 2, 4, 16, 64];
/** The view's height in tiles as it opens on the bot. */
const ZOOM = 24;
const FLOOR_ROWS = 944;
const STRIP = 40;

/**
 * The lab: a script of `folder`'s, the templates' by default, running a bot in the real world of the realm whose bake is
 * at `root`, in a worker of its own.
 */
export function BotsLab({folder = TEMPLATES, root}: {folder?: Folder; root: string}) {
    // The folder's scripts, and the one open; the templates' are known up front, a served folder's come in.
    const [names, setNames] = useState(folder === TEMPLATES ? Object.keys(SCRIPT_TEMPLATES) : []);
    const [template, setTemplate] = useState(folder === TEMPLATES ? FIRST : "");
    const templateRef = useRef(template);
    const [snap, setSnap] = useState<Snapshot | null>(null);
    const [booted, setBooted] = useState(false);
    const [failed, setFailed] = useState<string | null>(null);
    const [speed, setSpeed] = useState(1);
    const [coins, setCoins] = useState(100);
    // The seed a run starts from, as typed: blank for a random one. The run's own is in its snapshots.
    const [seedText, setSeedText] = useState("");
    // On a phone the three columns take turns.
    const [pane, setPane] = useState<"prog" | "lib" | "world">("prog");
    const [code, setCode] = useState(folder === TEMPLATES ? SCRIPT_TEMPLATES[FIRST] : "");
    // The script the bot runs: the latest text that compiled; and the errors of the text, when it does not.
    const [program, setProgram] = useState<Compiled>(FIRST_COMPILED);
    const [errors, setErrors] = useState<CompileError[]>([]);
    const [scriptView, setScriptView] = useState<"code" | "chart">("code");
    const [openedFn, setOpenedFn] = useState("onTick");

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
                worker.postMessage({k: "boot", root} satisfies ToWorker);
            } else if (m.k === "booted") {
                setBooted(true);
                firstOpenRef.current();
            } else setFailed(m.message);
        };
        worker.addEventListener("message", heard);
        return () => {
            worker.removeEventListener("message", heard);
            worker.terminate();
        };
    }, [worker, root]);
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

    /** A new run, its bot running `text` from the start, paused: from the seed typed, else a random one. */
    const restart = (text: string, name: string) => {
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
        if (r.ok) tell({k: "open", template: name, source: text, seed: typed === "" ? randomSeed() : typed});
    };
    const open = (name: string) => {
        setTemplate(name);
        folder.opened(name);
        void folder.read(name).then((t) => restart(t, name));
    };
    const reset = () => void folder.read(template).then((t) => restart(t, template));
    useEffect(() => {
        firstOpenRef.current = () => {
            if (folder === TEMPLATES) restart(code, template);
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
                <ScriptLibrary />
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
                        />
                    )}
                </section>
                <section className="bl-world">
                    <div className="bl-map">
                        {snap?.at && (
                            <World3DView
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
                            <button type="button" disabled={!snap} onClick={() => poke({k: "coins", amount: coins})}>
                                Give
                            </button>
                            <label>
                                <input
                                    type="number"
                                    min={1}
                                    value={coins}
                                    onChange={(e) => setCoins(Math.max(1, Number(e.target.value)))}
                                />
                                coins
                            </label>
                        </span>
                    </div>
                    <div className={`bl-status${snap?.stopped ? " stopped" : ""}`}>
                        {snap?.stopped ? `Stopped: ${snap.stopped}` : (failed ?? doing)}
                    </div>
                    <div className="bl-lower">
                        <Inventory snap={snap} />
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
                    </div>
                </section>
            </main>
            <nav className="bl-tabs" aria-label="Panes">
                {(
                    [
                        ["lib", "Library"],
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

const FIRST = Object.keys(SCRIPT_TEMPLATES)[0];
const FIRST_COMPILED = compiledTemplate(FIRST);

function compiledTemplate(name: string): Compiled {
    const r = compile(SCRIPT_TEMPLATES[name], LIBRARY_COMPILED);
    if (!r.ok) throw new Error(`the ${name} template does not compile: ${r.errors.map((e) => e.message).join("; ")}`);
    return r.program;
}

/** The library's workflows, for a script: what each is called with, and what it does. */
function ScriptLibrary() {
    return (
        <aside className="bl-lib">
            <h3>@fastrsc/library</h3>
            <ul className="bl-libcode">
                {LIBRARY_ITEMS.map((f) => (
                    <li key={f.name}>
                        <code>
                            {f.name}({f.params})
                        </code>
                        {f.doc && <span className="bl-dim">{f.doc}</span>}
                    </li>
                ))}
            </ul>
        </aside>
    );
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

function Inventory({snap}: {snap: Snapshot | null}) {
    const slots = snap?.inventory ?? [];
    const worn = slots.filter((i) => i.wielded);
    const hits = snap?.hits;
    return (
        <div className="bl-inv">
            <div className="bl-hp">
                <span style={{width: hits ? `${(100 * hits.current) / Math.max(1, hits.max)}%` : 0}} />
                <b>{hits ? `${String(hits.current)}/${String(hits.max)}` : ""}</b>
            </div>
            <div className="bl-worn">
                <div className="bl-slot">{worn[0] && <ItemSprite id={worn[0].id} size={26} />}</div>
                <span>{worn.length ? worn.map((i) => item(i.id).name).join(", ") : "Nothing worn"}</span>
            </div>
            <div className="bl-slots">
                {Array.from({length: INV_SIZE}, (_, i) => (
                    <div key={i} className={`bl-slot${slots[i]?.wielded ? " worn" : ""}`}>
                        {slots[i] && <ItemSprite id={slots[i].id} size={26} />}
                        {slots[i] && slots[i].amount > 1 && <b className="bl-stack">{slots[i].amount}</b>}
                    </div>
                ))}
            </div>
        </div>
    );
}

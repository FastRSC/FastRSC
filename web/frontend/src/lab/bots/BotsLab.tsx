import {useEffect, useReducer, useRef, useState} from "react";
import "./bots.css";
import {clock} from "./world.ts";
import {
    attack,
    die,
    resume,
    BRIDGE,
    H,
    INV_SIZE,
    ITEMS,
    newSim,
    setBlocked,
    fell,
    setOutOfStock,
    SPOTS,
    status,
    stepScript,
    teleport,
    shutDoors,
    Tile,
    WALL_IDS,
    TICK_MS,
    view,
    W,
    type Script,
    type Sim,
} from "./sim.ts";
import {scenery as sceneryData} from "./gamedata/index.ts";
import {ItemSprite, sprite, useSpritesLoaded, type PortraitSource} from "./sprites.tsx";
import {CodePane} from "./CodePane.tsx";
import {ScriptChart} from "./ScriptChart.tsx";
import {compile} from "./lang/compiler.ts";
import {fnKey} from "./lang/names.ts";
import type {Compiled, CompileError} from "./lang/ir.ts";
import {show, start} from "./lang/run.ts";
import {hostOf} from "./lang/host.ts";
import {LIBRARY_COMPILED, LIBRARY_ITEMS, SCRIPT_TEMPLATES} from "./scriptSources.ts";
import {TEMPLATES, type Folder} from "./folder.ts";

const SPEEDS = [1, 2, 4, 16, 64];
const TILE = 24;
const STRIP = 40;

/** The lab: a script of `folder`'s running in a little world, the templates' by default. */
export function BotsLab({folder = TEMPLATES}: {folder?: Folder}) {
    // The folder's scripts, and the one open; the templates' are known up front, a served folder's come in.
    const [names, setNames] = useState(folder === TEMPLATES ? Object.keys(SCRIPT_TEMPLATES) : []);
    const [template, setTemplate] = useState(folder === TEMPLATES ? FIRST : "");
    const templateRef = useRef(template);
    // The sim is mutated in place by each tick; `redraw` renders what it now holds.
    const [s, setS] = useState<Sim>(() => newSim(Date.now() & 0xffff));
    const [, redraw] = useReducer((n: number) => n + 1, 0);
    const [running, setRunning] = useState(true);
    const [speed, setSpeed] = useState(1);
    // On a phone the three columns take turns.
    const [pane, setPane] = useState<"prog" | "lib" | "world">("prog");
    const [code, setCode] = useState(folder === TEMPLATES ? SCRIPT_TEMPLATES[FIRST] : "");
    // The script the sim runs: the latest text that compiled; and the errors of the text, when it does not.
    const [script, setScript] = useState<Script>(() => scriptOf(FIRST_COMPILED, s, null));
    const [errors, setErrors] = useState<CompileError[]>([]);
    const scriptRef = useRef(script);
    const [scriptView, setScriptView] = useState<"code" | "chart">("code");
    const [openedFn, setOpenedFn] = useState("onTick");

    const sRef = useRef(s);
    useEffect(() => {
        scriptRef.current = script;
        sRef.current = s;
        templateRef.current = template;
    }, [script, s, template]);

    /** New text: when it compiles, the sim runs it from its next tick, keeping the variables still declared. */
    const edit = (text: string, sim = s, from: Script | null = script) => {
        setCode(text);
        const r = compile(text, LIBRARY_COMPILED);
        if (!r.ok) {
            setErrors(r.errors);
            return;
        }
        setErrors([]);
        setScript(scriptOf(r.program, sim, from));
    };

    useEffect(() => {
        if (!running) return;
        const id = setInterval(() => {
            stepScript(s, scriptRef.current);
            if (s.stopped) setRunning(false);
            redraw();
        }, TICK_MS / speed);
        return () => clearInterval(id);
    }, [running, speed, s]);

    useEffect(() => {
        (window as unknown as {__lab: unknown}).__lab = {sim: s, redraw};
    }, [s]);

    /** A new world, running `text` from the start. */
    const restart = (text: string) => {
        const sim = newSim(Date.now() & 0xffff);
        setS(sim);
        edit(text, sim, null);
        setOpenedFn("onTick");
        setRunning(false);
    };
    const open = (name: string) => {
        setTemplate(name);
        folder.opened(name);
        void folder.read(name).then(restart);
    };
    const reset = () => void folder.read(template).then(restart);

    // The folder's list, and its scripts as they change: the one open runs its new text from its next tick.
    const reloadRef = useRef((text: string) => {
        edit(text, sRef.current, scriptRef.current);
    });
    useEffect(() => {
        reloadRef.current = (text: string) => {
            edit(text, sRef.current, scriptRef.current);
        };
    });
    useEffect(() => {
        if (folder === TEMPLATES) return;
        void folder.list().then((l) => {
            setNames(l.names);
            const first = l.open ?? l.names[0];
            if (first) open(first);
        });
        return folder.watch((name) => {
            if (name == null) void folder.list().then((l) => setNames(l.names));
            else if (name === templateRef.current) void folder.read(name).then((t) => reloadRef.current(t));
        });
        // Once per folder; `open` reads only setters and the folder.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [folder]);
    const poke = (f: () => void) => {
        f();
        redraw();
    };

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
                    onClick={() => {
                        resume(s);
                        setRunning(!running);
                    }}
                >
                    {running ? "Pause" : "Run"}
                </button>
                <button type="button" disabled={running} onClick={() => poke(() => stepScript(s, script))}>
                    Step
                </button>
                <button type="button" onClick={() => reset()}>
                    Reset
                </button>
                <span className="bl-speed" role="group" aria-label="Speed">
                    {SPEEDS.map((x) => (
                        <button type="button" key={x} className={x === speed ? "on" : ""} onClick={() => setSpeed(x)}>
                            {x}×
                        </button>
                    ))}
                </span>
                <span className="bl-clock">{clock(s.tick, TICK_MS)}</span>
            </header>
            <main className={`bl-main pane-${pane}`}>
                <ScriptLibrary />
                <section className="bl-prog">
                    <nav className="bl-crumbs" aria-label="Running">
                        {["onTick", ...(s.run?.chain.map((c) => fnKey(c.fn, c.imported || c.lib)) ?? [])].map(
                            (f, i) => (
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
                            ),
                        )}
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
                    <EvalStrip sim={s} />
                    {scriptView === "chart" ? (
                        <ScriptChart
                            program={script.program}
                            library={script.library}
                            opened={openedFn}
                            onOpen={setOpenedFn}
                            run={s.runFor?.program === script.program ? s.run : null}
                        />
                    ) : (
                        <CodePane
                            label={folder.editable ? "Script" : template}
                            text={code}
                            onText={folder.editable ? (t) => edit(t) : undefined}
                            errors={errors}
                            run={s.runFor?.program.source === code ? s.run : null}
                            program={s.runFor?.program.source === code ? s.runFor.program : null}
                            library={s.runFor?.program.source === code ? s.runFor.library : null}
                        />
                    )}
                </section>
                <section className="bl-world">
                    <MapView sim={s} />
                    <div className="bl-inject">
                        <button type="button" onClick={() => poke(() => attack(s))}>
                            Attack now
                        </button>
                        <button type="button" onClick={() => poke(() => fell(s))}>
                            Fell my tree
                        </button>
                        <button type="button" onClick={() => poke(() => setBlocked(s, !s.blocked))}>
                            {s.blocked ? "Clear path" : "Block path"}
                        </button>
                        <button type="button" onClick={() => poke(() => setOutOfStock(s, !s.outOfStock))}>
                            {s.outOfStock ? "Restock shops" : "Shops out of stock"}
                        </button>
                        <button type="button" onClick={() => poke(() => teleport(s))}>
                            Teleport
                        </button>
                        <button type="button" onClick={() => poke(() => shutDoors(s))}>
                            Shut the door
                        </button>
                        <span className="bl-die">
                            <button type="button" onClick={() => poke(() => die(s))}>
                                Die
                            </button>
                            <label>
                                with
                                <input
                                    type="number"
                                    min={0}
                                    value={s.respawnCoins}
                                    onChange={(e) => poke(() => (s.respawnCoins = Math.max(0, Number(e.target.value))))}
                                />
                                coins
                            </label>
                        </span>
                    </div>
                    <div className={`bl-status${s.stopped ? " stopped" : ""}`}>
                        {s.stopped ? `Stopped: ${s.stopped}` : status(s)}
                    </div>
                    <div className="bl-lower">
                        <Inventory sim={s} />
                        <div className="bl-side">
                            <dl className="bl-vars">
                                {Object.entries(script.state).map(([k, v]) => (
                                    <div key={k}>
                                        <dt>{k}</dt>
                                        <dd>{show(v)}</dd>
                                    </div>
                                ))}
                            </dl>
                            <ol className="bl-log">
                                {s.log
                                    .slice(-40)
                                    .reverse()
                                    .map((l, i) => (
                                        <li key={`${l.tick}-${i}`}>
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

/** A compiled script set going in a sim: its variables from `from` where it still declares them, else fresh. */
function scriptOf(program: Compiled, sim: Sim, from: Script | null): Script {
    const fresh = start(program, LIBRARY_COMPILED, hostOf(view(sim)));
    const old = from?.state ?? {};
    for (const k of Object.keys(fresh.state)) if (Object.hasOwn(old, k)) fresh.state[k] = old[k];
    return {program, library: LIBRARY_COMPILED, ...fresh};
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

/** The recent ticks: lit when the script ran, dim when nothing it reads changed; and what it remembers. */
function EvalStrip({sim}: {sim: Sim}) {
    const ticks = sim.evals.slice(-STRIP);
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

function Inventory({sim}: {sim: Sim}) {
    const slots = sim.me.inv;
    const worn = slots.filter((i) => i.worn).map((i) => i.item);
    return (
        <div className="bl-inv">
            <div className="bl-hp">
                <span style={{width: `${(100 * sim.me.hp) / sim.me.maxHp}%`}} />
                <b>
                    {sim.me.hp}/{sim.me.maxHp}
                </b>
            </div>
            <div className="bl-worn">
                <div className="bl-slot">{worn[0] && <ItemSprite item={worn[0]} size={26} />}</div>
                <span>{worn.length ? worn.join(", ") : "Nothing worn"}</span>
            </div>
            <div className="bl-slots">
                {Array.from({length: INV_SIZE}, (_, i) => (
                    <div key={i} className={`bl-slot${slots[i]?.worn ? " worn" : ""}`}>
                        {slots[i] && <ItemSprite item={slots[i].item} size={26} />}
                        {slots[i] && slots[i].amount > 1 && <b className="bl-stack">{slots[i].amount}</b>}
                    </div>
                ))}
            </div>
        </div>
    );
}

const TILE_FILL: Record<Tile, string> = {
    [Tile.Grass]: "#3d5a2a",
    [Tile.Water]: "#2b4f78",
    [Tile.Bridge]: "#7a5a33",
    [Tile.Bank]: "#6b6b72",
    [Tile.Wild]: "#3a2f2a",
    [Tile.Shop]: "#7d6a4a",
    [Tile.Floor]: "#6e5a44",
};

const WALL_STROKE: Record<number, string> = {
    [WALL_IDS.Wall]: "#d8d0bc",
    [WALL_IDS.Door]: "#9a6a35",
    [WALL_IDS.Fence]: "#a07a48",
};

function MapView({sim}: {sim: Sim}) {
    useSpritesLoaded();
    const ref = useRef<HTMLCanvasElement>(null);
    const clickRef = useRef({seq: -1, at: 0});
    useEffect(() => {
        const g = ref.current?.getContext("2d");
        if (!g) return;
        const click = clickRef.current;
        if (sim.click && sim.click.seq !== click.seq) {
            click.seq = sim.click.seq;
            click.at = performance.now();
        }
        let frame = 0;
        const paint = () => {
            const age = (performance.now() - click.at) / CROSS_MS;
            draw(g, sim, age < 1 ? age : null);
            if (age < 1) frame = requestAnimationFrame(paint);
        };
        paint();
        return () => cancelAnimationFrame(frame);
    });
    return (
        <div className="bl-map">
            <canvas ref={ref} width={W * TILE} height={H * TILE} />
        </div>
    );
}

const CROSS_MS = 450;
const COIN = "#e9c64a";

/** `crossAge` runs 0 to 1 over the latest click's cross, null once it has faded. */
function draw(g: CanvasRenderingContext2D, s: Sim, crossAge: number | null) {
    const T = TILE;
    for (let y = 0; y < H; y++) {
        for (let x = 0; x < W; x++) {
            g.fillStyle = TILE_FILL[s.tiles[y * W + x]];
            g.fillRect(x * T, y * T, T, T);
        }
    }
    g.strokeStyle = "rgb(0 0 0 / 0.12)";
    g.lineWidth = 1;
    for (let x = 0; x <= W; x++) {
        g.beginPath();
        g.moveTo(x * T + 0.5, 0);
        g.lineTo(x * T + 0.5, H * T);
        g.stroke();
    }
    for (let y = 0; y <= H; y++) {
        g.beginPath();
        g.moveTo(0, y * T + 0.5);
        g.lineTo(W * T, y * T + 0.5);
        g.stroke();
    }
    g.font = "11px system-ui, sans-serif";
    g.textAlign = "center";
    for (const sp of SPOTS) {
        g.strokeStyle = "rgb(255 255 255 / 0.25)";
        g.setLineDash([3, 3]);
        g.strokeRect((sp.x - sp.r) * T + 0.5, (sp.y - sp.r) * T + 0.5, (2 * sp.r + 1) * T, (2 * sp.r + 1) * T);
        g.setLineDash([]);
        const out = s.shops.some((sh) => sh.name === sp.name) && s.outOfStock;
        g.fillStyle = out ? "rgb(255 123 114 / 0.9)" : "rgb(255 255 255 / 0.6)";
        g.fillText(sp.name, sp.x * T + T / 2, (sp.y - sp.r) * T - 3 + (sp.y - sp.r <= 0 ? 14 : 0));
    }
    if (s.blocked) {
        const {x, y} = BRIDGE;
        g.fillStyle = "#4a3320";
        g.fillRect(x * T, y * T + 4, 2 * T, T - 8);
        g.strokeStyle = "#ff7b72";
        g.lineWidth = 2;
        g.beginPath();
        g.moveTo(x * T + 4, y * T + 4);
        g.lineTo(x * T + 2 * T - 4, y * T + T - 4);
        g.moveTo(x * T + 2 * T - 4, y * T + 4);
        g.lineTo(x * T + 4, y * T + T - 4);
        g.stroke();
    }
    const chopping = s.batch && s.batch.k !== "shear" ? s.batch.on : -1;
    // The game's own art standing on its tile, its foot at the tile's foot, `tall` tiles high at most; null till loaded.
    const stand = (source: PortraitSource, x: number, y: number, tall: number): number | null => {
        const img = sprite(source);
        if (!img) return null;
        const k = Math.min((tall * T) / img.h, (2 * T) / img.w);
        const w = img.w * k;
        const h = img.h * k;
        g.drawImage(img.canvas, 0, 0, img.w, img.h, x * T + T / 2 - w / 2, (y + 1) * T - 3 - h, w, h);
        return (y + 1) * T - 3 - h;
    };
    const ring = (x: number, y: number, colour: string) => {
        g.strokeStyle = colour;
        g.lineWidth = 2;
        g.beginPath();
        g.ellipse(x * T + T / 2, (y + 1) * T - 4, T * 0.45, T * 0.2, 0, 0, Math.PI * 2);
        g.stroke();
    };
    for (const pile of s.ground) {
        const img = sprite({kind: "item", id: ITEMS[pile.item].id});
        if (img) {
            const k = Math.min((0.9 * T) / img.w, (0.9 * T) / img.h);
            g.drawImage(
                img.canvas,
                pile.x * T + (T - img.w * k) / 2,
                pile.y * T + (T - img.h * k) / 2,
                img.w * k,
                img.h * k,
            );
            continue;
        }
        g.fillStyle = pile.item === "Coins" ? COIN : "#e8e4d8";
        g.beginPath();
        g.arc(pile.x * T + T / 2, pile.y * T + T / 2, 4, 0, Math.PI * 2);
        g.fill();
    }
    const path = s.walk?.path ?? [];
    if (path.length) {
        g.strokeStyle = "rgb(233 185 73 / 0.6)";
        g.lineWidth = 2;
        g.setLineDash([4, 4]);
        g.beginPath();
        g.moveTo(s.me.x * T + T / 2, s.me.y * T + T / 2);
        for (const p of path) g.lineTo(p.x * T + T / 2, p.y * T + T / 2);
        g.stroke();
        g.setLineDash([]);
    }
    // Scenery back to front, a nearer row's covering a farther one's; the people over it, as dots.
    // A thing of more tiles than one stands at the middle of its front row.
    for (const r of [...s.scenery].sort((a, b) => a.y - b.y)) {
        const d = sceneryData(r.base);
        const down = r.kind !== r.base;
        const rock = d.command1 === "Mine";
        const x = r.x + (d.width - 1) / 2;
        const y = r.y + d.height - 1;
        if (r.id === chopping) ring(x, y, "#e9b949");
        const tall = down ? 0.9 : d.command1 === "Chop" ? 2 : 1.1;
        if (stand({kind: "object", id: r.kind, dir: 0}, x, y, tall) != null) continue;
        g.fillStyle = down ? "#6b4a2b" : rock ? "#7d7d86" : "#6f9e3b";
        g.beginPath();
        g.arc(x * T + T / 2, y * T + T / 2, down ? 5 : 9, 0, Math.PI * 2);
        g.fill();
    }
    g.lineWidth = 3;
    for (const w of s.walls) {
        const stroke = WALL_STROKE[w.kind];
        if (!stroke) continue;
        g.strokeStyle = stroke;
        g.beginPath();
        g.moveTo(w.x * T, w.y * T);
        g.lineTo((w.x + (w.dir === 0 ? 1 : 0)) * T, (w.y + (w.dir === 1 ? 1 : 0)) * T);
        g.stroke();
    }
    const dot = (x: number, y: number, fill: string, label: string, r = 6) => {
        g.fillStyle = fill;
        g.strokeStyle = "#000";
        g.lineWidth = 1.5;
        g.beginPath();
        g.arc(x * T + T / 2, y * T + T / 2, r, 0, Math.PI * 2);
        g.fill();
        g.stroke();
        if (!label) return;
        g.fillStyle = "#fff";
        g.fillText(label, x * T + T / 2, y * T - 2);
    };
    for (const o of s.others) dot(o.x, o.y, "#e8ebef", o.name);
    for (const n of s.npcs) {
        if (n.hp <= 0) continue;
        const small = n.name === "Goblin" || n.name === "Sheep";
        const fill = n.name === "Sheep" ? "#f2efe6" : n.name === "Goblin" ? "#7fbf4a" : n.fixed ? "#8fb4ff" : "#ff7b72";
        dot(n.x, n.y, fill, small ? "" : n.name, small ? 5 : 6);
    }
    if (s.combat && s.combat.npc.hp > 0) {
        g.strokeStyle = "#ff7b72";
        g.lineWidth = 2;
        g.beginPath();
        g.arc(s.combat.npc.x * T + T / 2, s.combat.npc.y * T + T / 2, 10, 0, Math.PI * 2);
        g.stroke();
    }
    dot(s.me.x, s.me.y, "#e9b949", "You");
    if (s.click && crossAge != null) {
        // The stock client's click cross: yellow on a tile walked to, red on what is acted on.
        const r = 7 * (1 - crossAge * 0.5);
        const cx = s.click.x * T + T / 2;
        const cy = s.click.y * T + T / 2;
        g.globalAlpha = 1 - crossAge;
        g.strokeStyle = s.click.kind === "walk" ? "#ffe14a" : "#ff3b30";
        g.lineWidth = 3;
        g.beginPath();
        g.moveTo(cx - r, cy - r);
        g.lineTo(cx + r, cy + r);
        g.moveTo(cx + r, cy - r);
        g.lineTo(cx - r, cy + r);
        g.stroke();
        g.globalAlpha = 1;
    }
}

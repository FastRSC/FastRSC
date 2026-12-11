import {useEffect, useReducer, useRef, useState} from "react";
import "./bots.css";
import {clock, TEMPLATES, type Place, type Program} from "./program.ts";
import {
    attack,
    die,
    resume,
    BRIDGE,
    H,
    INV_SIZE,
    newSim,
    setBlocked,
    setOutOfStock,
    SHOPS,
    SPOTS,
    status,
    steal,
    step,
    teleport,
    Tile,
    TICK_MS,
    W,
    type Sim,
} from "./sim.ts";
import {ItemGlyph} from "./ItemGlyph";
import {Breadcrumb, FlowEditor, Library, type Opened, type Pick} from "./Editor";
import {DndProvider} from "./dnd.tsx";
import {Orb} from "./Orb.tsx";
import {ChartFlow} from "./Chart.tsx";

const SPEEDS = [1, 2, 4, 16, 64];
const TILE = 24;
const STRIP = 40;

export function BotsLab() {
    const [template, setTemplate] = useState("Woodcutter");
    const [program, setProgram] = useState<Program>(() => TEMPLATES.Woodcutter());
    // The sim is mutated in place by each tick; `redraw` renders what it now holds.
    const [s, setS] = useState<Sim>(() => newSim(Date.now() & 0xffff));
    const programRef = useRef(program);
    const [, redraw] = useReducer((n: number) => n + 1, 0);
    const [running, setRunning] = useState(false);
    const [speed, setSpeed] = useState(1);
    const [pick, setPick] = useState<Pick>(null);
    const [opened, setOpened] = useState<Opened>({flow: "Woodcutter", path: ""});
    const [chart, setChart] = useState(false);

    useEffect(() => {
        programRef.current = program;
    }, [program]);

    useEffect(() => {
        if (!running) return;
        const id = setInterval(() => {
            step(s, programRef.current);
            if (s.stopped) setRunning(false);
            redraw();
        }, TICK_MS / speed);
        return () => clearInterval(id);
    }, [running, speed, s]);

    useEffect(() => {
        (window as unknown as {__lab: unknown}).__lab = {sim: s, open: setOpened, redraw};
    }, [s]);

    const reset = (t = template) => {
        setS(newSim(Date.now() & 0xffff));
        const p = TEMPLATES[t]();
        setProgram(p);
        setOpened({flow: p.main, path: ""});
        setRunning(false);
    };
    const poke = (f: () => void) => {
        f();
        redraw();
    };
    const trace = s.trace;
    const lastEval = s.evals.at(-1);
    const evalTick = [...s.evals].reverse().find((e) => e.why != null)?.tick ?? -1;
    const interval = TICK_MS / speed;
    // The orb lands within the tick; at 16x and faster it does not travel, the trail is drawn at once.
    const orbMs = interval >= 150 ? Math.min(interval * 0.7, 520) : 0;

    return (
        <DndProvider program={program} onDrop={setProgram}>
            <div className="ov bl">
                <header className="bl-bar">
                    <span className="bl-title">Bots</span>
                    <select
                        aria-label="Template"
                        value={template}
                        onChange={(e) => {
                            setTemplate(e.target.value);
                            reset(e.target.value);
                        }}
                    >
                        {Object.keys(TEMPLATES).map((t) => (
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
                    <button type="button" disabled={running} onClick={() => poke(() => step(s, program))}>
                        Step
                    </button>
                    <button type="button" onClick={() => reset()}>
                        Reset
                    </button>
                    <span className="bl-speed" role="group" aria-label="Speed">
                        {SPEEDS.map((x) => (
                            <button
                                type="button"
                                key={x}
                                className={x === speed ? "on" : ""}
                                onClick={() => setSpeed(x)}
                            >
                                {x}×
                            </button>
                        ))}
                    </span>
                    <span className="bl-speed" role="group" aria-label="View">
                        <button type="button" className={chart ? "" : "on"} onClick={() => setChart(false)}>
                            List
                        </button>
                        <button type="button" className={chart ? "on" : ""} onClick={() => setChart(true)}>
                            Flow
                        </button>
                    </span>
                    <span className="bl-clock">{clock(s.tick, TICK_MS)}</span>
                </header>
                <main className="bl-main">
                    <Library
                        program={program}
                        opened={opened}
                        onOpen={setOpened}
                        onChange={setProgram}
                        setPick={setPick}
                    />
                    <section className="bl-prog">
                        <Breadcrumb trace={trace} opened={opened} onOpen={setOpened} />
                        <EvalStrip sim={s} />
                        <div className={`bl-progwrap${lastEval && lastEval.why == null ? " skipped" : ""}`}>
                            <FlowEditor
                                program={program}
                                opened={opened}
                                trace={opened.path == null ? null : trace}
                                tick={s.tick}
                                pulse={{key: `t${s.actedAt}`, delay: orbMs}}
                                onProgram={setProgram}
                                onOpen={setOpened}
                                setPick={setPick}
                                chart={
                                    chart
                                        ? (view, name, path, edKey) => (
                                              <ChartFlow view={view} name={name} path={path} edKey={edKey} depth={0} />
                                          )
                                        : undefined
                                }
                            />
                            <Orb
                                kind={chart ? "chart" : "lane"}
                                trace={opened.path == null ? null : trace}
                                evalTick={evalTick}
                                skipped={lastEval?.why == null}
                                ms={orbMs}
                            />
                        </div>
                    </section>
                    <section className="bl-world">
                        <MapView
                            sim={s}
                            pick={pick}
                            onPick={(p) => {
                                pick?.(p);
                                setPick(null);
                            }}
                        />
                        <div className="bl-inject">
                            <button type="button" onClick={() => poke(() => attack(s))}>
                                Attack now
                            </button>
                            <button type="button" onClick={() => poke(() => steal(s))}>
                                Steal my tree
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
                                        onChange={(e) =>
                                            poke(() => (s.respawnCoins = Math.max(0, Number(e.target.value))))
                                        }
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
                                    {program.vars.map((v) => (
                                        <div key={v}>
                                            <dt>{v}</dt>
                                            <dd>{s.vars[v] ?? 0}</dd>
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
            </div>
        </DndProvider>
    );
}

/** The recent ticks: lit when the program was evaluated, dim when nothing it reads changed; and what it remembers. */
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
                {last ? (last.why != null ? `Evaluated: ${last.why}` : "Skipped: nothing changed") : "Not started"}
                {ticks.length > 0 && (
                    <span className="bl-dim">
                        {" "}
                        · {n} of {ticks.length}
                    </span>
                )}
            </span>
            {sim.fails.map((f) => (
                <span key={`${f.row}${f.where}`} className="bl-remember">
                    {f.why} · {Math.max(0, Math.round(((f.until - sim.tick) * TICK_MS) / 1000))} s
                </span>
            ))}
        </div>
    );
}

function Inventory({sim}: {sim: Sim}) {
    const inv = sim.me.inv;
    const slots = sim.me.coins > 0 ? ["Coins", ...inv] : inv;
    return (
        <div className="bl-inv">
            <div className="bl-hp">
                <span style={{width: `${(100 * sim.me.hp) / sim.me.maxHp}%`}} />
                <b>
                    {sim.me.hp}/{sim.me.maxHp}
                </b>
            </div>
            <div className="bl-worn">
                <div className="bl-slot">{sim.me.worn && <ItemGlyph item={sim.me.worn} size={26} />}</div>
                <span>{sim.me.worn ?? "Nothing worn"}</span>
            </div>
            <div className="bl-slots">
                {Array.from({length: INV_SIZE}, (_, i) => (
                    <div key={i} className="bl-slot">
                        {slots[i] && <ItemGlyph item={slots[i]} size={26} />}
                        {slots[i] === "Coins" && <b className="bl-stack">{sim.me.coins}</b>}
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
};

function MapView({sim, pick, onPick}: {sim: Sim; pick: Pick; onPick: (p: Place) => void}) {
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
        <div className={`bl-map${pick ? " picking" : ""}`}>
            <canvas
                ref={ref}
                width={W * TILE}
                height={H * TILE}
                onClick={(e) => {
                    if (!pick) return;
                    const r = e.currentTarget.getBoundingClientRect();
                    const x = Math.floor(((e.clientX - r.left) / r.width) * W);
                    const y = Math.floor(((e.clientY - r.top) / r.height) * H);
                    onPick({x, y});
                }}
            />
            {pick && <div className="bl-pickhint">Click a tile</div>}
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
        const out = SHOPS.some((sh) => sh.name === sp.name) && s.outOfStock;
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
    for (const r of s.res) {
        const cx = r.x * T + T / 2;
        const cy = r.y * T + T / 2;
        const up = r.respawnAt <= s.tick;
        const rock = r.kind.endsWith("rock");
        if (!up) {
            g.fillStyle = rock ? "#55555c" : "#6b4a2b";
            g.beginPath();
            g.arc(cx, cy, rock ? 6 : 5, 0, Math.PI * 2);
            g.fill();
            continue;
        }
        g.fillStyle = rock ? "#7d7d86" : r.kind === "Oak" ? "#2f6e2a" : "#6f9e3b";
        g.beginPath();
        g.arc(cx, cy, rock ? 9 : 10, 0, Math.PI * 2);
        g.fill();
        if (rock) {
            g.fillStyle = r.kind === "Iron rock" ? "#8a4b3a" : "#c87a3c";
            g.fillRect(cx - 3, cy - 3, 4, 4);
            g.fillRect(cx + 2, cy + 1, 3, 3);
        }
        if (r.takenBy && r.takenBy !== "me") {
            g.strokeStyle = "#ff7b72";
            g.lineWidth = 2;
            g.stroke();
        } else if (r.takenBy === "me") {
            g.strokeStyle = "#e9b949";
            g.lineWidth = 2;
            g.stroke();
        }
    }
    for (const pile of s.ground) {
        g.fillStyle = COIN;
        g.beginPath();
        g.arc(pile.x * T + T / 2 - 3, pile.y * T + T / 2 + 2, 3.5, 0, Math.PI * 2);
        g.arc(pile.x * T + T / 2 + 3, pile.y * T + T / 2 + 3, 3.5, 0, Math.PI * 2);
        g.arc(pile.x * T + T / 2, pile.y * T + T / 2 - 2, 3.5, 0, Math.PI * 2);
        g.fill();
    }
    if (s.path.length) {
        g.strokeStyle = "rgb(233 185 73 / 0.6)";
        g.lineWidth = 2;
        g.setLineDash([4, 4]);
        g.beginPath();
        g.moveTo(s.me.x * T + T / 2, s.me.y * T + T / 2);
        for (const p of s.path) g.lineTo(p.x * T + T / 2, p.y * T + T / 2);
        g.stroke();
        g.setLineDash([]);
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
        const goblin = n.name === "Goblin";
        dot(n.x, n.y, goblin ? "#7fbf4a" : "#ff7b72", goblin ? "" : n.name, goblin ? 5 : 6);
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

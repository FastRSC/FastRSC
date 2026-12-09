import {useEffect, useReducer, useRef, useState} from "react";
import "./bots.css";
import {clock, TEMPLATES, type Place, type Program} from "./program.ts";
import {
    attack,
    resume,
    BRIDGE,
    H,
    INV_SIZE,
    newSim,
    setBlocked,
    SPOTS,
    status,
    steal,
    step,
    Tile,
    TICK_MS,
    W,
    type Sim,
} from "./sim.ts";
import {ItemGlyph} from "./ItemGlyph";
import {Breadcrumb, FlowEditor, Library, type Anim, type Opened, type Pick} from "./Editor";

const SPEEDS = [1, 2, 4, 16, 64];
const TILE = 24;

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
        (window as unknown as {__lab: unknown}).__lab = {sim: s, open: setOpened};
    }, [s]);

    const reset = (t = template) => {
        setS(newSim(Date.now() & 0xffff));
        const p = TEMPLATES[t]();
        setProgram(p);
        setOpened({flow: p.main, path: ""});
        setRunning(false);
    };
    const trace = s.trace;
    const frame = opened.path == null ? null : (trace?.chain.find((f) => f.path === opened.path) ?? null);
    // At 4x and slower each tick sweeps down the rows it checked and pulses the row that acted; faster, only a change
    // of the acting row pulses, and nothing sweeps.
    const interval = TICK_MS / speed;
    const animate = running && interval >= 150;
    const checked = frame ? (frame.fired ?? frame.rows.length - 1) : -1;
    const sweepMs = Math.min(240, interval * 0.4);
    const anim: Anim = {
        sweep: animate && checked >= 0 ? {key: s.tick, step: sweepMs / (checked + 1)} : null,
        pulse: animate ? {key: `t${s.actedAt}`, delay: sweepMs} : {key: `r${frame?.fired ?? "-"}`, delay: 0},
    };

    return (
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
                <button
                    type="button"
                    disabled={running}
                    onClick={() => {
                        step(s, program);
                        redraw();
                    }}
                >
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
            <main className="bl-main">
                <Library program={program} opened={opened} onOpen={setOpened} onChange={setProgram} setPick={setPick} />
                <section className="bl-prog">
                    <Breadcrumb trace={trace} opened={opened} onOpen={setOpened} />
                    <FlowEditor
                        program={program}
                        opened={opened}
                        frame={frame}
                        anim={anim}
                        onChange={setProgram}
                        onOpen={setOpened}
                        setPick={setPick}
                    />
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
                        <button
                            type="button"
                            onClick={() => {
                                attack(s);
                                redraw();
                            }}
                        >
                            Attack now
                        </button>
                        <button
                            type="button"
                            onClick={() => {
                                steal(s);
                                redraw();
                            }}
                        >
                            Steal my tree
                        </button>
                        <button
                            type="button"
                            onClick={() => {
                                setBlocked(s, !s.blocked);
                                redraw();
                            }}
                        >
                            {s.blocked ? "Clear path" : "Block path"}
                        </button>
                    </div>
                    <div className={`bl-status${s.stopped ? " stopped" : ""}`}>
                        {s.stopped ? `Stopped: ${s.stopped}` : status(s, program)}
                    </div>
                    <div className="bl-lower">
                        <Inventory sim={s} />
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
                </section>
            </main>
        </div>
    );
}

function Inventory({sim}: {sim: Sim}) {
    const inv = sim.me.inv;
    return (
        <div className="bl-inv">
            <div className="bl-hp">
                <span style={{width: `${(100 * sim.me.hp) / sim.me.maxHp}%`}} />
                <b>
                    {sim.me.hp}/{sim.me.maxHp}
                </b>
            </div>
            <div className="bl-slots">
                {Array.from({length: INV_SIZE}, (_, i) => (
                    <div key={i} className="bl-slot">
                        {inv[i] && <ItemGlyph item={inv[i]} size={26} />}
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
        g.fillStyle = "rgb(255 255 255 / 0.55)";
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
    const dot = (x: number, y: number, fill: string, label: string) => {
        g.fillStyle = fill;
        g.strokeStyle = "#000";
        g.lineWidth = 1.5;
        g.beginPath();
        g.arc(x * T + T / 2, y * T + T / 2, 6, 0, Math.PI * 2);
        g.fill();
        g.stroke();
        g.fillStyle = "#fff";
        g.fillText(label, x * T + T / 2, y * T - 2);
    };
    for (const o of s.others) dot(o.x, o.y, "#e8ebef", o.name);
    if (s.npc.hp > 0) dot(s.npc.x, s.npc.y, "#ff7b72", s.npc.name);
    if (s.combat && s.npc.hp > 0) {
        g.strokeStyle = "#ff7b72";
        g.lineWidth = 2;
        g.beginPath();
        g.arc(s.npc.x * T + T / 2, s.npc.y * T + T / 2, 10, 0, Math.PI * 2);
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

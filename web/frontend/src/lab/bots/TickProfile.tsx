import {useMemo, useState} from "react";
import {cpu, cpuText, spentIn, type TickUse} from "./game/cpu.ts";
import type {Compiled} from "./lang/ir.ts";
import {
    byFunction,
    byLine,
    flame,
    flatten,
    readProfile,
    timeline,
    totalOf,
    type Flame,
    type Frame,
    type Place,
    type Spend,
} from "./lang/profile.ts";

const VIEWS = ["Lines", "Functions", "Timeline", "Flame"] as const;
type View = (typeof VIEWS)[number];

/** Each spend's colour, the CPU strip's for its kind. */
const KIND: Record<Spend, string> = {script: "q-interpreter", game: "q-host", route: "q-plan"};
const SPEND: Record<Spend, string> = {script: "Script", game: "Game call", route: "New route"};

/** A frame's row, in px. */
const ROW = 17;

function Amount({units}: {units: number}) {
    const c = cpu(units);
    return (
        <>
            <td className="n">{c.value}</td>
            <td className="u">{c.unit}</td>
        </>
    );
}

/** A place as its file's name and its line, from 1. */
function where(program: Compiled | null, p: Place | null): string {
    if (!p) return "";
    const path = program?.files[p.file] ?? "?";
    return `${path.slice(path.lastIndexOf("/") + 1)}:${String(p.line + 1)}`;
}

/**
 * Where a tick looked at spent its CPU (lang/profile.ts), as a profiler shows a run: by line, its own, biggest first, and
 * by function; in time, each call, game call and new route where it ran in the tick; and as a flame graph, the stacks
 * merged, a frame clicked zoomed into. A row or a frame clicked goes to its line (`onGo`). ‹ and › look at the tick
 * before and after (`onLook`), as a click on its column in the CPU strip does.
 */
export function TickProfile({
    use,
    step,
    onLook,
    profile,
    program,
    onGo,
}: {
    use: TickUse;
    /** The ticks ‹ and › go to; null at the strip's ends. */
    step: {back: number | null; on: number | null};
    onLook: (tick: number) => void;
    /** The tick's profile; null when its script did not run in it. */
    profile: Uint8Array | null;
    program: Compiled | null;
    onGo: (p: Place) => void;
}) {
    const [view, setView] = useState<View>("Lines");
    const nodes = useMemo(() => (profile ? readProfile(profile) : []), [profile]);
    return (
        <div className="bl-prof" aria-label="Tick profile">
            <div className="bl-prof-head">
                <span className="bl-speed">
                    {VIEWS.map((v) => (
                        <button key={v} type="button" className={view === v ? "on" : ""} onClick={() => setView(v)}>
                            {v}
                        </button>
                    ))}
                </span>
                <span className="bl-prof-tick">
                    <span className="bl-speed">
                        <button
                            type="button"
                            aria-label="Previous tick"
                            disabled={step.back === null}
                            onClick={() => step.back !== null && onLook(step.back)}
                        >
                            ‹
                        </button>
                        <button
                            type="button"
                            aria-label="Next tick"
                            disabled={step.on === null}
                            onClick={() => step.on !== null && onLook(step.on)}
                        >
                            ›
                        </button>
                    </span>
                    <span className="bl-prof-total">
                        Tick {use.tick} · Spent {cpuText(spentIn(use))}
                    </span>
                </span>
            </div>
            <div className="bl-prof-body">
                {view === "Lines" && <Lines nodes={nodes} use={use} program={program} onGo={onGo} />}
                {view === "Functions" && <Functions nodes={nodes} program={program} onGo={onGo} />}
                {view === "Timeline" && (
                    <Frames
                        frames={timeline(nodes, program)}
                        from={0}
                        width={totalOf(nodes, use)}
                        program={program}
                        onPick={(f) => f.place && onGo(f.place)}
                    />
                )}
                {view === "Flame" && <FlameGraph nodes={nodes} program={program} onGo={onGo} />}
            </div>
        </div>
    );
}

type Nodes = ReturnType<typeof readProfile>;

function Lines({
    nodes,
    use,
    program,
    onGo,
}: {
    nodes: Nodes;
    use: TickUse;
    program: Compiled | null;
    onGo: (p: Place) => void;
}) {
    const rows = useMemo(() => byLine(nodes, program, use), [nodes, program, use]);
    return (
        <table className="bl-quota-nums bl-prof-rows lines">
            <thead>
                <tr>
                    <th scope="col" colSpan={2} className="num">
                        CPU
                    </th>
                    <th scope="col" className="num">
                        Runs
                    </th>
                    <th scope="col">Kind</th>
                    <th scope="col">Line</th>
                    <th scope="col">Code</th>
                </tr>
            </thead>
            <tbody>
                <tr className="total">
                    <Amount units={spentIn(use)} />
                    <td colSpan={4}>Spent</td>
                </tr>
                {rows.map((r, i) => (
                    <tr
                        key={`${r.spend}:${where(program, r.place)}:${r.name}:${String(i)}`}
                        className={r.place ? "go" : ""}
                        onClick={() => r.place && onGo(r.place)}
                    >
                        <Amount units={r.units} />
                        <td className="runs">{r.n === null ? "" : `×${String(r.n)}`}</td>
                        <td className="what">
                            <i className={KIND[r.spend]} />
                            {r.spend === "game" ? r.name : SPEND[r.spend]}
                        </td>
                        <td className="at">{r.place ? where(program, r.place) : "After onTick"}</td>
                        <td className="code">{r.code}</td>
                    </tr>
                ))}
            </tbody>
        </table>
    );
}

function Functions({nodes, program, onGo}: {nodes: Nodes; program: Compiled | null; onGo: (p: Place) => void}) {
    const rows = useMemo(() => byFunction(nodes, program), [nodes, program]);
    return (
        <table className="bl-quota-nums bl-prof-rows">
            <thead>
                <tr>
                    <th scope="col" colSpan={2} className="num">
                        Self
                    </th>
                    <th scope="col" colSpan={2} className="num">
                        Total
                    </th>
                    <th scope="col" className="num">
                        Calls
                    </th>
                    <th scope="col">Function</th>
                    <th scope="col">Line</th>
                </tr>
            </thead>
            <tbody>
                {rows.map((r) => (
                    <tr key={r.name} className={r.place ? "go" : ""} onClick={() => r.place && onGo(r.place)}>
                        <Amount units={r.self} />
                        <Amount units={r.total} />
                        <td className="runs">×{r.calls}</td>
                        <td className="what">{r.name}</td>
                        <td className="at">{where(program, r.place)}</td>
                    </tr>
                ))}
            </tbody>
        </table>
    );
}

/** Frames drawn on the tick's time, or a flame graph's width: `from` at the left, `width` units across. */
function Frames({
    frames,
    from,
    width,
    program,
    top = 0,
    onPick,
}: {
    frames: readonly Frame[];
    from: number;
    width: number;
    program: Compiled | null;
    /** The depth drawn in the top row. */
    top?: number;
    onPick: (f: Frame) => void;
}) {
    const [hover, setHover] = useState<Frame | null>(null);
    const depth = frames.reduce((d, f) => Math.max(d, f.depth - top), 0);
    const w = Math.max(1, width);
    return (
        <div className="bl-prof-frames">
            <div className="bl-prof-hover">
                {hover ? (
                    <>
                        <i className={KIND[hover.spend]} />
                        <b>{hover.label}</b> {where(program, hover.place)} · {cpuText(hover.total)}, self{" "}
                        {cpuText(hover.self)}
                        {hover.n > 1 && ` · ×${String(hover.n)}`}
                    </>
                ) : (
                    `${cpuText(from)} – ${cpuText(from + width)}`
                )}
            </div>
            <div className="bl-prof-plot" style={{height: (depth + 1) * ROW}} onMouseLeave={() => setHover(null)}>
                {frames.map((f, i) => (
                    <div
                        key={i}
                        className={`bl-prof-frame ${KIND[f.spend]}`}
                        style={{
                            left: `${String(((f.x - from) / w) * 100)}%`,
                            width: `${String((f.w / w) * 100)}%`,
                            top: (f.depth - top) * ROW,
                        }}
                        onMouseEnter={() => setHover(f)}
                        onClick={() => onPick(f)}
                    >
                        {f.label}
                    </div>
                ))}
            </div>
        </div>
    );
}

function FlameGraph({nodes, program, onGo}: {nodes: Nodes; program: Compiled | null; onGo: (p: Place) => void}) {
    const root = useMemo(() => flame(nodes, program), [nodes, program]);
    // The frame zoomed into, by its stack of keys; the whole when empty.
    const [zoom, setZoom] = useState<string[]>([]);
    const path: Flame[] = [];
    let at: Flame = root;
    for (const k of zoom) {
        const next = at.children.find((c) => c.key === k);
        if (!next) break;
        path.push(next);
        at = next;
    }
    const frames = at === root ? flatten(root) : [at, ...flatten(at)];
    return (
        <Frames
            frames={frames}
            from={at.x}
            width={at.total}
            program={program}
            top={at === root ? 0 : at.depth}
            onPick={(f) => {
                const flameFrame = f as Flame;
                if (flameFrame === at) setZoom(zoom.slice(0, -1));
                else {
                    const keys: string[] = [];
                    const find = (n: Flame, trail: string[]): boolean => {
                        if (n === flameFrame) {
                            keys.push(...trail);
                            return true;
                        }
                        return n.children.some((c) => find(c, [...trail, c.key]));
                    };
                    find(root, []);
                    setZoom(keys);
                }
                if (f.place) onGo(f.place);
            }}
        />
    );
}

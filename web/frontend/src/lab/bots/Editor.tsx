import {useState} from "react";
import {
    ACT_KINDS,
    ACT_LABEL,
    COND_KINDS,
    COND_LABEL,
    defaultAct,
    defaultArg,
    defaultCond,
    flowOf,
    get,
    isShipped,
    ITEMS,
    RESOURCES,
    rowId,
    SHIPPED,
    valText,
    wouldCycle,
    type Act,
    type Cond,
    type Flow,
    type FrameTrace,
    type ParamKind,
    type Place,
    type Program,
    type Row,
    type RowTrace,
    type Then,
    type Trace,
    type Val,
} from "./program.ts";
import {SPOTS} from "./sim.ts";
import {ItemGlyph} from "./ItemGlyph";

export type Pick = ((p: Place) => void) | null;

/** What the editor shows: a workflow, and the path of its running frame when it is on the active chain. */
export interface Opened {
    flow: string;
    path: string | null;
}

export interface Anim {
    /** Restarts the sweep each tick it changes; null for no sweep. */
    sweep: {key: number; step: number} | null;
    pulse: {key: string; delay: number};
}

interface Ctx {
    program: Program;
    flow: Flow;
    readOnly: boolean;
    setPick: (p: Pick) => void;
}

/** The active chain, main first, each a link to its rows, and what the deepest is doing. */
export function Breadcrumb({
    trace,
    opened,
    onOpen,
}: {
    trace: Trace | null;
    opened: Opened;
    onOpen: (o: Opened) => void;
}) {
    const chain = trace?.chain ?? [];
    const last = chain.at(-1);
    const fired = last?.fired != null ? last.rows[last.fired] : undefined;
    return (
        <nav className="bl-crumbs" aria-label="Running">
            {chain.map((f, i) => (
                <span key={f.path} className="bl-crumb">
                    {i > 0 && <span className="bl-sep">›</span>}
                    <button
                        type="button"
                        className={opened.path === f.path ? "on" : ""}
                        onClick={() => onOpen({flow: f.flow, path: f.path})}
                    >
                        {f.flow}
                    </button>
                </span>
            ))}
            {fired && (
                <span className="bl-doing">
                    {fired.waiting ? "waiting: " : ""}
                    {fired.why}
                    {fired.progress && ` · ${fired.progress.text}`}
                </span>
            )}
        </nav>
    );
}

/** The program's workflows, lists and places. */
export function Library(props: {
    program: Program;
    opened: Opened;
    onOpen: (o: Opened) => void;
    onChange: (p: Program) => void;
    setPick: (p: Pick) => void;
}) {
    const {program: p, onChange} = props;
    const used = (name: string) =>
        Object.values(p.flows).some((f) => f.rows.some((r) => "call" in r.then && r.then.call === name));
    return (
        <aside className="bl-lib">
            <h3>Workflows</h3>
            <ul>
                {[...Object.keys(p.flows), ...Object.keys(SHIPPED)].map((name) => (
                    <li key={name}>
                        <button
                            type="button"
                            className={`bl-libflow${props.opened.flow === name ? " on" : ""}${isShipped(name) ? " shipped" : ""}`}
                            onClick={() => props.onOpen({flow: name, path: name === p.main ? "" : null})}
                        >
                            {name}
                            {name === p.main && <span className="bl-tag">main</span>}
                        </button>
                        {!isShipped(name) && name !== p.main && !used(name) && (
                            <button
                                type="button"
                                className="bl-x"
                                aria-label={`Delete ${name}`}
                                onClick={() => {
                                    const flows = Object.fromEntries(
                                        Object.entries(p.flows).filter(([k]) => k !== name),
                                    );
                                    onChange({...p, flows});
                                }}
                            >
                                ×
                            </button>
                        )}
                    </li>
                ))}
            </ul>
            <NewName
                label="+ Workflow"
                taken={(n) => flowOf(p, n) != null}
                onAdd={(name) => {
                    onChange({...p, flows: {...p.flows, [name]: {name, params: [], rows: [], done: []}}});
                    props.onOpen({flow: name, path: null});
                }}
            />
            <h3>Lists</h3>
            <ul>
                {Object.entries(p.lists).map(([name, items]) => (
                    <li key={name} className="bl-list">
                        <span className="bl-libname">{name}</span>
                        <span className="bl-chips">
                            {items.map((it, i) => (
                                <button
                                    type="button"
                                    key={it}
                                    className="bl-chip"
                                    aria-label={`Remove ${it}`}
                                    onClick={() =>
                                        onChange({...p, lists: {...p.lists, [name]: items.filter((_, j) => j !== i)}})
                                    }
                                >
                                    <ItemGlyph item={it} size={20} />
                                </button>
                            ))}
                            <ItemPick
                                items={ITEMS.filter((i) => !items.includes(i))}
                                onPick={(it) => onChange({...p, lists: {...p.lists, [name]: [...items, it]}})}
                            />
                        </span>
                    </li>
                ))}
            </ul>
            <NewName
                label="+ List"
                taken={(n) => n in p.lists}
                onAdd={(name) => onChange({...p, lists: {...p.lists, [name]: []}})}
            />
            <h3>Places</h3>
            <ul>
                {Object.entries(p.places).map(([name, place]) => (
                    <li key={name} className="bl-place">
                        <span className="bl-libname">{name}</span>
                        <SpotPick
                            value={place}
                            setPick={props.setPick}
                            onChange={(v) => onChange({...p, places: {...p.places, [name]: v}})}
                        />
                    </li>
                ))}
            </ul>
            <NewName
                label="+ Place"
                taken={(n) => n in p.places}
                onAdd={(name) => onChange({...p, places: {...p.places, [name]: {spot: "Bank"}}})}
            />
        </aside>
    );
}

function NewName({label, taken, onAdd}: {label: string; taken: (n: string) => boolean; onAdd: (n: string) => void}) {
    const [name, setName] = useState<string | null>(null);
    if (name == null) {
        return (
            <button type="button" className="bl-then" onClick={() => setName("")}>
                {label}
            </button>
        );
    }
    const t = name.trim();
    return (
        <form
            className="bl-newname"
            onSubmit={(e) => {
                e.preventDefault();
                if (!t || taken(t)) return;
                onAdd(t);
                setName(null);
            }}
        >
            <input
                aria-label="Name"
                value={name}
                placeholder="Name"
                onChange={(e) => setName(e.target.value)}
                onBlur={() => !t && setName(null)}
            />
            {t && taken(t) && <span className="bl-warn">Taken</span>}
        </form>
    );
}

/** One workflow: its parameters, its rows with this tick's trace, and its "done when". */
export function FlowEditor(props: {
    program: Program;
    opened: Opened;
    frame: FrameTrace | null;
    anim: Anim;
    onChange: (p: Program) => void;
    onOpen: (o: Opened) => void;
    setPick: (p: Pick) => void;
}) {
    const {program, frame} = props;
    const flow = flowOf(program, props.opened.flow);
    if (!flow) return null;
    const readOnly = isShipped(flow.name);
    const ctx: Ctx = {program, flow, readOnly, setPick: props.setPick};
    const setFlow = (f: Flow) => props.onChange({...program, flows: {...program.flows, [f.name]: f}});
    const setRows = (rows: Row[]) => setFlow({...flow, rows});
    const checked = frame ? (frame.fired ?? frame.rows.length - 1) : -1;
    return (
        <fieldset className="bl-flow" disabled={readOnly}>
            <div className="bl-flowhead">
                <span className="bl-flowname">{flow.name}</span>
                {readOnly && <span className="bl-tag">shipped</span>}
                <Params flow={flow} onChange={setFlow} />
            </div>
            <ol className="bl-rows">
                {flow.rows.map((row, i) => (
                    <RowView
                        key={row.id}
                        ctx={ctx}
                        row={row}
                        n={i}
                        last={i === flow.rows.length - 1}
                        trace={frame?.rows[i] ?? null}
                        sweep={
                            props.anim.sweep && i <= checked
                                ? {key: props.anim.sweep.key, delay: props.anim.sweep.step * i}
                                : null
                        }
                        pulse={props.anim.pulse}
                        onOpen={() => {
                            if (!("call" in row.then)) return;
                            const path = props.opened.path == null ? null : `${props.opened.path}/${row.id}`;
                            props.onOpen({flow: row.then.call, path});
                        }}
                        onChange={(r) => setRows(flow.rows.map((x) => (x === row ? r : x)))}
                        onMove={(d) => {
                            const rows = [...flow.rows];
                            const j = i + d;
                            if (j < 0 || j >= rows.length) return;
                            [rows[i], rows[j]] = [rows[j], rows[i]];
                            setRows(rows);
                        }}
                        onDelete={() => setRows(flow.rows.filter((x) => x !== row))}
                    />
                ))}
            </ol>
            {!readOnly && (
                <button
                    type="button"
                    className="bl-add"
                    onClick={() =>
                        setRows([...flow.rows, {id: rowId(), when: {k: "invFull"}, then: {act: defaultAct("gather")}}])
                    }
                >
                    + Row
                </button>
            )}
            <div className="bl-done">
                <span className="bl-kw">Done when</span>
                {flow.done.length === 0 && <span className="bl-never">never</span>}
                {flow.done.map((c, i) => (
                    <span key={i} className={`bl-donec${frame?.done[i]?.holds ? " holds" : ""}`}>
                        {i > 0 && <span className="bl-kw">and</span>}
                        <CondEdit
                            ctx={ctx}
                            c={c}
                            onChange={(x) => setFlow({...flow, done: flow.done.map((y, j) => (j === i ? x : y))})}
                        />
                        {!readOnly && (
                            <button
                                type="button"
                                className="bl-x"
                                aria-label="Remove condition"
                                onClick={() => setFlow({...flow, done: flow.done.filter((_, j) => j !== i)})}
                            >
                                ×
                            </button>
                        )}
                    </span>
                ))}
                {!readOnly && (
                    <button
                        type="button"
                        className="bl-then"
                        onClick={() => setFlow({...flow, done: [...flow.done, defaultCond("hpAtLeast")]})}
                    >
                        + and
                    </button>
                )}
            </div>
            {frame && flow.done.length > 0 && (
                <div className="bl-why bl-donewhy">{frame.done.map((d) => d.text).join(" · ")}</div>
            )}
        </fieldset>
    );
}

function Params({flow, onChange}: {flow: Flow; onChange: (f: Flow) => void}) {
    const [adding, setAdding] = useState(false);
    const [name, setName] = useState("");
    const [kind, setKind] = useState<ParamKind>("list");
    return (
        <span className="bl-params">
            {flow.params.map((p) => (
                <span key={p.name} className="bl-param">
                    ({p.name}: {p.kind})
                </span>
            ))}
            {adding ? (
                <form
                    className="bl-newname"
                    onSubmit={(e) => {
                        e.preventDefault();
                        const t = name.trim();
                        if (!t || flow.params.some((p) => p.name === t)) return;
                        onChange({...flow, params: [...flow.params, {name: t, kind}]});
                        setAdding(false);
                        setName("");
                    }}
                >
                    <input
                        aria-label="Parameter"
                        value={name}
                        placeholder="Parameter"
                        onChange={(e) => setName(e.target.value)}
                    />
                    <select aria-label="Kind" value={kind} onChange={(e) => setKind(e.target.value as ParamKind)}>
                        <option value="list">list</option>
                        <option value="place">place</option>
                        <option value="number">number</option>
                    </select>
                    <button type="submit">Add</button>
                </form>
            ) : (
                <button type="button" className="bl-then" onClick={() => setAdding(true)}>
                    + Parameter
                </button>
            )}
        </span>
    );
}

function RowView(props: {
    ctx: Ctx;
    row: Row;
    n: number;
    last: boolean;
    trace: RowTrace | null;
    sweep: {key: number; delay: number} | null;
    pulse: {key: string; delay: number};
    onOpen: () => void;
    onChange: (r: Row) => void;
    onMove: (d: number) => void;
    onDelete: () => void;
}) {
    const {row, trace, ctx} = props;
    const fires = trace?.verdict === "fires";
    const cls = [
        "bl-row",
        fires ? "active" : "",
        trace?.verdict === "below" ? "below" : "",
        trace?.verdict === "cant" ? "cant" : "",
    ].join(" ");
    return (
        <li className={cls}>
            {props.sweep && (
                <span key={props.sweep.key} className="bl-sweep" style={{animationDelay: `${props.sweep.delay}ms`}} />
            )}
            <div className="bl-line">
                <span className="bl-n">{props.n + 1}</span>
                <CondEdit ctx={ctx} c={row.when} lead onChange={(when) => props.onChange({...row, when})} />
                <span className="bl-arrow">→</span>
                <span className={`bl-goal${fires ? " on" : ""}`}>
                    <ThenEdit ctx={ctx} t={row.then} onChange={(then) => props.onChange({...row, then})} />
                    {"call" in row.then && (
                        <a
                            className="bl-open"
                            href={`#${row.then.call}`}
                            onClick={(e) => {
                                e.preventDefault();
                                props.onOpen();
                            }}
                        >
                            Open
                        </a>
                    )}
                    {fires && trace.progress && <Progress p={trace.progress} />}
                    {fires && (
                        <span
                            key={props.pulse.key}
                            className="bl-pulse"
                            style={{animationDelay: `${props.pulse.delay}ms`}}
                        />
                    )}
                </span>
                {trace?.started && !trace.holds && trace.verdict === "fires" && <span className="bl-tag">running</span>}
                {trace?.verdict === "cant" && (
                    <span className="bl-warn">
                        <WarnIcon />
                        {capital(trace.why)}
                    </span>
                )}
                {!ctx.readOnly && (
                    <span className="bl-ctl">
                        <button
                            type="button"
                            aria-label="Move up"
                            disabled={props.n === 0}
                            onClick={() => props.onMove(-1)}
                        >
                            ↑
                        </button>
                        <button
                            type="button"
                            aria-label="Move down"
                            disabled={props.last}
                            onClick={() => props.onMove(1)}
                        >
                            ↓
                        </button>
                        <button type="button" aria-label="Delete row" onClick={props.onDelete}>
                            ×
                        </button>
                    </span>
                )}
            </div>
            <div className="bl-why">{trace ? whyText(trace) : " "}</div>
        </li>
    );
}

const capital = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

function WarnIcon() {
    return (
        <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M8 1.5 L15 14 H1 Z" fill="var(--ov-warn)" />
            <rect x="7.2" y="5.5" width="1.6" height="4.5" fill="#1b1405" />
            <rect x="7.2" y="11" width="1.6" height="1.6" fill="#1b1405" />
        </svg>
    );
}

function Progress({p}: {p: {frac?: number; text: string}}) {
    return (
        <span className="bl-progress">
            {p.frac != null && (
                <span className="bl-meter">
                    <i style={{width: `${Math.round(Math.min(1, p.frac) * 100)}%`}} />
                </span>
            )}
            {p.text}
        </span>
    );
}

function whyText(t: RowTrace): string {
    if (t.verdict === "fires") return `${t.cond} · ${t.waiting ? "waiting: " : ""}${t.why}`;
    if (t.verdict === "done") return `${t.cond} · done`;
    return t.cond;
}

function CondEdit({ctx, c, lead, onChange}: {ctx: Ctx; c: Cond; lead?: boolean; onChange: (c: Cond) => void}) {
    return (
        <span className="bl-cond">
            {lead && c.k !== "otherwise" && <span className="bl-kw">When</span>}
            {c.k !== "otherwise" && (
                <button
                    type="button"
                    className={`bl-not${c.not ? " on" : ""}`}
                    aria-pressed={c.not ?? false}
                    onClick={() => onChange({...c, not: !c.not})}
                >
                    not
                </button>
            )}
            <select
                aria-label="Condition"
                value={c.k}
                onChange={(e) => onChange({...defaultCond(e.target.value as Cond["k"]), not: c.not})}
            >
                {COND_KINDS.map((k) => (
                    <option key={k} value={k}>
                        {COND_LABEL[k]}
                    </option>
                ))}
            </select>
            {(c.k === "hpBelow" || c.k === "hpAtLeast") && (
                <Num value={c.pct} unit="%" label="Percent" onChange={(pct) => onChange({...c, pct})} />
            )}
            {c.k === "noProgress" && (
                <Num value={c.min} unit="min" label="Minutes" onChange={(min) => onChange({...c, min})} />
            )}
            {c.k === "inView" && <ResPick value={c.res} onChange={(res) => onChange({...c, res})} />}
            {c.k === "has" && (
                <>
                    <NumVal ctx={ctx} v={c.n} onChange={(n) => onChange({...c, n})} />
                    <ValPick ctx={ctx} kind="list" v={c.items} onChange={(items) => onChange({...c, items})} />
                </>
            )}
            {c.k === "outOf" && (
                <ValPick ctx={ctx} kind="list" v={c.items} onChange={(items) => onChange({...c, items})} />
            )}
            {c.k === "at" && (
                <ValPick ctx={ctx} kind="place" v={c.place} onChange={(place) => onChange({...c, place})} />
            )}
        </span>
    );
}

function Num(props: {value: number; unit: string; label: string; onChange: (n: number) => void}) {
    return (
        <span className="bl-num">
            <input
                aria-label={props.label}
                type="number"
                min={0}
                value={props.value}
                onChange={(e) => props.onChange(Math.max(0, Number(e.target.value)))}
            />
            {props.unit}
        </span>
    );
}

function NumVal({ctx, v, onChange}: {ctx: Ctx; v: Val; onChange: (v: Val) => void}) {
    if ("num" in v) return <Num value={v.num} unit="" label="Number" onChange={(num) => onChange({num})} />;
    return <ValPick ctx={ctx} kind="number" v={v} onChange={onChange} />;
}

/** The Then a row runs: one of the actions, or a workflow; workflows that would make a cycle are not offered. */
function ThenEdit({ctx, t, onChange}: {ctx: Ctx; t: Then; onChange: (t: Then) => void}) {
    const {program, flow} = ctx;
    const value = "call" in t ? `call:${t.call}` : t.act.k === "gather" ? `act:${verbOf(t.act.res)}` : `act:${t.act.k}`;
    const flows = [...Object.keys(program.flows), ...Object.keys(SHIPPED)].filter((f) => f !== program.main);
    const acts = ACT_KINDS.flatMap((k) => (k === "gather" ? ["Cut", "Mine"] : [k]));
    const hidden = "act" in t && !ACT_KINDS.includes(t.act.k);
    return (
        <>
            <select
                aria-label="Then"
                value={value}
                onChange={(e) => {
                    const [kind, name] = e.target.value.split(":") as [string, string];
                    if (kind === "call") {
                        const callee = flowOf(program, name);
                        const args = Object.fromEntries(
                            (callee?.params ?? []).map((p) => [p.name, defaultArg(p.kind)]),
                        );
                        onChange({call: name, args});
                    } else if (name === "Cut" || name === "Mine") {
                        onChange({act: {k: "gather", res: RESOURCES.find((r) => r.verb === name)?.name ?? "Willow"}});
                    } else {
                        onChange({act: defaultAct(name as Act["k"])});
                    }
                }}
            >
                <optgroup label="Do">
                    {hidden && "act" in t && <option value={value}>{ACT_LABEL[t.act.k]}</option>}
                    {acts.map((k) => (
                        <option key={k} value={`act:${k}`}>
                            {k === "Cut" || k === "Mine" ? k : ACT_LABEL[k as Act["k"]]}
                        </option>
                    ))}
                </optgroup>
                <optgroup label="Workflows">
                    {flows.map((f) => {
                        const cycle = wouldCycle(program, flow.name, f);
                        return (
                            <option key={f} value={`call:${f}`} disabled={cycle}>
                                {cycle ? `${f} (calls this one)` : f}
                            </option>
                        );
                    })}
                </optgroup>
            </select>
            {"act" in t && <ActArgs ctx={ctx} a={t.act} onChange={(act) => onChange({act})} />}
            {"call" in t &&
                (flowOf(program, t.call)?.params ?? []).map((p) => {
                    const v = t.args[p.name] ?? defaultArg(p.kind);
                    const set = (x: Val) => onChange({...t, args: {...t.args, [p.name]: x}});
                    return p.kind === "number" ? (
                        <NumVal key={p.name} ctx={ctx} v={v} onChange={set} />
                    ) : (
                        <ValPick key={p.name} ctx={ctx} kind={p.kind} v={v} onChange={set} />
                    );
                })}
        </>
    );
}

const verbOf = (res: string) => RESOURCES.find((r) => r.name === res)?.verb ?? "Cut";

function ActArgs({ctx, a, onChange}: {ctx: Ctx; a: Act; onChange: (a: Act) => void}) {
    switch (a.k) {
        case "gather":
            return <ResPick value={a.res} verb={verbOf(a.res)} onChange={(res) => onChange({...a, res})} />;
        case "eat":
        case "deposit":
            return <ValPick ctx={ctx} kind="list" v={a.items} onChange={(items) => onChange({...a, items})} />;
        case "withdraw":
            return (
                <>
                    <NumVal ctx={ctx} v={a.n} onChange={(n) => onChange({...a, n})} />
                    <ValPick ctx={ctx} kind="list" v={a.items} onChange={(items) => onChange({...a, items})} />
                </>
            );
        case "walk":
            return <ValPick ctx={ctx} kind="place" v={a.to} onChange={(to) => onChange({...a, to})} />;
        default:
            return null;
    }
}

function ResPick({value, verb, onChange}: {value: string; verb?: string; onChange: (r: string) => void}) {
    return (
        <select aria-label="Resource" value={value} onChange={(e) => onChange(e.target.value)}>
            {RESOURCES.filter((r) => !verb || r.verb === verb).map((r) => (
                <option key={r.name}>{r.name}</option>
            ))}
        </select>
    );
}

const valKey = (v: Val) => JSON.stringify(v);

/** A list, place or number slot: the program's named ones, this workflow's parameters of that kind, or a tile. */
function ValPick({ctx, kind, v, onChange}: {ctx: Ctx; kind: ParamKind; v: Val; onChange: (v: Val) => void}) {
    const {program, flow} = ctx;
    const named: Val[] =
        kind === "list"
            ? Object.keys(program.lists).map((list) => ({list}))
            : kind === "place"
              ? Object.keys(program.places).map((place) => ({place}))
              : [];
    const params: Val[] = flow.params.filter((p) => p.kind === kind).map((p) => ({param: p.name}));
    const options = [...named, ...params];
    if (!options.some((o) => valKey(o) === valKey(v))) options.push(v);
    const firstList = kind === "list" && "list" in v ? get(program.lists, v.list)?.[0] : undefined;
    return (
        <span className="bl-val">
            {firstList && <ItemGlyph item={firstList} size={18} />}
            <select
                aria-label={kind}
                value={valKey(v)}
                onChange={(e) => {
                    if (e.target.value === "pick")
                        ctx.setPick(() => (p: Place) => onChange("spot" in p ? {place: p.spot} : {tile: p}));
                    else onChange(JSON.parse(e.target.value) as Val);
                }}
            >
                {options.map((o) => (
                    <option key={valKey(o)} value={valKey(o)}>
                        {valText(o)}
                    </option>
                ))}
                {kind === "place" && <option value="pick">Pick on map…</option>}
            </select>
        </span>
    );
}

/** A named place's spot or tile. */
function SpotPick({
    value,
    onChange,
    setPick,
}: {
    value: Place;
    onChange: (p: Place) => void;
    setPick: (p: Pick) => void;
}) {
    const custom = !("spot" in value);
    return (
        <select
            aria-label="Place"
            value={custom ? "tile" : value.spot}
            onChange={(e) => {
                const v = e.target.value;
                if (v === "pick") setPick(() => onChange);
                else if (v !== "tile") onChange({spot: v});
            }}
        >
            {SPOTS.map((s) => (
                <option key={s.name}>{s.name}</option>
            ))}
            {custom && <option value="tile">{`(${value.x}, ${value.y})`}</option>}
            <option value="pick">Pick on map…</option>
        </select>
    );
}

function ItemPick({items, onPick}: {items: string[]; onPick: (i: string) => void}) {
    const [open, setOpen] = useState(false);
    return (
        <span className="bl-item">
            <button type="button" className="bl-then" aria-label="Add item" onClick={() => setOpen(!open)}>
                +
            </button>
            {open && (
                <>
                    <div className="bl-scrim" onClick={() => setOpen(false)} />
                    <div className="bl-items" role="listbox">
                        {items.map((i) => (
                            <button
                                type="button"
                                key={i}
                                role="option"
                                aria-selected={false}
                                aria-label={i}
                                onClick={() => {
                                    onPick(i);
                                    setOpen(false);
                                }}
                            >
                                <ItemGlyph item={i} size={28} />
                            </button>
                        ))}
                    </div>
                </>
            )}
        </span>
    );
}

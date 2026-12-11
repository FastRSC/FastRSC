import {useState, type ReactNode} from "react";
import {
    ACT_KINDS,
    ACT_LABEL,
    condOf,
    condText,
    condUses,
    defaultAct,
    defaultArg,
    flowOf,
    flowUses,
    get,
    isShipped,
    isShippedCond,
    ITEMS,
    listOf,
    PALETTE_ACTS,
    paletteLabel,
    PROPS,
    RESOURCES,
    rowId,
    SHIPPED,
    SHIPPED_CONDS,
    thenText,
    wouldCycle,
    type Act,
    type Flow,
    type FrameTrace,
    type ParamKind,
    type Program,
    type Row,
    type RowTrace,
    type Then,
    type Trace,
} from "./program.ts";
import {moveRow, nameCond, type Target} from "./edit.ts";
import {useDnd, useOver} from "./dnd.tsx";
import {CondView, Num, Pop, SpotPick, ValPick, type Ctx, type Pick} from "./Cond.tsx";
import {ItemGlyph} from "./ItemGlyph";
import {TICK_MS} from "./sim.ts";

export type {Pick};

/** What the editor shows: a workflow, and the path of its running frame when it is opened from the main one. */
export interface Opened {
    flow: string;
    path: string | null;
}

/** Past this depth an expanded workflow no longer indents further; a marker shows its depth instead. */
const INDENT_LEVELS = 3;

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

export interface View {
    program: Program;
    frames: Map<string, FrameTrace>;
    tick: number;
    expanded: Set<string>;
    toggle: (key: string) => void;
    onProgram: (p: Program) => void;
    onOpen: (o: Opened) => void;
    setPick: (p: Pick) => void;
    pulse: {key: string; delay: number};
}

/** The opened workflow, its called workflows expanded in place as deep as the user opens them. */
export function FlowEditor(
    props: Omit<View, "frames" | "expanded" | "toggle"> & {
        opened: Opened;
        trace: Trace | null;
        /** Draws the workflow another way (the flow chart), with the same view and expansions. */
        chart?: (view: View, name: string, path: string | null, edKey: string) => ReactNode;
    },
) {
    const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
    const frames = new Map((props.trace?.chain ?? []).map((f) => [f.path, f]));
    const toggle = (k: string) => {
        const n = new Set(expanded);
        if (n.has(k)) n.delete(k);
        else n.add(k);
        setExpanded(n);
    };
    const view: View = {...props, frames, expanded, toggle};
    const key = props.opened.path ?? `~${props.opened.flow}`;
    return (
        <div className={`bl-editor${props.chart ? " chart" : ""}`}>
            {props.chart ? (
                props.chart(view, props.opened.flow, props.opened.path, key)
            ) : (
                <FlowView view={view} name={props.opened.flow} path={props.opened.path} edKey={key} depth={0} />
            )}
        </div>
    );
}

function FlowView({
    view,
    name,
    path,
    edKey,
    depth,
}: {
    view: View;
    name: string;
    path: string | null;
    edKey: string;
    depth: number;
}) {
    const {program} = view;
    const flow = flowOf(program, name);
    const {drag} = useDnd();
    if (!flow) return null;
    const readOnly = isShipped(flow.name);
    const frame = path != null ? (view.frames.get(path) ?? null) : null;
    const ctx: Ctx = {program, params: flow.params, readOnly, onProgram: view.onProgram, setPick: view.setPick};
    const setFlow = (f: Flow) => view.onProgram({...program, flows: {...program.flows, [f.name]: f}});
    const setRows = (rows: Row[]) => setFlow({...flow, rows});
    const over = drag?.over && "at" in drag.over && drag.over.flow === flow.name ? drag.over : null;
    const gap = (i: number) =>
        over && !readOnly
            ? over.at === i
                ? " gap-before"
                : over.at === flow.rows.length && i === flow.rows.length - 1
                  ? " gap-after"
                  : ""
            : "";
    const uses = flowUses(program, flow.name);
    return (
        <section className={`bl-flow${depth ? " nested" : ""}`}>
            <div className="bl-flowhead">
                <span className="bl-flowname">{flow.name}</span>
                {depth === 0 && !readOnly && <Params flow={flow} onChange={setFlow} />}
                {(depth > 0 || readOnly) &&
                    flow.params.map((p) => (
                        <span key={p.name} className="bl-param">
                            {p.name}
                        </span>
                    ))}
                <span className="bl-uses">
                    {readOnly ? "shipped · " : ""}
                    {flow.name === program.main ? "main" : `used in ${uses} ${uses === 1 ? "place" : "places"}`}
                </span>
            </div>
            <ol
                className={`bl-rows${over && !readOnly ? (drag?.result ? " drop-ok" : " drop-no") : ""}`}
                data-drop-list={readOnly ? undefined : flow.name}
                data-lane
            >
                {flow.rows.map((row, i) => (
                    <RowCard
                        key={row.id}
                        view={view}
                        ctx={ctx}
                        flow={flow}
                        row={row}
                        n={i}
                        path={path}
                        edKey={`${edKey}/${row.id}`}
                        depth={depth}
                        gap={gap(i)}
                        trace={frame?.rows.find((r) => r.id === row.id) ?? null}
                        onChange={(r) => setRows(flow.rows.map((x) => (x === row ? r : x)))}
                        onMove={(to) => setRows(moveRow(flow.rows, i, to))}
                        onDelete={() => setRows(flow.rows.filter((x) => x !== row))}
                    />
                ))}
                {flow.rows.length === 0 && <li className={`bl-empty${gap(0) ? " gap-before" : ""}`}>No rows</li>}
            </ol>
            {!readOnly && (
                <button
                    type="button"
                    className="bl-add"
                    onClick={() =>
                        setRows([...flow.rows, {id: rowId(), when: {items: []}, then: {act: defaultAct("stop")}}])
                    }
                >
                    + Row
                </button>
            )}
            <div className="bl-done">
                <CondView
                    ctx={ctx}
                    c={flow.done}
                    trace={frame?.done ?? null}
                    lead="Done when"
                    drop={{flow: flow.name, slot: "done"}}
                    onChange={(done) => setFlow({...flow, done})}
                />
            </div>
        </section>
    );
}

export function Params({flow, onChange}: {flow: Flow; onChange: (f: Flow) => void}) {
    const [adding, setAdding] = useState(false);
    const [name, setName] = useState("");
    const [kind, setKind] = useState<ParamKind>("list");
    return (
        <span className="bl-params">
            {flow.params.map((p) => (
                <span key={p.name} className="bl-param">
                    {p.name}
                    <i>{p.kind}</i>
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
                        <option value="flag">yes / no</option>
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

function RowCard(props: {
    view: View;
    ctx: Ctx;
    flow: Flow;
    row: Row;
    n: number;
    path: string | null;
    edKey: string;
    depth: number;
    gap: string;
    trace: RowTrace | null;
    onChange: (r: Row) => void;
    onMove: (to: number) => void;
    onDelete: () => void;
}) {
    const {view, ctx, row, trace, flow} = props;
    const fires = trace?.verdict === "fires";
    const call = "call" in row.then ? row.then : null;
    const open = call != null && view.expanded.has(props.edKey);
    const node = props.path != null ? `${props.path}|${row.id}` : undefined;
    const cls = [
        "bl-row",
        fires ? (trace.waiting ? "active waiting" : "active") : "",
        trace?.verdict === "below" ? "below" : "",
        trace?.verdict === "no" ? "no" : "",
        trace?.verdict === "cant" ? "cant" : "",
        trace?.verdict === "done" ? "done" : "",
        props.gap,
    ].join(" ");
    const callee = call ? flowOf(view.program, call.call) : null;
    const memo = trace?.memo;
    return (
        <li className={cls} data-row>
            {trace && (
                <span
                    className={`bl-node ${trace.verdict}${trace.waiting ? " waiting" : ""}`}
                    data-node={node}
                    aria-hidden="true"
                >
                    {trace.verdict === "no" ? "✗" : ""}
                </span>
            )}
            <div className="bl-rowline">
                {!ctx.readOnly && <RowHandle flow={flow} row={row} n={props.n} onMove={props.onMove} />}
                <span className="bl-n">{props.n + 1}</span>
                <span className="bl-whenbox">
                    <CondView
                        ctx={ctx}
                        c={row.when}
                        trace={trace?.when ?? null}
                        lead="When"
                        drop={{flow: flow.name, row: row.id, slot: "when"}}
                        onChange={(when) => props.onChange({...row, when})}
                        onName={(name) => {
                            const p = nameCond(view.program, flow.name, row.id, name);
                            if (p) view.onProgram(p);
                        }}
                    />
                </span>
                <span className="bl-arrow">→</span>
                <ThenView
                    ctx={ctx}
                    flow={flow}
                    t={row.then}
                    drop={{flow: flow.name, row: row.id, slot: "then"}}
                    on={fires}
                    open={open}
                    onToggle={() => view.toggle(props.edKey)}
                    onOpen={
                        call
                            ? () =>
                                  view.onOpen({
                                      flow: call.call,
                                      path: props.path != null ? `${props.path}/${row.id}` : null,
                                  })
                            : undefined
                    }
                    onChange={(then) => props.onChange({...row, then})}
                />
                {fires && trace.progress && <Progress p={trace.progress} />}
                {fires && (
                    <span key={view.pulse.key} className="bl-pulse" style={{animationDelay: `${view.pulse.delay}ms`}} />
                )}
                {fires && callee && callee.done.items.length > 0 && (
                    <span className="bl-until">until {condText(callee.done, call?.args)}</span>
                )}
                {trace?.verdict === "cant" && (
                    <span className="bl-warn">
                        <WarnIcon />
                        {capital(trace.why)}
                    </span>
                )}
                {memo && <Memo memo={memo} tick={view.tick} />}
                {!ctx.readOnly && (
                    <button type="button" className="bl-x bl-del" aria-label="Delete row" onClick={props.onDelete}>
                        ×
                    </button>
                )}
            </div>
            {fires && <div className="bl-why">{trace.waiting ? `Waiting: ${trace.why}` : capital(trace.why)}</div>}
            {call && open && (
                <div className={`bl-nest${props.depth + 1 >= INDENT_LEVELS ? " flat" : ""}`}>
                    {props.depth + 1 >= INDENT_LEVELS && <span className="bl-depth">{props.depth + 2}</span>}
                    <FlowView
                        view={view}
                        name={call.call}
                        path={props.path != null ? `${props.path}/${row.id}` : null}
                        edKey={props.edKey}
                        depth={props.depth + 1}
                    />
                </div>
            )}
        </li>
    );
}

/** A row's grip: drag it to move the row, or use the arrow keys. */
export function RowHandle({flow, row, n, onMove}: {flow: Flow; row: Row; n: number; onMove: (to: number) => void}) {
    const {begin} = useDnd();
    return (
        <button
            type="button"
            className="bl-handle"
            aria-label={`Row ${n + 1}: drag or use the arrow keys to move`}
            onPointerDown={(e) => begin(e, {row: {flow: flow.name, id: row.id}}, `${n + 1}. ${condText(row.when)}`)}
            onKeyDown={(e) => {
                if (e.key === "ArrowUp" && n > 0) onMove(n - 1);
                else if (e.key === "ArrowDown" && n < flow.rows.length - 1) onMove(n + 2);
                else return;
                e.preventDefault();
            }}
        >
            <svg width="10" height="14" viewBox="0 0 10 14" aria-hidden="true">
                {[2, 7, 12].map((y) => (
                    <g key={y}>
                        <circle cx="2.5" cy={y} r="1.3" />
                        <circle cx="7.5" cy={y} r="1.3" />
                    </g>
                ))}
            </svg>
        </button>
    );
}

/** A remembered failure, with how long ago it was and the time left before it is forgotten. */
export function Memo({memo, tick}: {memo: {why: string; at: number; until: number}; tick: number}) {
    const ago = Math.round(((tick - memo.at) * TICK_MS) / 1000);
    const left = Math.max(0, Math.round(((memo.until - tick) * TICK_MS) / 1000));
    const frac = Math.max(0, (memo.until - tick) / (memo.until - memo.at));
    return (
        <span className="bl-warn bl-memo">
            <WarnIcon />
            {memo.why}, {ago} s ago
            <span className="bl-meter warn">
                <i style={{width: `${Math.round(frac * 100)}%`}} />
            </span>
            {left} s
        </span>
    );
}

export const capital = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

export function WarnIcon() {
    return (
        <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M8 1.5 L15 14 H1 Z" fill="var(--ov-warn)" />
            <rect x="7.2" y="5.5" width="1.6" height="4.5" fill="var(--ov-on-accent)" />
            <rect x="7.2" y="11" width="1.6" height="1.6" fill="var(--ov-on-accent)" />
        </svg>
    );
}

export function Progress({p}: {p: {frac?: number; text: string}}) {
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

/** The glyph of what a Then is about: its list's first item. */
function thenGlyph(p: Program, t: Then): string | null {
    const vals = "call" in t ? Object.values(t.args) : "items" in t.act ? [t.act.items] : [];
    for (const v of vals) {
        const first = listOf(p, v, {})?.[0];
        if (first && ITEMS.includes(first)) return first;
    }
    const a = "act" in t ? t.act : null;
    if (a?.k === "gather") return RESOURCES.find((r) => r.name === a.res)?.loot ?? null;
    return null;
}

export function ThenView(props: {
    ctx: Ctx;
    flow: Flow;
    t: Then;
    drop: Target;
    on: boolean;
    open: boolean;
    onToggle: () => void;
    onOpen?: () => void;
    onChange: (t: Then) => void;
}) {
    const {ctx, t} = props;
    const [editing, setEditing] = useState(false);
    const over = useOver(props.drop);
    const glyph = thenGlyph(ctx.program, t);
    const call = "call" in t;
    return (
        <span className={`bl-thenbox${over ? ` over-${over}` : ""}`} data-drop={JSON.stringify(props.drop)}>
            <span className="bl-anchor">
                {/* A workflow's chip opens it in place; an action's chip, and a workflow's Change, edit the Then. */}
                <button
                    type="button"
                    className={`bl-chip then${call ? " call" : ""}${props.on ? " on" : ""}`}
                    aria-expanded={call ? props.open : undefined}
                    onClick={() => {
                        if (call) props.onToggle();
                        else if (!ctx.readOnly) setEditing(true);
                    }}
                >
                    {call && <span className="bl-caret">{props.open ? "▾" : "▸"}</span>}
                    {glyph && <ItemGlyph item={glyph} size={18} />}
                    {thenText(t)}
                </button>
                {call && !ctx.readOnly && (
                    <button type="button" className="bl-change" onClick={() => setEditing(true)}>
                        Change
                    </button>
                )}
                <Pop open={editing && !ctx.readOnly} onClose={() => setEditing(false)}>
                    <ThenEdit ctx={ctx} flow={props.flow} t={t} onChange={props.onChange} />
                    <div className="bl-popfoot">
                        <button type="button" className="bl-primary" onClick={() => setEditing(false)}>
                            Done
                        </button>
                    </div>
                </Pop>
            </span>
            {props.onOpen && (
                <a
                    className="bl-open"
                    href={`#${"call" in t ? t.call : ""}`}
                    onClick={(e) => {
                        e.preventDefault();
                        props.onOpen?.();
                    }}
                >
                    Open
                </a>
            )}
        </span>
    );
}

const verbOf = (res: string) => RESOURCES.find((r) => r.name === res)?.verb ?? "Cut";

/** The Then a row runs: one of the actions, or a workflow; workflows that would make a cycle are not offered. */
function ThenEdit({ctx, flow, t, onChange}: {ctx: Ctx; flow: Flow; t: Then; onChange: (t: Then) => void}) {
    const {program} = ctx;
    const value = "call" in t ? `call:${t.call}` : t.act.k === "gather" ? `act:${verbOf(t.act.res)}` : `act:${t.act.k}`;
    const flows = [...Object.keys(program.flows), ...Object.keys(SHIPPED)].filter((f) => f !== program.main);
    const hidden = "act" in t && !ACT_KINDS.includes(t.act.k);
    return (
        <div className="bl-clauseedit">
            <span className="bl-fields">
                <select
                    aria-label="Then"
                    value={value}
                    onChange={(e) => {
                        const [kind, name] = e.target.value.split(":") as [string, string];
                        if (kind === "call") {
                            const callee = flowOf(program, name);
                            onChange({
                                call: name,
                                args: Object.fromEntries(
                                    (callee?.params ?? []).map((p) => [p.name, defaultArg(p.kind)]),
                                ),
                            });
                        } else {
                            onChange({
                                act:
                                    name === "Cut" || name === "Mine"
                                        ? {k: "gather", res: RESOURCES.find((r) => r.verb === name)?.name ?? "Willow"}
                                        : defaultAct(name as Act["k"]),
                            });
                        }
                    }}
                >
                    <optgroup label="Do">
                        {hidden && "act" in t && <option value={value}>{ACT_LABEL[t.act.k]}</option>}
                        {PALETTE_ACTS.map((k) => (
                            <option key={k} value={`act:${k}`}>
                                {paletteLabel(k)}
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
                    (flowOf(program, t.call)?.params ?? []).map((p) => (
                        <label key={p.name} className="bl-arg">
                            <span className="bl-kw">{p.name}</span>
                            <ValPick
                                ctx={ctx}
                                kind={p.kind}
                                v={get(t.args, p.name) ?? defaultArg(p.kind)}
                                onChange={(x) => onChange({...t, args: {...t.args, [p.name]: x}})}
                            />
                        </label>
                    ))}
            </span>
        </div>
    );
}

function ActArgs({ctx, a, onChange}: {ctx: Ctx; a: Act; onChange: (a: Act) => void}) {
    switch (a.k) {
        case "gather":
            return (
                <select aria-label="Resource" value={a.res} onChange={(e) => onChange({...a, res: e.target.value})}>
                    {RESOURCES.filter((r) => r.verb === verbOf(a.res)).map((r) => (
                        <option key={r.name}>{r.name}</option>
                    ))}
                </select>
            );
        case "eat":
        case "deposit":
        case "equip":
            return <ValPick ctx={ctx} kind="list" v={a.items} onChange={(items) => onChange({...a, items})} />;
        case "withdraw":
        case "buy":
            return (
                <>
                    <ValPick ctx={ctx} kind="number" v={a.n} onChange={(n) => onChange({...a, n})} />
                    <ValPick ctx={ctx} kind="list" v={a.items} onChange={(items) => onChange({...a, items})} />
                </>
            );
        case "walk":
            return <ValPick ctx={ctx} kind="place" v={a.to} onChange={(to) => onChange({...a, to})} />;
        case "kill":
            return (
                <select aria-label="NPC" value={a.npc} onChange={(e) => onChange({...a, npc: e.target.value})}>
                    <option>Goblin</option>
                    <option>Mugger</option>
                </select>
            );
        case "take":
            return (
                <select aria-label="Item" value={a.item} onChange={(e) => onChange({...a, item: e.target.value})}>
                    <option>Coins</option>
                </select>
            );
        case "set":
        case "add": {
            const o = a.k === "set" ? a.to : a.by;
            const num = "val" in o.t && "num" in o.t.val ? o.t.val.num : 0;
            const setNum = (n: number) =>
                a.k === "set" ? onChange({...a, to: {t: {val: {num: n}}}}) : onChange({...a, by: {t: {val: {num: n}}}});
            return (
                <>
                    {a.k === "add" && <Num value={num} label="Amount" onChange={setNum} />}
                    {a.k === "add" && <span className="bl-kw">to</span>}
                    <select
                        aria-label="Variable"
                        value={a.name}
                        onChange={(e) => onChange({...a, name: e.target.value})}
                    >
                        <option value="">(variable)</option>
                        {ctx.program.vars.map((v) => (
                            <option key={v}>{v}</option>
                        ))}
                    </select>
                    {a.k === "set" && <span className="bl-kw">to</span>}
                    {a.k === "set" && <Num value={num} label="Value" onChange={setNum} />}
                </>
            );
        }
        default:
            return null;
    }
}

// The library.

/** The program's workflows, conditions, actions, facts, lists, places and variables, to open and to drag. */
export function Library(props: {
    program: Program;
    opened: Opened;
    onOpen: (o: Opened) => void;
    onChange: (p: Program) => void;
    setPick: (p: Pick) => void;
}) {
    const {program: p, onChange} = props;
    const {begin} = useDnd();
    const conds = [...Object.keys(p.conds), ...Object.keys(SHIPPED_CONDS).filter((k) => !Object.hasOwn(p.conds, k))];
    return (
        <aside className="bl-lib">
            <h3>Workflows</h3>
            <ul>
                {[...Object.keys(p.flows), ...Object.keys(SHIPPED)].map((name) => (
                    <li key={name}>
                        <button
                            type="button"
                            className={`bl-libitem flow${props.opened.flow === name ? " on" : ""}${isShipped(name) ? " shipped" : ""}`}
                            onPointerDown={(e) => name !== p.main && begin(e, {flow: name}, name)}
                            onClick={() => props.onOpen({flow: name, path: name === p.main ? "" : null})}
                        >
                            {name}
                            {name === p.main ? (
                                <span className="bl-tag">main</span>
                            ) : (
                                <span className="bl-count">{flowUses(p, name)}</span>
                            )}
                        </button>
                        {!isShipped(name) && name !== p.main && flowUses(p, name) === 0 && (
                            <button
                                type="button"
                                className="bl-x"
                                aria-label={`Delete ${name}`}
                                onClick={() =>
                                    onChange({
                                        ...p,
                                        flows: Object.fromEntries(Object.entries(p.flows).filter(([k]) => k !== name)),
                                    })
                                }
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
                    onChange({...p, flows: {...p.flows, [name]: {name, params: [], rows: [], done: {items: []}}}});
                    props.onOpen({flow: name, path: null});
                }}
            />
            <h3>Conditions</h3>
            <ul className="bl-palette">
                {conds.map((name) => (
                    <li key={name}>
                        <span
                            className={`bl-libitem cond${isShippedCond(name) ? " shipped" : ""}`}
                            onPointerDown={(e) => begin(e, {cond: name}, name)}
                        >
                            {name}
                            <span className="bl-count">{condUses(p, name)}</span>
                        </span>
                        <span className="bl-libsub">{condText(condOf(p, name) ?? {items: []})}</span>
                    </li>
                ))}
            </ul>
            <h3>Facts</h3>
            <div className="bl-chips">
                {PROPS.map((x) => (
                    <span key={x.p} className="bl-libitem fact" onPointerDown={(e) => begin(e, {prop: x.p}, x.label)}>
                        {x.label}
                    </span>
                ))}
            </div>
            <h3>Actions</h3>
            <div className="bl-chips">
                {PALETTE_ACTS.map((k) => (
                    <span key={k} className="bl-libitem act" onPointerDown={(e) => begin(e, {act: k}, paletteLabel(k))}>
                        {paletteLabel(k)}
                    </span>
                ))}
            </div>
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
                                    className="bl-glyph"
                                    aria-label={`Remove ${it}`}
                                    onClick={() =>
                                        onChange({...p, lists: {...p.lists, [name]: items.filter((_, j) => j !== i)}})
                                    }
                                >
                                    <ItemGlyph item={it} size={18} />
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
                    <li key={name} className="bl-list">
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
            <h3>Variables</h3>
            <div className="bl-chips">
                {p.vars.map((v) => (
                    <span key={v} className="bl-libitem var">
                        {v}
                    </span>
                ))}
            </div>
            <NewName
                label="+ Variable"
                taken={(n) => p.vars.includes(n)}
                onAdd={(name) => onChange({...p, vars: [...p.vars, name]})}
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

function ItemPick({items, onPick}: {items: string[]; onPick: (i: string) => void}) {
    const [open, setOpen] = useState(false);
    return (
        <span className="bl-anchor">
            <button type="button" className="bl-plus" aria-label="Add item" onClick={() => setOpen(!open)}>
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
                                <ItemGlyph item={i} size={26} />
                            </button>
                        ))}
                    </div>
                </>
            )}
        </span>
    );
}

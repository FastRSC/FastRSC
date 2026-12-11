// A workflow as a flow chart: the same program, drawn as a spine of conditions top to bottom, one per row. A
// condition's "yes" edge goes right to its row's Then; its "no" edge goes down to the next condition, and the last
// one's to "nothing to do". A workflow's node opens its sub-chart in place, under it, starting with its Done when.
// Everything the list edits, the chart edits: rows move by their grip, the library drops onto nodes and edges (a "no"
// edge takes a new row), clauses open on a click.

import {Fragment, type CSSProperties} from "react";
import {
    condText,
    defaultAct,
    flowOf,
    flowUses,
    isShipped,
    rowId,
    type Flow,
    type Row,
    type RowTrace,
} from "./program.ts";
import {moveRow, nameCond, type Target} from "./edit.ts";
import {useDnd} from "./dnd.tsx";
import {CondView, type Ctx} from "./Cond.tsx";
import {capital, Memo, Params, Progress, RowHandle, ThenView, WarnIcon, type View} from "./Editor";

/** A spine's column, by depth: a sub-chart sits right of its parent's spine, so it has less room. */
const COND_W = [300, 230, 180, 160];

/** Past this depth a sub-chart no longer narrows further; a marker shows its depth instead. */
const DEPTH_MARK = 3;

export function ChartFlow({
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
    const over = !readOnly && drag?.over && "at" in drag.over && drag.over.flow === flow.name ? drag.over : null;
    const hot = (at: number) => (over?.at === at ? (drag?.result ? " over-ok" : " over-no") : "");
    const edge = (at: number): Target | undefined => (readOnly ? undefined : {flow: flow.name, at});
    const uses = flowUses(program, flow.name);
    const hasDone = flow.done.items.length > 0;
    const done = frame?.done;
    const style = {"--cw": `${COND_W[Math.min(depth, COND_W.length - 1)]}px`} as CSSProperties;
    return (
        <section className={`bl-chart${depth ? " nested" : ""}`} style={style}>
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
            <div className="bl-spine" data-drop-list={readOnly ? undefined : flow.name}>
                <div className="bl-cstart">
                    <span data-cstart={path ?? undefined} />
                </div>
                {hasDone && (
                    <>
                        <Edge label="" />
                        <div className={`bl-crung donerow${done ? (done.holds ? " fires" : " no") : ""}`}>
                            <div className="bl-cnode done" data-cdone={path ?? undefined}>
                                <CondView
                                    ctx={ctx}
                                    c={flow.done}
                                    trace={done ?? null}
                                    lead="Done when"
                                    drop={{flow: flow.name, slot: "done"}}
                                    onChange={(d) => setFlow({...flow, done: d})}
                                />
                            </div>
                            <div className="bl-cyes">
                                <span className="bl-clabel">yes</span>
                            </div>
                            <div className="bl-cterm">Done</div>
                        </div>
                    </>
                )}
                {flow.rows.map((row, i) => (
                    <Fragment key={row.id}>
                        <Edge label={i > 0 || hasDone ? "no" : ""} drop={edge(i)} hot={hot(i)} />
                        <Rung
                            view={view}
                            ctx={ctx}
                            flow={flow}
                            row={row}
                            n={i}
                            path={path}
                            edKey={`${edKey}/${row.id}`}
                            depth={depth}
                            trace={frame?.rows.find((r) => r.id === row.id) ?? null}
                            onChange={(r) => setRows(flow.rows.map((x) => (x === row ? r : x)))}
                            onMove={(to) => setRows(moveRow(flow.rows, i, to))}
                            onDelete={() => setRows(flow.rows.filter((x) => x !== row))}
                        />
                    </Fragment>
                ))}
                <Edge
                    label={flow.rows.length > 0 || hasDone ? "no" : ""}
                    drop={edge(flow.rows.length)}
                    hot={hot(flow.rows.length)}
                />
                <div className="bl-cend">
                    <span data-cend={path ?? undefined}>Nothing to do</span>
                </div>
            </div>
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
        </section>
    );
}

/** A spine edge: a "no" between two conditions, or the way in. A row dropped on it goes in there. */
function Edge({label, drop, hot = ""}: {label: string; drop?: Target; hot?: string}) {
    return (
        <div className={`bl-cedge${drop ? " drop" : ""}${hot}`} data-drop={drop && JSON.stringify(drop)}>
            {label && <span className="bl-clabel">{label}</span>}
        </div>
    );
}

function Rung(props: {
    view: View;
    ctx: Ctx;
    flow: Flow;
    row: Row;
    n: number;
    path: string | null;
    edKey: string;
    depth: number;
    trace: RowTrace | null;
    onChange: (r: Row) => void;
    onMove: (to: number) => void;
    onDelete: () => void;
}) {
    const {view, ctx, row, trace, flow} = props;
    const fires = trace?.verdict === "fires";
    const call = "call" in row.then ? row.then : null;
    const open = call != null && view.expanded.has(props.edKey);
    const key = props.path != null ? `${props.path}|${row.id}` : undefined;
    const sub = props.path != null ? `${props.path}/${row.id}` : null;
    const callee = call ? flowOf(view.program, call.call) : null;
    const memo = trace?.memo;
    const state = trace ? ` ${trace.verdict}${trace.waiting ? " waiting" : ""}` : "";
    return (
        <div className={`bl-crung${state}`} data-row>
            <div className="bl-cnode" data-cnode={key}>
                {!ctx.readOnly && <RowHandle flow={flow} row={row} n={props.n} onMove={props.onMove} />}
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
                {!ctx.readOnly && (
                    <button type="button" className="bl-x bl-del" aria-label="Delete row" onClick={props.onDelete}>
                        ×
                    </button>
                )}
            </div>
            <div className="bl-cyes">
                <span className="bl-clabel">yes</span>
            </div>
            <div className="bl-tnode" data-tnode={key}>
                <ThenView
                    ctx={ctx}
                    flow={flow}
                    t={row.then}
                    drop={{flow: flow.name, row: row.id, slot: "then"}}
                    on={fires}
                    open={open}
                    onToggle={() => view.toggle(props.edKey)}
                    onOpen={call ? () => view.onOpen({flow: call.call, path: sub}) : undefined}
                    onChange={(then) => props.onChange({...row, then})}
                />
                {fires && (trace.progress != null || (callee != null && callee.done.items.length > 0)) && (
                    <div className="bl-tmeta">
                        {trace.progress && <Progress p={trace.progress} />}
                        {callee && callee.done.items.length > 0 && (
                            <span className="bl-until">until {condText(callee.done, call?.args)}</span>
                        )}
                    </div>
                )}
                {fires && <div className="bl-why">{trace.waiting ? `Waiting: ${trace.why}` : capital(trace.why)}</div>}
                {trace?.verdict === "cant" && (
                    <div className="bl-warn">
                        <WarnIcon />
                        {capital(trace.why)}
                    </div>
                )}
                {memo && <Memo memo={memo} tick={view.tick} />}
            </div>
            {call && open && (
                <div className="bl-cnest">
                    {props.depth + 1 >= DEPTH_MARK && <span className="bl-depth">{props.depth + 2}</span>}
                    <ChartFlow view={view} name={call.call} path={sub} edKey={props.edKey} depth={props.depth + 1} />
                </div>
            )}
        </div>
    );
}

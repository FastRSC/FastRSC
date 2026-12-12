import {Fragment} from "react";
import {fnKey, LIBRARY_MODULE} from "./lang/names.ts";
import type {Call, Compiled, Fn} from "./lang/ir.ts";
import {doingText, type Mark, type TickResult} from "./lang/run.ts";
import {flowOf, words, type Cond, type Item, type Row} from "./lang/view.ts";

/** What the tick did in one function: each `if` held or not, each step's latest mark, the calls its commands came from. */
interface Trace {
    ifs: Map<number, boolean>;
    steps: Map<number, Mark>;
    acting: Set<number>;
    doing: string;
}

function traceOf(run: TickResult | null, fn: Fn): Trace | null {
    if (!run) return null;
    const ifs = new Map<number, boolean>();
    const steps = new Map<number, Mark>();
    for (const m of run.marks) {
        if (m.lib !== fn.library) continue;
        if (m.k === "if") ifs.set(m.at, m.holds);
        else if (m.k === "step") steps.set(m.at, m);
    }
    const acting = new Set(run.chain.filter((c) => c.lib === fn.library).map((c) => c.at));
    return {ifs, steps, acting, doing: doingText(run)};
}

/** A script's function as a chart: its rows, each a condition and what it returns, with the latest tick on them. */
export function ScriptChart(props: {
    program: Compiled;
    library: Compiled;
    opened: string;
    onOpen: (fn: string) => void;
    run: TickResult | null;
}) {
    const {program, library} = props;
    const inLib = props.opened.startsWith(`${LIBRARY_MODULE}/`);
    const name = inLib ? props.opened.slice(LIBRARY_MODULE.length + 1) : props.opened;
    const fns = inLib ? library.fns : program.fns;
    const fn = Object.hasOwn(fns, name) ? fns[name] : program.fns.onTick;
    const flow = flowOf(fn, fn.library ? library.source : program.source);
    const trace = traceOf(props.run, fn);
    // A called function's key: imported, or of the module this function is in.
    const workflow = (c: Call) => (c.k === "cmd" ? null : fnKey(c.fn, c.imported || fn.library));
    const ctx: Ctx = {trace, open: props.onOpen, workflow};
    const mine = Object.values(program.fns).filter((f) => f.acts);

    return (
        <div className="sc">
            <nav className="sc-tabs" aria-label="Workflows">
                {mine.map((f) => (
                    <button
                        key={f.name}
                        type="button"
                        className={f.name === fn.name ? "on" : ""}
                        onClick={() => props.onOpen(f.name)}
                    >
                        {words(f.name)}
                    </button>
                ))}
                {fn.library && (
                    <button type="button" className="on">
                        {words(fn.name)} · library
                    </button>
                )}
            </nav>
            <header className="sc-head">
                <span className="sc-name">{words(flow.name)}</span>
                {flow.params.map((p) => (
                    <span key={p} className="sc-param">
                        {words(p).toLowerCase()}
                    </span>
                ))}
                {flow.doc && <p className="sc-doc">{flow.doc}</p>}
            </header>
            <Rows rows={flow.rows} ctx={ctx} />
        </div>
    );
}

interface Ctx {
    trace: Trace | null;
    open: (fn: string) => void;
    workflow: (c: Call) => string | null;
}

function Rows({rows, ctx}: {rows: Row[]; ctx: Ctx}) {
    return (
        <ol className="sc-rows">
            {rows.map((r) => {
                const held = r.when ? ctx.trace?.ifs.get(r.when.span.at) : undefined;
                return (
                    <li key={r.at}>
                        {r.notes.map((n, i) => (
                            <p key={i} className="sc-note">
                                {n}
                            </p>
                        ))}
                        <div className={`sc-row${held === true ? " held" : held === false ? " not" : ""}`}>
                            <div className="sc-when">
                                {r.when ? <CondView c={r.when} /> : <span className="sc-label">{r.label}</span>}
                            </div>
                            <div className="sc-then">
                                {r.items.map((it) => (
                                    <ItemView key={`${it.k}:${it.at}`} it={it} ctx={ctx} />
                                ))}
                            </div>
                        </div>
                    </li>
                );
            })}
        </ol>
    );
}

function CondView({c}: {c: Cond}) {
    if (c.k === "fact") return <span className="sc-fact">{c.text}</span>;
    return (
        <span className={`sc-group ${c.k}`}>
            {c.parts.map((p, i) => (
                <Fragment key={i}>
                    {i > 0 && <span className="sc-join">{c.k === "all" ? "and" : "or"}</span>}
                    <CondView c={p} />
                </Fragment>
            ))}
        </span>
    );
}

function ItemView({it, ctx}: {it: Item; ctx: Ctx}) {
    switch (it.k) {
        case "rows":
            return (
                <div className="sc-nest">
                    <Rows rows={it.rows} ctx={ctx} />
                </div>
            );
        case "code":
            return <code className="sc-code">{it.text}</code>;
        case "set":
            return <span className="sc-set">{it.text}</span>;
        case "done":
            return <span className={`sc-end ${it.warning ? "warn" : "done"}`}>{it.text}</span>;
        case "join":
            return <span className="sc-join">{it.text}</span>;
        case "step": {
            const m = ctx.trace?.steps.get(it.at);
            const acting = ctx.trace?.acting.has(it.at) ?? false;
            const state = acting ? "acting" : m?.k === "step" ? m.state : "";
            const note = acting
                ? ctx.trace?.doing
                : m?.k === "step" && m.state === "met"
                  ? `✓${m.why && m.why !== "done" ? ` ${m.why}` : ""}`
                  : m?.k === "step" && m.state === "warn"
                    ? `⚠ ${m.why}`
                    : "";
            const opens = ctx.workflow(it.call);
            return (
                <span className={`sc-stepwrap ${state}`}>
                    {opens ? (
                        <button type="button" className="sc-step flow" onClick={() => ctx.open(opens)}>
                            {it.text} ›
                        </button>
                    ) : (
                        <span className="sc-step">{it.text}</span>
                    )}
                    {note && <span className="sc-stepnote">{note}</span>}
                </span>
            );
        }
    }
}

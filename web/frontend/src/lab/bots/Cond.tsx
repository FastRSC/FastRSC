// Conditions in the editor: a When or Done when as chips, one per clause, each with its live value; a named condition
// as its name, opened in place to its own clauses; a clause edited in a small panel of typed dropdowns.

import {useLayoutEffect, useRef, useState, type ReactNode} from "react";
import {createPortal} from "react-dom";
import {
    ARITH_OPS,
    AREA_TEXT,
    clauseText,
    condOf,
    condUses,
    defaultArg,
    defaultClause,
    defaultOperand,
    EVENTS,
    factType,
    get,
    GROUND_ITEMS,
    isShippedCond,
    ITEMS,
    makeFact,
    NPCS,
    OBJECTS,
    OPS,
    PROPS,
    SKILLS,
    SUBJECTS,
    VALUE_KINDS,
    valText,
    valueKind,
    WHERES,
    type ArithOp,
    type Clause,
    type Cond,
    type CondItem,
    type CondTrace,
    type Fact,
    type FactType,
    type ItemTrace,
    type Operand,
    type Param,
    type ParamKind,
    type Place,
    type Program,
    type Prop,
    type SubjectKind,
    type Term,
    type Val,
    type ValueKind,
} from "./program.ts";
import {setCond, type Target} from "./edit.ts";
import {useOver} from "./dnd.tsx";
import {SPOTS} from "./sim.ts";
import {ItemGlyph} from "./ItemGlyph";

export type Pick = ((p: Place) => void) | null;

/** What every editor below the workflow needs. */
export interface Ctx {
    program: Program;
    params: Param[];
    readOnly: boolean;
    onProgram: (p: Program) => void;
    setPick: (p: Pick) => void;
}

/** A small panel under what opened it, closed by a click outside. */
/**
 * A panel under its anchor (the enclosing `.bl-anchor`). It is drawn at the page's root, placed where the anchor is: a
 * dimmed row's line is a stacking context of its own, and a panel inside it would sit under the rows below.
 */
export function Pop({open, onClose, children}: {open: boolean; onClose: () => void; children: ReactNode}) {
    const markRef = useRef<HTMLSpanElement>(null);
    const popRef = useRef<HTMLDivElement>(null);
    useLayoutEffect(() => {
        const mark = markRef.current;
        const pop = popRef.current;
        const root = pop?.offsetParent;
        if (!mark || !pop || !root) return;
        const a = (mark.parentElement ?? mark).getBoundingClientRect();
        const r = root.getBoundingClientRect();
        pop.style.left = `${a.left - r.left}px`;
        pop.style.top = `${a.bottom - r.top + 4}px`;
    });
    if (!open) return null;
    const root = document.querySelector(".ov.bl");
    const panel = (
        <>
            <div className="bl-scrim" onClick={onClose} />
            <div ref={popRef} className="bl-pop" role="dialog">
                {children}
            </div>
        </>
    );
    return (
        <>
            <span ref={markRef} hidden />
            {root ? createPortal(panel, root) : panel}
        </>
    );
}

/** A condition as chips. `drop` makes it a drop target; `onName` offers to name it. */
export function CondView(props: {
    ctx: Ctx;
    c: Cond;
    trace: CondTrace | null;
    onChange: (c: Cond) => void;
    lead?: string;
    drop?: Target;
    onName?: (name: string) => void;
    depth?: number;
}) {
    const {ctx, c, trace} = props;
    const [editing, setEditing] = useState<number | null>(null);
    const [open, setOpen] = useState<Set<string>>(() => new Set());
    const over = useOver(props.drop ?? {cond: "\u0000"});
    const set = (i: number, it: CondItem | null) =>
        props.onChange({
            ...c,
            items: it ? c.items.map((x, j) => (j === i ? it : x)) : c.items.filter((_, j) => j !== i),
        });
    const toggle = (k: string) => {
        const n = new Set(open);
        if (n.has(k)) n.delete(k);
        else n.add(k);
        setOpen(n);
    };
    const add = () => {
        props.onChange({...c, items: [...c.items, defaultClause(makeFact("hitsPct"), ctx.params)]});
        setEditing(c.items.length);
    };
    return (
        <span
            className={`bl-cond${over ? ` over-${over}` : ""}`}
            data-drop={props.drop ? JSON.stringify(props.drop) : undefined}
        >
            {props.lead && <span className="bl-kw">{props.lead}</span>}
            {c.items.length === 0 && (
                <span className="bl-chip other">{props.lead === "When" ? "Otherwise" : "never"}</span>
            )}
            {c.items.map((it, i) => {
                const t = trace?.items[i];
                const join =
                    i > 0 ? (
                        <button
                            type="button"
                            className="bl-join"
                            disabled={ctx.readOnly}
                            onClick={() => props.onChange({...c, any: !c.any})}
                        >
                            {c.any ? "or" : "and"}
                        </button>
                    ) : null;
                if ("named" in it) {
                    const key = `${i}:${it.named}`;
                    return (
                        <NamedChip
                            key={key}
                            ctx={ctx}
                            it={it}
                            join={join}
                            trace={t && "named" in t ? t : null}
                            open={open.has(key)}
                            onToggle={() => toggle(key)}
                            onChange={(x) => set(i, x)}
                            depth={props.depth ?? 0}
                        />
                    );
                }
                if ("group" in it) {
                    return (
                        <span key={i} className="bl-group">
                            {join}
                            <span className="bl-paren">(</span>
                            <CondView
                                ctx={ctx}
                                c={it.group}
                                trace={t && "group" in t ? t.group : null}
                                onChange={(g) => set(i, {group: g})}
                                depth={props.depth}
                            />
                            <span className="bl-paren">)</span>
                        </span>
                    );
                }
                return (
                    <span key={i} className="bl-clausewrap">
                        {join}
                        <ClauseChip
                            ctx={ctx}
                            c={it}
                            trace={t && "text" in t ? t : null}
                            open={editing === i}
                            onOpen={() => setEditing(i)}
                            onClose={() => setEditing(null)}
                            onChange={(x) => set(i, x)}
                        />
                    </span>
                );
            })}
            {!ctx.readOnly && (
                <button type="button" className="bl-plus" aria-label="Add clause" onClick={add}>
                    +
                </button>
            )}
            {props.onName &&
                !ctx.readOnly &&
                !(c.items.length === 1 && "named" in c.items[0]) &&
                c.items.length > 0 && <NameIt onName={props.onName} />}
        </span>
    );
}

function mark(t: {holds: boolean} | null | undefined) {
    if (!t) return null;
    return <i className={`bl-mark ${t.holds ? "yes" : "no"}`}>{t.holds ? "✓" : "✗"}</i>;
}

function ClauseChip(props: {
    ctx: Ctx;
    c: Clause;
    trace: {text: string; holds: boolean} | null;
    open: boolean;
    onOpen: () => void;
    onClose: () => void;
    onChange: (c: Clause | null) => void;
}) {
    const {c, trace} = props;
    const cls = `bl-chip clause${trace ? (trace.holds ? " yes" : " no") : ""}`;
    return (
        <span className="bl-anchor">
            <button type="button" className={cls} onClick={props.onOpen}>
                {trace?.text ?? clauseText(c)}
                {mark(trace)}
            </button>
            <Pop open={props.open && !props.ctx.readOnly} onClose={props.onClose}>
                <ClauseEdit ctx={props.ctx} c={c} onChange={props.onChange} />
                <div className="bl-popfoot">
                    <button type="button" onClick={() => props.onChange(null)}>
                        Remove
                    </button>
                    <button type="button" className="bl-primary" onClick={props.onClose}>
                        Done
                    </button>
                </div>
            </Pop>
        </span>
    );
}

function NamedChip(props: {
    ctx: Ctx;
    it: {named: string; not?: boolean; args?: Record<string, Val>};
    join: ReactNode;
    trace: Extract<ItemTrace, {named: string}> | null;
    open: boolean;
    onToggle: () => void;
    onChange: (x: CondItem | null) => void;
    depth: number;
}) {
    const {ctx, it, trace} = props;
    const named = condOf(ctx.program, it.named);
    const params = named?.params ?? [];
    const cls = `bl-chip named${trace ? (trace.holds ? " yes" : " no") : ""}${props.open ? " open" : ""}`;
    return (
        <>
            {props.join}
            <span className="bl-namedwrap">
                <button type="button" className={cls} aria-expanded={props.open} onClick={props.onToggle}>
                    <span className="bl-caret">{props.open ? "▾" : "▸"}</span>
                    {it.not ? "Not " : ""}
                    {it.named}
                    {mark(trace)}
                </button>
                {params.map((prm) => (
                    <ValPick
                        key={prm.name}
                        ctx={ctx}
                        kind={prm.kind}
                        v={it.args?.[prm.name] ?? defaultArg(prm.kind)}
                        onChange={(v) => props.onChange({...it, args: {...it.args, [prm.name]: v}})}
                    />
                ))}
            </span>
            {props.open && named && (
                <span className="bl-namedbody">
                    <span className="bl-namedhead">
                        <b>{it.named}</b>
                        <span className="bl-uses">
                            {isShippedCond(it.named) ? "shipped · " : ""}used in {condUses(ctx.program, it.named)}{" "}
                            places
                        </span>
                        {!ctx.readOnly && (
                            <>
                                <button
                                    type="button"
                                    className={`bl-not${it.not ? " on" : ""}`}
                                    aria-pressed={it.not ?? false}
                                    onClick={() => props.onChange({...it, not: !it.not})}
                                >
                                    not
                                </button>
                                <button
                                    type="button"
                                    className="bl-x"
                                    aria-label="Remove"
                                    onClick={() => props.onChange(null)}
                                >
                                    ×
                                </button>
                            </>
                        )}
                    </span>
                    {props.depth < 64 && (
                        <CondView
                            ctx={{...ctx, params, readOnly: false}}
                            c={named}
                            trace={trace?.sub ?? null}
                            drop={{cond: it.named}}
                            depth={props.depth + 1}
                            onChange={(c) => {
                                const r = setCond(ctx.program, it.named, c);
                                ctx.onProgram(r.program);
                            }}
                        />
                    )}
                </span>
            )}
        </>
    );
}

function NameIt({onName}: {onName: (n: string) => void}) {
    const [name, setName] = useState<string | null>(null);
    if (name == null) {
        return (
            <button type="button" className="bl-nameit" onClick={() => setName("")}>
                Name…
            </button>
        );
    }
    return (
        <form
            className="bl-newname"
            onSubmit={(e) => {
                e.preventDefault();
                if (name.trim()) onName(name.trim());
                setName(null);
            }}
        >
            <input
                aria-label="Condition name"
                value={name}
                placeholder="Name"
                onChange={(e) => setName(e.target.value)}
                onBlur={() => !name.trim() && setName(null)}
            />
        </form>
    );
}

// The clause panel.

const SUBJECT_LABEL = Object.fromEntries(SUBJECTS.map((s) => [s.s, s.label])) as Record<SubjectKind, string>;

/** A fact's fields: its property, its subject and the property's own values. `type` limits the properties. */
function FactFields({ctx, f, type, onChange}: {ctx: Ctx; f: Fact; type?: FactType; onChange: (f: Fact) => void}) {
    const props = PROPS.filter(
        (x) => !type || factType({p: x.p, of: {s: "self"}}, ctx.params) === type || x.type === type,
    );
    const row = PROPS.find((x) => x.p === f.p) ?? PROPS[0];
    const s = f.of;
    return (
        <span className="bl-fields">
            <select
                aria-label="Property"
                value={f.p}
                onChange={(e) => onChange(makeFact(e.target.value as Prop, f.of))}
            >
                {props.map((x) => (
                    <option key={x.p} value={x.p}>
                        {x.label}
                    </option>
                ))}
            </select>
            {row.subjects.length > 1 || row.subjects[0] !== "self" ? (
                <>
                    <span className="bl-kw">of</span>
                    <select
                        aria-label="Subject"
                        value={s.s}
                        onChange={(e) =>
                            onChange({...f, of: SUBJECTS.find((x) => x.s === e.target.value)?.make() ?? {s: "self"}})
                        }
                    >
                        {row.subjects.map((k) => (
                            <option key={k} value={k}>
                                {SUBJECT_LABEL[k]}
                            </option>
                        ))}
                    </select>
                </>
            ) : null}
            {(s.s === "npc" || s.s === "object" || s.s === "ground") && (
                <ValPick
                    ctx={ctx}
                    kind="list"
                    names={s.s === "npc" ? NPCS : s.s === "object" ? OBJECTS : GROUND_ITEMS}
                    v={s.of}
                    onChange={(of) => onChange({...f, of: {s: s.s, of}})}
                />
            )}
            {s.s === "place" && (
                <ValPick
                    ctx={ctx}
                    kind="place"
                    v={s.place}
                    onChange={(place) => onChange({...f, of: {s: "place", place}})}
                />
            )}
            {f.p === "level" && (
                <>
                    <select
                        aria-label="Skill"
                        value={f.skill}
                        onChange={(e) => onChange({...f, skill: e.target.value})}
                    >
                        {SKILLS.map((k) => (
                            <option key={k}>{k}</option>
                        ))}
                    </select>
                    <select
                        aria-label="Level"
                        value={f.base ? "base" : "current"}
                        onChange={(e) => onChange({...f, base: e.target.value === "base"})}
                    >
                        <option>current</option>
                        <option>base</option>
                    </select>
                </>
            )}
            {(f.p === "count" || f.p === "price" || f.p === "sold") && (
                <ValPick
                    ctx={ctx}
                    kind="list"
                    v={f.items ?? {list: "Food"}}
                    onChange={(items) => onChange({...f, items})}
                />
            )}
            {(f.p === "count" || f.p === "holding") && (
                <select
                    aria-label="Where"
                    value={f.in}
                    onChange={(e) => onChange({...f, in: e.target.value as Fact["in"]})}
                >
                    {WHERES.map((w) => (
                        <option key={w}>{w}</option>
                    ))}
                </select>
            )}
            {f.p === "around" && (
                <>
                    <select
                        aria-label="What"
                        value={f.what}
                        onChange={(e) => onChange({...f, what: e.target.value as "players" | "npcs"})}
                    >
                        <option value="npcs">NPCs</option>
                        <option value="players">players</option>
                    </select>
                    {f.what === "npcs" && (
                        <ValPick
                            ctx={ctx}
                            kind="list"
                            names={NPCS}
                            v={f.items ?? {name: "Goblin"}}
                            onChange={(items) => onChange({...f, items})}
                        />
                    )}
                    <span className="bl-kw">within</span>
                    <Num value={f.within ?? 8} label="Tiles" onChange={(within) => onChange({...f, within})} />
                </>
            )}
            {f.p === "since" && (
                <select
                    aria-label="Event"
                    value={f.event}
                    onChange={(e) => onChange({...f, event: e.target.value as Fact["event"]})}
                >
                    {EVENTS.map((x) => (
                        <option key={x}>{x}</option>
                    ))}
                </select>
            )}
            {f.p === "var" && <VarPick ctx={ctx} name={f.name ?? ""} onChange={(name) => onChange({...f, name})} />}
            {f.p === "param" && (
                <select aria-label="Parameter" value={f.name} onChange={(e) => onChange({...f, name: e.target.value})}>
                    <option value="">(parameter)</option>
                    {ctx.params
                        .filter((x) => x.kind === "number" || x.kind === "flag")
                        .map((x) => (
                            <option key={x.name}>{x.name}</option>
                        ))}
                </select>
            )}
        </span>
    );
}

const KIND_LABEL: Record<ValueKind, string> = {
    number: "number",
    fact: "fact",
    param: "parameter",
    var: "variable",
    flag: "yes / no",
    place: "place",
    list: "list",
};

/** A clause's fields: fact, operator, value; changing the fact's type resets what no longer fits. */
export function ClauseEdit({ctx, c, onChange}: {ctx: Ctx; c: Clause; onChange: (c: Clause) => void}) {
    const type = factType(c.fact, ctx.params);
    const kinds = VALUE_KINDS[type];
    const kind = valueKind(c.val);
    return (
        <div className="bl-clauseedit">
            <FactFields
                ctx={ctx}
                f={c.fact}
                onChange={(fact) => {
                    const t = factType(fact, ctx.params);
                    onChange(t === type ? {...c, fact} : defaultClause(fact, ctx.params));
                }}
            />
            <span className="bl-fields">
                <select
                    aria-label="Operator"
                    value={c.op}
                    onChange={(e) => onChange({...c, op: e.target.value as Clause["op"]})}
                >
                    {OPS[type].map((o) => (
                        <option key={o}>{o}</option>
                    ))}
                </select>
                {kinds.length > 1 && (
                    <select
                        aria-label="Value kind"
                        value={kind}
                        onChange={(e) => onChange({...c, val: freshOperand(e.target.value as ValueKind, type, ctx)})}
                    >
                        {kinds.map((k) => (
                            <option key={k} value={k}>
                                {KIND_LABEL[k]}
                            </option>
                        ))}
                    </select>
                )}
                <TermEdit ctx={ctx} t={c.val.t} type={type} onChange={(t) => onChange({...c, val: {...c.val, t}})} />
            </span>
            {type === "number" && (
                <span className="bl-fields">
                    {c.val.arith ? (
                        <>
                            <select
                                aria-label="Arithmetic"
                                value={c.val.arith.op}
                                onChange={(e) =>
                                    onChange({
                                        ...c,
                                        val: {
                                            ...c.val,
                                            arith: {op: e.target.value as ArithOp, by: c.val.arith?.by ?? {pct: 50}},
                                        },
                                    })
                                }
                            >
                                {ARITH_OPS.map((o) => (
                                    <option key={o}>{o}</option>
                                ))}
                            </select>
                            <ArithTerm
                                ctx={ctx}
                                t={c.val.arith.by}
                                onChange={(by) =>
                                    onChange({...c, val: {...c.val, arith: {op: c.val.arith?.op ?? "×", by}}})
                                }
                            />
                            <button
                                type="button"
                                className="bl-x"
                                aria-label="Remove arithmetic"
                                onClick={() => onChange({...c, val: {t: c.val.t}})}
                            >
                                ×
                            </button>
                        </>
                    ) : (
                        <button
                            type="button"
                            className="bl-then"
                            onClick={() => onChange({...c, val: {...c.val, arith: {op: "×", by: {pct: 50}}}})}
                        >
                            × …
                        </button>
                    )}
                </span>
            )}
        </div>
    );
}

function freshOperand(k: ValueKind, type: FactType, ctx: Ctx): Operand {
    switch (k) {
        case "fact":
            return {t: {fact: makeFact("hitsMax")}};
        case "param": {
            const want: ParamKind =
                type === "number" ? "number" : type === "bool" ? "flag" : type === "place" ? "place" : "list";
            return {t: {val: {param: ctx.params.find((x) => x.kind === want)?.name ?? ""}}};
        }
        case "var":
            return {t: {var: ctx.program.vars[0] ?? ""}};
        default:
            return defaultOperand(type);
    }
}

function TermEdit({ctx, t, type, onChange}: {ctx: Ctx; t: Term; type: FactType; onChange: (t: Term) => void}) {
    if ("fact" in t) return <FactFields ctx={ctx} f={t.fact} type="number" onChange={(fact) => onChange({fact})} />;
    if ("var" in t) return <VarPick ctx={ctx} name={t.var} onChange={(v) => onChange({var: v})} />;
    if ("pct" in t) return <Num value={t.pct} unit="%" label="Percent" onChange={(pct) => onChange({pct})} />;
    const v = t.val;
    if ("param" in v) {
        const want: ParamKind =
            type === "number" ? "number" : type === "bool" ? "flag" : type === "place" ? "place" : "list";
        return (
            <select aria-label="Parameter" value={v.param} onChange={(e) => onChange({val: {param: e.target.value}})}>
                <option value="">(parameter)</option>
                {ctx.params
                    .filter((x) => x.kind === want)
                    .map((x) => (
                        <option key={x.name}>{x.name}</option>
                    ))}
            </select>
        );
    }
    if ("num" in v) return <Num value={v.num} label="Number" onChange={(num) => onChange({val: {num}})} />;
    if ("flag" in v) {
        return (
            <select
                aria-label="Yes or no"
                value={v.flag ? "yes" : "no"}
                onChange={(e) => onChange({val: {flag: e.target.value === "yes"}})}
            >
                <option>yes</option>
                <option>no</option>
            </select>
        );
    }
    if (type === "place") return <ValPick ctx={ctx} kind="place" v={v} onChange={(x) => onChange({val: x})} />;
    if (type === "items") return <ValPick ctx={ctx} kind="list" v={v} onChange={(x) => onChange({val: x})} />;
    return <span className="bl-kw">{valText(v)}</span>;
}

function ArithTerm({ctx, t, onChange}: {ctx: Ctx; t: Term; onChange: (t: Term) => void}) {
    const kind = "pct" in t ? "pct" : "fact" in t ? "fact" : "var" in t ? "var" : "param" in t.val ? "param" : "number";
    return (
        <>
            <select
                aria-label="Operand kind"
                value={kind}
                onChange={(e) => {
                    const k = e.target.value;
                    if (k === "pct") onChange({pct: 50});
                    else if (k === "number") onChange({val: {num: 1}});
                    else onChange(freshOperand(k as ValueKind, "number", ctx).t);
                }}
            >
                <option value="pct">%</option>
                <option value="number">number</option>
                <option value="fact">fact</option>
                <option value="param">parameter</option>
                <option value="var">variable</option>
            </select>
            <TermEdit ctx={ctx} t={t} type="number" onChange={onChange} />
        </>
    );
}

function VarPick({ctx, name, onChange}: {ctx: Ctx; name: string; onChange: (n: string) => void}) {
    return (
        <select aria-label="Variable" value={name} onChange={(e) => onChange(e.target.value)}>
            <option value="">(variable)</option>
            {ctx.program.vars.map((v) => (
                <option key={v}>{v}</option>
            ))}
        </select>
    );
}

export function Num(props: {value: number; unit?: string; label: string; onChange: (n: number) => void}) {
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

const valKey = (v: Val) => JSON.stringify(v);

/**
 * A list, place, number or yes-or-no slot: the program's named ones, single names from the catalogue, the built-in
 * areas, this workflow's parameters of that kind, or a tile picked on the map.
 */
export function ValPick(props: {ctx: Ctx; kind: ParamKind; v: Val; names?: string[]; onChange: (v: Val) => void}) {
    const {ctx, kind, v, onChange} = props;
    const {program} = ctx;
    if (ctx.readOnly) return <span className="bl-val">{valText(v)}</span>;
    if (kind === "number" && "num" in v)
        return <Num value={v.num} label="Number" onChange={(num) => onChange({num})} />;
    const named: Val[] =
        kind === "list"
            ? [...Object.keys(program.lists).map((list) => ({list})), ...(props.names ?? ITEMS).map((name) => ({name}))]
            : kind === "place"
              ? [
                    ...Object.keys(program.places).map((place) => ({place})),
                    {area: "bank" as const},
                    {area: "wilderness" as const},
                ]
              : kind === "flag"
                ? [{flag: true}, {flag: false}]
                : [{num: 1}];
    const params: Val[] = ctx.params.filter((p) => p.kind === kind).map((p) => ({param: p.name}));
    const options = [...named, ...params];
    if (!options.some((o) => valKey(o) === valKey(v))) options.push(v);
    const first =
        kind === "list"
            ? "list" in v
                ? get(program.lists, v.list)?.[0]
                : "name" in v
                  ? v.name
                  : undefined
            : undefined;
    return (
        <span className="bl-val">
            {first && ITEMS.includes(first) && <ItemGlyph item={first} size={18} />}
            <select
                aria-label={kind}
                value={valKey(v)}
                onChange={(e) => {
                    if (e.target.value === "pick")
                        ctx.setPick(
                            () => (p: Place) => onChange("spot" in p ? {place: p.spot} : "x" in p ? {tile: p} : v),
                        );
                    else onChange(JSON.parse(e.target.value) as Val);
                }}
            >
                {options.map((o) => (
                    <option key={valKey(o)} value={valKey(o)}>
                        {"area" in o ? AREA_TEXT[o.area] : valText(o)}
                    </option>
                ))}
                {kind === "place" && <option value="pick">Pick on map…</option>}
            </select>
        </span>
    );
}

/** A named place's spot or tile. */
export function SpotPick({
    value,
    onChange,
    setPick,
}: {
    value: Place;
    onChange: (p: Place) => void;
    setPick: (p: Pick) => void;
}) {
    const custom = "x" in value;
    const cur = "spot" in value ? value.spot : "tile";
    return (
        <select
            aria-label="Place"
            value={cur}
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

/** The named condition `name` as the program has it, or after an edit forks it. */
export function editNamed(p: Program, name: string, c: Cond): Program {
    return setCond(p, name, c).program;
}

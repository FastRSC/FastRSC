// The builder's edits, as pure functions over a Program: moving rows, dropping library items into rows, naming a
// condition, and forking a shipped one. Each returns the new program, or null when the edit is refused.

import {
    condOf,
    condWouldCycle,
    defaultAct,
    defaultArg,
    defaultClause,
    flowOf,
    get,
    isShipped,
    isShippedCond,
    makeFact,
    paletteAct,
    rowId,
    wouldCycle,
    type Cond,
    type CondItem,
    type Flow,
    type Program,
    type Prop,
    type Row,
    type Then,
    type Val,
} from "./program.ts";

/** What is dragged: a row, a workflow, an action, a property (a new clause), or a named condition. */
export type Payload =
    {row: {flow: string; id: string}} | {flow: string} | {act: string} | {prop: Prop} | {cond: string};

/** Where it lands: between rows (`at` is the insertion index), on a row's When or Then, on a Done when, or in a named condition. */
export type Target =
    | {flow: string; at: number}
    | {flow: string; row: string; slot: "when" | "then"}
    | {flow: string; slot: "done"}
    | {cond: string};

/** The rows with the one at `from` moved to insertion index `to`, counted in the list before the move. */
export function moveRow<T>(rows: T[], from: number, to: number): T[] {
    if (from < 0 || from >= rows.length) return rows;
    const out = [...rows];
    const [r] = out.splice(from, 1);
    out.splice(to > from ? to - 1 : to, 0, r);
    return out;
}

/** The insertion index for a pointer at `y`, given the rows' vertical midpoints, top first. */
export function insertIndex(mids: number[], y: number): number {
    const i = mids.findIndex((m) => y < m);
    return i < 0 ? mids.length : i;
}

function withFlow(p: Program, f: Flow): Program {
    return {...p, flows: {...p.flows, [f.name]: f}};
}

function editable(p: Program, name: string): Flow | null {
    if (isShipped(name) && !Object.hasOwn(p.flows, name)) return null;
    return get(p.flows, name) ?? null;
}

function callThen(p: Program, from: string, name: string): Then | null {
    const callee = flowOf(p, name);
    if (!callee || name === p.main || wouldCycle(p, from, name)) return null;
    return {call: name, args: Object.fromEntries(callee.params.map((x) => [x.name, defaultArg(x.kind)]))};
}

function namedItem(p: Program, name: string): CondItem | null {
    const c = condOf(p, name);
    if (!c) return null;
    const args: Record<string, Val> = Object.fromEntries((c.params ?? []).map((x) => [x.name, defaultArg(x.kind)]));
    return c.params?.length ? {named: name, args} : {named: name};
}

/** A payload as a new condition item, or null when it is not one. */
function itemOf(p: Program, what: Payload, inCond?: string): CondItem | null {
    if ("prop" in what) return defaultClause(makeFact(what.prop));
    if ("cond" in what) {
        if (inCond != null && (what.cond === inCond || condWouldCycle(p, inCond, what.cond))) return null;
        return namedItem(p, what.cond);
    }
    return null;
}

/** The program with `what` dropped on `where`, or null when that is refused. */
export function drop(p: Program, what: Payload, where: Target): Program | null {
    if ("cond" in where) {
        const item = itemOf(p, what, where.cond);
        const c = condOf(p, where.cond);
        if (!item || !c) return null;
        return setCond(p, where.cond, {...c, items: [...c.items, item]}).program;
    }
    const flow = editable(p, where.flow);
    if (!flow) return null;
    if ("at" in where) {
        if ("row" in what) {
            const src = editable(p, what.row.flow);
            const from = src?.rows.findIndex((r) => r.id === what.row.id) ?? -1;
            if (!src || from < 0) return null;
            if (src.name === flow.name) return withFlow(p, {...flow, rows: moveRow(flow.rows, from, where.at)});
            const row = src.rows[from];
            if ("call" in row.then && (row.then.call === flow.name || wouldCycle(p, flow.name, row.then.call))) {
                return null;
            }
            const rows = [...flow.rows];
            rows.splice(where.at, 0, row);
            const q = withFlow(p, {...src, rows: src.rows.filter((r) => r !== row)});
            return withFlow(q, {...flow, rows});
        }
        const fresh = newRow(p, flow.name, what);
        if (!fresh) return null;
        const rows = [...flow.rows];
        rows.splice(where.at, 0, fresh);
        return withFlow(p, {...flow, rows});
    }
    if (where.slot === "done") {
        const item = itemOf(p, what);
        return item && withFlow(p, {...flow, done: {...flow.done, items: [...flow.done.items, item]}});
    }
    const row = flow.rows.find((r) => r.id === where.row);
    if (!row) return null;
    let next: Row | null = null;
    if (where.slot === "then") {
        const then =
            "flow" in what ? callThen(p, flow.name, what.flow) : "act" in what ? {act: paletteAct(what.act)} : null;
        if (then) next = {...row, then};
    } else {
        const item = itemOf(p, what);
        if (item) next = {...row, when: {...row.when, items: [...row.when.items, item]}};
    }
    return next && withFlow(p, {...flow, rows: flow.rows.map((r) => (r === row ? next : r))});
}

function newRow(p: Program, flow: string, what: Payload): Row | null {
    if ("flow" in what) {
        const then = callThen(p, flow, what.flow);
        return then && {id: rowId(), when: {items: []}, then};
    }
    if ("act" in what) return {id: rowId(), when: {items: []}, then: {act: paletteAct(what.act)}};
    const item = itemOf(p, what);
    return item && {id: rowId(), when: {items: [item]}, then: {act: defaultAct("stop")}};
}

/** Whether `what` may be dropped on `where`. */
export const canDrop = (p: Program, what: Payload, where: Target) => drop(p, what, where) != null;

/** The program with a row's When made a named condition, which the When then uses; null if the name is taken. */
export function nameCond(p: Program, flow: string, row: string, name: string): Program | null {
    const f = editable(p, flow);
    const r = f?.rows.find((x) => x.id === row);
    if (!f || !r || !name || condOf(p, name) || !r.when.items.length) return null;
    const q: Program = {...p, conds: {...p.conds, [name]: r.when}};
    return withFlow(q, {...f, rows: f.rows.map((x) => (x === r ? {...x, when: {items: [{named: name}]}} : x))});
}

/** A free name for the program's own copy of a shipped condition: "Low HP (mine)". */
function forkName(p: Program, name: string): string {
    for (let i = 1; ; i++) {
        const n = i === 1 ? `${name} (mine)` : `${name} (mine ${i})`;
        if (!condOf(p, n)) return n;
    }
}

function renameRefs(c: Cond, from: string, to: string): Cond {
    return {
        ...c,
        items: c.items.map((i) => {
            if ("named" in i) return i.named === from ? {...i, named: to} : i;
            if ("group" in i) return {group: renameRefs(i.group, from, to)};
            return i;
        }),
    };
}

/**
 * The program with named condition `name` set to `c`. A shipped one stays as it is: the program gets its own copy
 * instead, and its workflows and conditions use the copy from then on.
 */
export function setCond(p: Program, name: string, c: Cond): {program: Program; name: string} {
    if (!isShippedCond(name) || Object.hasOwn(p.conds, name)) {
        return {program: {...p, conds: {...p.conds, [name]: c}}, name};
    }
    const to = forkName(p, name);
    const flows = Object.fromEntries(
        Object.entries(p.flows).map(([k, f]) => [
            k,
            {
                ...f,
                done: renameRefs(f.done, name, to),
                rows: f.rows.map((r) => ({...r, when: renameRefs(r.when, name, to)})),
            },
        ]),
    );
    const conds = Object.fromEntries(Object.entries(p.conds).map(([k, x]) => [k, renameRefs(x, name, to)]));
    return {program: {...p, flows, conds: {...conds, [to]: c}}, name: to};
}

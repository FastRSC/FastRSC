// A tick's profile, as the lab's tick panel shows it: what each call, statement, game call and new route of the tick's
// run took, in the order each began (bot-lang-rs page.rs `run_profiled`), and the views of it: by line, by function,
// in time and as a flame graph. The units are the tick's: a node begins and ends at the work counted so far.

import type {TickUse} from "../game/budget.ts";
import {lineOf, lineStarts} from "./code.ts";
import type {Compiled} from "./ir.ts";

export type NodeKind = "call" | "stmt" | "host" | "route";
const KINDS: readonly NodeKind[] = ["call", "stmt", "host", "route"];

export interface ProfNode {
    kind: NodeKind;
    /** The node it ran within, by its index; -1 for onTick's call. A route's is the game call it was bought in. */
    parent: number;
    at: number;
    end: number;
    file: number;
    /** A call's function. */
    fn: string | null;
    start: number;
    stop: number;
}

/** `run_profiled`'s bytes read. */
export function readProfile(bytes: Uint8Array): ProfNode[] {
    const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    let at = 0;
    const u32 = () => {
        const n = v.getUint32(at, true);
        at += 4;
        return n;
    };
    const raw = new Array<{node: ProfNode; name: number}>(u32());
    for (let i = 0; i < raw.length; i++) {
        const kind = KINDS[u32()];
        const parent = u32();
        const node: ProfNode = {
            kind,
            parent: parent === 0xffffffff ? -1 : parent,
            at: u32(),
            end: u32(),
            file: u32(),
            fn: null,
            start: 0,
            stop: 0,
        };
        const name = u32();
        node.start = u32();
        node.stop = u32();
        raw[i] = {node, name};
    }
    const decoder = new TextDecoder();
    const names = new Array<string>(u32());
    for (let i = 0; i < names.length; i++) {
        const n = u32();
        names[i] = decoder.decode(bytes.subarray(at, at + n));
        at += n;
    }
    return raw.map(({node, name}) => (name === 0xffffffff ? node : {...node, fn: names[name]}));
}

/** What a row or a frame took: the script's own work, a game call's answer, a new route's price. */
export type Spend = "script" | "game" | "route";

const spendOf = (k: NodeKind): Spend => (k === "host" ? "game" : k === "route" ? "route" : "script");

/** A place in the code: a file of the program, by its index, and a line from 0; null for none. */
export interface Place {
    file: number;
    line: number;
}

/** Each file's line starts, made once a file. */
class Lines {
    private readonly starts = new Map<number, number[]>();
    private readonly program: Compiled | null;
    constructor(program: Compiled | null) {
        this.program = program;
    }

    place(file: number, at: number): Place | null {
        const src = this.program?.sources[file];
        if (src === undefined) return null;
        let s = this.starts.get(file);
        if (!s) {
            s = lineStarts(src);
            this.starts.set(file, s);
        }
        return {file, line: lineOf(s, at)};
    }

    text(p: Place): string {
        const src = this.program?.sources[p.file] ?? "";
        const s = this.starts.get(p.file) ?? lineStarts(src);
        return src.slice(s[p.line], s[p.line + 1] ?? src.length).trim();
    }
}

/**
 * A game call as its code names it: its arguments and those of the calls it is made on left out, `bot.inventory`,
 * `slot.def`, `bot.nearest().distance`.
 */
export function callName(code: string): string {
    let out = "";
    let depth = 0;
    for (const c of code) {
        if (c === "(" || c === "[") {
            if (depth === 0) out += c === "(" ? "()" : "[]";
            depth++;
        } else if (c === ")" || c === "]") depth--;
        else if (depth === 0 && !/\s/.test(c)) out += c;
    }
    out = out.replace(/\(\)$/, "");
    return out.length > 48 ? `…${out.slice(-47)}` : out;
}

/** A row of the by-line view: one kind of spend on one line, or after onTick's run (`place` null). */
export interface LineRow {
    spend: Spend;
    place: Place | null;
    /** A game call's name; empty for the script's own. */
    name: string;
    code: string;
    /** The times it ran: a statement's runs, a game call's calls; null where that is not one count. */
    n: number | null;
    units: number;
}

/** The tick's total: its spend, or as far as its profile reaches. */
export function totalOf(nodes: readonly ProfNode[], use: TickUse): number {
    return Math.max(use.interpreter + use.host + use.plan, nodes.at(0)?.stop ?? 0);
}

/** Each node's own: what it took less what ran within it. */
function selfOf(nodes: readonly ProfNode[]): number[] {
    const self = nodes.map((n) => n.stop - n.start);
    for (const n of nodes) if (n.parent >= 0) self[n.parent] -= n.stop - n.start;
    return self;
}

/**
 * What each line took of the tick, by its own: each statement's and call's work less what ran within it (the
 * script's), each game call's and each new route's, those of a kind on a line together; biggest first. What the tick
 * took beyond its run's nodes, by kind, after onTick (its commands collected, routes priced once it was over).
 */
export function byLine(nodes: readonly ProfNode[], program: Compiled | null, use: TickUse): LineRow[] {
    const lines = new Lines(program);
    const self = selfOf(nodes);
    const rows = new Map<string, LineRow & {sites: Map<string, number>}>();
    const sums: Record<Spend, number> = {script: 0, game: 0, route: 0};
    nodes.forEach((node, i) => {
        const spend = spendOf(node.kind);
        sums[spend] += self[i];
        const place = lines.place(node.file, node.at);
        const src = program?.sources[node.file] ?? "";
        const name = spend === "game" ? callName(src.slice(node.at, node.end)) : "";
        const key = `${spend}:${String(place?.file)}:${String(place?.line)}:${name}`;
        let row = rows.get(key);
        if (!row) {
            row = {spend, place, name, code: place ? lines.text(place) : "", n: 0, units: 0, sites: new Map()};
            rows.set(key, row);
        }
        row.units += self[i];
        // A line's runs: those of its statement that ran most, a call's on it not one of them.
        if (node.kind !== "call") {
            const site = `${node.at}:${node.end}`;
            row.sites.set(site, (row.sites.get(site) ?? 0) + 1);
        }
    });
    const out: LineRow[] = [...rows.values()]
        .filter((r) => r.units > 0)
        .map(({sites, ...r}) => ({...r, n: sites.size > 0 ? Math.max(...sites.values()) : null}));
    const beyond: Record<Spend, number> = {
        script: use.interpreter - sums.script,
        game: use.host - sums.game,
        route: use.plan - sums.route,
    };
    for (const spend of ["script", "game", "route"] as const) {
        if (beyond[spend] > 0) out.push({spend, place: null, name: "", code: "", n: null, units: beyond[spend]});
    }
    return out.sort((a, b) => b.units - a.units);
}

/** A row of the by-function view: a function's own work and its total, over its calls, and where it is declared. */
export interface FnRow {
    name: string;
    calls: number;
    self: number;
    total: number;
    place: Place | null;
}

/**
 * What each function took, by its name: its own, all that ran in its calls but its calls of functions; and its total,
 * a call within a call of itself counted once. Biggest own first.
 */
export function byFunction(nodes: readonly ProfNode[], program: Compiled | null): FnRow[] {
    const lines = new Lines(program);
    // Each node's innermost call, itself for a call.
    const callOf = new Array<number>(nodes.length);
    const rows = new Map<string, FnRow>();
    nodes.forEach((n, i) => {
        callOf[i] = n.kind === "call" ? i : n.parent >= 0 ? callOf[n.parent] : -1;
        if (n.kind !== "call" || n.fn === null) return;
        let row = rows.get(n.fn);
        if (!row) {
            const decl = program?.fns.find((f) => f.name === n.fn);
            row = {name: n.fn, calls: 0, self: 0, total: 0, place: decl ? lines.place(decl.file, decl.at) : null};
            rows.set(n.fn, row);
        }
        row.calls++;
        row.self += n.stop - n.start;
        const outer = n.parent >= 0 ? callOf[n.parent] : -1;
        if (outer >= 0) {
            const o = nodes[outer].fn;
            if (o !== null) {
                const r = rows.get(o);
                if (r) r.self -= n.stop - n.start;
            }
        }
        // Within a call of itself: in that one's total already.
        let up = outer;
        while (up >= 0 && nodes[up].fn !== n.fn) up = nodes[up].parent >= 0 ? callOf[nodes[up].parent] : -1;
        if (up < 0) row.total += n.stop - n.start;
    });
    return [...rows.values()].sort((a, b) => b.self - a.self || b.total - a.total);
}

/** A frame of the timeline or the flame graph. */
export interface Frame {
    spend: Spend;
    /** The function's name, the game call's, or "route". */
    label: string;
    place: Place | null;
    /** Where it is drawn, in units from the left, its width, and its depth from the top, a row each. */
    x: number;
    w: number;
    depth: number;
    /** Its total and its own, in units; its runs in the flame graph. */
    total: number;
    self: number;
    n: number;
}

function labelOf(n: ProfNode, program: Compiled | null): string {
    if (n.kind === "call") return n.fn ?? "?";
    if (n.kind === "route") return "route";
    return callName(program?.sources[n.file]?.slice(n.at, n.end) ?? "");
}

/** The calls, game calls and routes in the order they ran, each at its time in the tick, nested by its calls. */
export function timeline(nodes: readonly ProfNode[], program: Compiled | null): Frame[] {
    const lines = new Lines(program);
    const depth = new Array<number>(nodes.length);
    const self = new Array<number>(nodes.length).fill(0);
    // The frame each node is drawn within: statements are not drawn, their work their call's.
    const drawn = new Array<number>(nodes.length);
    nodes.forEach((n, i) => {
        const up = n.parent >= 0 ? drawn[n.parent] : -1;
        drawn[i] = n.kind === "stmt" ? up : i;
        depth[i] = n.kind === "stmt" ? -1 : up >= 0 ? depth[up] + 1 : 0;
        self[i] = n.stop - n.start;
        if (n.kind !== "stmt" && up >= 0) self[up] -= n.stop - n.start;
    });
    const out: Frame[] = [];
    nodes.forEach((n, i) => {
        if (n.kind === "stmt") return;
        out.push({
            spend: spendOf(n.kind),
            label: labelOf(n, program),
            place: lines.place(n.file, n.at),
            x: n.start,
            w: n.stop - n.start,
            depth: depth[i],
            total: n.stop - n.start,
            self: self[i],
            n: 1,
        });
    });
    return out;
}

/** A frame of the flame graph, its frames within it. */
export interface Flame extends Frame {
    key: string;
    children: Flame[];
}

/**
 * The calls, game calls and routes merged by their stacks, as a flame graph: each frame as wide as all its stack's
 * runs took, those within it from its left, the widest first; its place the run of it that took most.
 */
export function flame(nodes: readonly ProfNode[], program: Compiled | null): Flame {
    const lines = new Lines(program);
    const root: Flame = {
        key: "",
        spend: "script",
        label: "",
        place: null,
        x: 0,
        w: 0,
        depth: -1,
        total: 0,
        self: 0,
        n: 0,
        children: [],
    };
    const frameOf = new Array<Flame>(nodes.length);
    const most = new Map<Flame, number>();
    nodes.forEach((n, i) => {
        const up = n.parent >= 0 ? frameOf[n.parent] : root;
        if (n.kind === "stmt") {
            frameOf[i] = up;
            return;
        }
        const label = labelOf(n, program);
        const key = `${n.kind}:${label}`;
        let f = up.children.find((c) => c.key === key);
        if (!f) {
            f = {...root, key, spend: spendOf(n.kind), label, depth: up.depth + 1, children: []};
            up.children.push(f);
        }
        const took = n.stop - n.start;
        f.total += took;
        f.self += took;
        f.n++;
        if (up !== root) up.self -= took;
        if (took >= (most.get(f) ?? -1)) {
            most.set(f, took);
            f.place = lines.place(n.file, n.at);
        }
        frameOf[i] = f;
    });
    root.total = root.children.reduce((s, c) => s + c.total, 0);
    const lay = (f: Flame, x: number) => {
        f.x = x;
        f.w = f.total;
        f.children.sort((a, b) => b.total - a.total);
        let at = x;
        for (const c of f.children) {
            lay(c, at);
            at += c.total;
        }
    };
    lay(root, 0);
    return root;
}

/** The frames of `root`, itself left out, as a list to draw. */
export function flatten(root: Flame): Flame[] {
    const out: Flame[] = [];
    const walk = (f: Flame) => {
        for (const c of f.children) {
            out.push(c);
            walk(c);
        }
    };
    walk(root);
    return out;
}

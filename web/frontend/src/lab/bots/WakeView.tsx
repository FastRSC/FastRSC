// What woke the script in a tick (game/wake.ts): a badge for each read of its last run the skip gate watched, those that
// changed lit; one hovered or picked shows its line and its answer then and now. Beside them, how many reads the run
// made of the most a tick is skipped by, and the reasons the recent ticks ran for, counted.

import {Tooltip} from "@rsc-map-renderer/world3d";
import {useMemo, useState, type ReactNode} from "react";
import {defCount, defName} from "./gamedata/index.ts";
import {lineOf, lineStarts} from "./lang/code.ts";
import type {Compiled} from "./lang/ir.ts";
import type {Place} from "./lang/profile.ts";
import type {Elem, ReadHandle} from "./lang/trace.ts";
import type {Site} from "./lang/value.ts";
import {
    ASKED_SAME,
    badges,
    diffParts,
    reasonSlot,
    skippedSame,
    slotOf,
    tickReason,
    tickSlots,
    withSlots,
    wokeBy,
    readLabel,
    sameHandle,
    wokeCounts,
    type Badge,
    type Diff,
    type Eval,
    type PartChange,
    type WakeSlot,
    type Woke,
    type TickWake,
} from "./game/wake.ts";

/** The most reads a tick is skipped by (watch.rs `MAX_INPUTS`), shown before the first tick tells it. */
const MAX_READS = 64;

/** A handle as a badge names it: "Guard #412", "Bones (120, 640)", "(3201, 3202)". */
export function handleName(h: ReadHandle): string {
    const def = (kind: "npc" | "item") =>
        h.def !== undefined && h.def >= 0 && h.def < defCount(kind) ? defName(kind, h.def) : null;
    const xy = (x: number, y: number) => `(${String(x)}, ${String(y)})`;
    switch (h.kind) {
        case "npc":
            return `${def("npc") ?? "npc"} #${String(h.id)}`;
        case "player":
            return h.name ?? `player #${String(h.id)}`;
        case "ground":
            return `${def("item") ?? "item"} ${xy(Math.floor(h.id / 2 ** 32), Math.floor(h.id / 65536) % 65536)}`;
        case "slot":
        case "worn":
            return def("item") ?? `${h.kind} ${String(h.id)}`;
        case "scenery":
            return `scenery ${xy(Math.floor(h.id / 65536), h.id % 65536)}`;
        case "wall":
            return `wall ${xy(Math.floor(h.id / 2 ** 24), Math.floor(h.id / 256) % 65536)}`;
        case "tile":
            return xy(Math.floor(h.id / 65536), h.id % 65536);
        default:
            return `${h.kind} #${String(h.id)}`;
    }
}

/** A badge's read in words: "bot.x", "Guard #412.x", "attack Guard #412". */
function badgeLabel(b: Badge): string {
    const r = b.read;
    if (r.k === "command") return r.of ? `${r.name} ${handleName(r.of)}` : r.name;
    if (r.k === "cpu" || r.of === null) return readLabel(r);
    return `${handleName(r.of)}.${r.name}`;
}

function answer(value: string, got: ReadHandle | null): string {
    return got ? handleName(got) : value;
}

function partValue(e: Elem): string {
    return answer(e.value, e.got);
}

/** A part that changed in words: "548,599 false → true", "+Guard #413 549,600", "−Bones 120,640". */
function changeText(c: PartChange): string {
    if (c.was && c.now) return `${c.was.name} ${partValue(c.was)} → ${partValue(c.now)}`;
    const e = c.was ?? c.now;
    if (!e) return "";
    const sign = c.was ? "−" : "+";
    const value = partValue(e);
    return e.name === "" ? `${sign}${value}` : value === "" ? `${sign}${e.name}` : `${sign}${e.name} ${value}`;
}

/** The parts that changed, those of many counted: "3 of 25 changed: …"; and, of many, each on a line of its own. */
function diffText(d: Diff): {line: string; all: ReactNode} {
    const each = d.changes.map(changeText);
    if (each.length <= 1) return {line: each[0] ?? "", all: null};
    return {
        line: `${String(each.length)} of ${String(d.of)} changed: ${each.join(", ")}`,
        all: each.map((l, i) => <div key={i}>{l}</div>),
    };
}

/**
 * What changed in a badge's read: its answer's parts that did, or its answer then and now; where the answer is the
 * same, what moved in its input.
 */
function Change({b}: {b: Badge}) {
    const was = answer(b.read.value, b.read.got);
    if (!b.changed) return <span className="change">{was}</span>;
    if (b.same && b.now === null) {
        const d = diffText(b.moved);
        return (
            <Tooltip content={d.all} wide>
                <span className="change">
                    <span className="was">{`${ASKED_SAME}: ${was}`}</span>
                    {d.line !== "" && <span className="now">{` · ${d.line}`}</span>}
                </span>
            </Tooltip>
        );
    }
    if (b.now === null) {
        return (
            <span className="change">
                <span className="was">{was}</span> → <span className="now">not read</span>
            </span>
        );
    }
    const parts = b.read.parts && b.nowParts ? diffParts(b.read.parts, b.nowParts) : null;
    if (parts ? parts.changes.length > 0 : b.now !== b.read.value || !sameHandle(b.nowGot, b.read.got)) {
        if (parts) {
            const d = diffText(parts);
            return (
                <Tooltip content={d.all} wide>
                    <span className="change now">{d.line}</span>
                </Tooltip>
            );
        }
        return (
            <span className="change">
                <span className="was">{was}</span> → <span className="now">{answer(b.now, b.nowGot)}</span>
            </span>
        );
    }
    const d = diffText(b.moved);
    return (
        <Tooltip content={d.all} wide>
            <span className="change">
                <span className="was">same answer</span>
                {d.line !== "" && <span className="now">{` · ${d.line}`}</span>}
            </span>
        </Tooltip>
    );
}

function wokeKey(w: Woke): string {
    return `${w.label}@${w.site ? `${String(w.site.file)}:${String(w.site.at)}` : ""}`;
}

/** Where `site` is in the program: its file and line. */
function placeOf(program: Compiled | null, site: Site): Place | null {
    const src = program?.sources[site.file];
    return src === undefined ? null : {file: site.file, line: lineOf(lineStarts(src), site.at)};
}

function where(program: Compiled | null, p: Place | null): string {
    if (!p) return "";
    const path = program?.files[p.file] ?? "?";
    return `${path.slice(path.lastIndexOf("/") + 1)}:${String(p.line + 1)}`;
}

export function WakeView({
    wake,
    why,
    slots,
    evals,
    program,
    open,
    onOpen,
    onGo,
}: {
    wake: TickWake | null;
    why: string | null;
    /** The badges the run has shown so far, each in its place (wake.ts `WakeSlot`). */
    slots: readonly WakeSlot[];
    evals: readonly Eval[];
    program: Compiled | null;
    /** The badges, their detail and the totals shown; else what woke the tick alone. */
    open: boolean;
    onOpen: (open: boolean) => void;
    onGo: (p: Place) => void;
}) {
    const reads = wake?.checked ?? null;
    return (
        <div className="bl-wake">
            <div className="bl-wake-top">
                {open ? (
                    <Badges wake={wake} why={why} slots={slots} program={program} onGo={onGo} />
                ) : (
                    <span className="bl-wake-status">{status(why, wake)}</span>
                )}
                <span className="bl-wake-n">
                    <span>
                        Reads <b>{reads ? reads.count : "–"}</b>/{reads?.most ?? MAX_READS}
                    </span>
                    <button
                        type="button"
                        className={open ? "on" : ""}
                        aria-expanded={open}
                        onClick={() => onOpen(!open)}
                    >
                        Woken by
                    </button>
                </span>
            </div>
            {open && <Totals evals={evals} most={reads?.most ?? wake?.then?.most ?? 0} program={program} onGo={onGo} />}
        </div>
    );
}

/** What woke the tick, in a word or a few: its reads that changed, the engine's reason, or that it was skipped. */
function status(why: string | null, wake: TickWake | null): string {
    if (why === null) return wake ? (skippedSame(why, wake) ? ASKED_SAME : "skipped") : "";
    const woke = wokeBy(why, wake).map((w) => w.label);
    const vars = why === "variables" && wake?.vars ? diffText(wake.vars).line : "";
    return vars === "" ? woke.join(", ") : `variables: ${vars}`;
}

/**
 * The run's badges, each where it came first, lit when it changed this tick, and under them the one hovered, picked
 * or else the first lit, in a line.
 */
function Badges({
    wake,
    why,
    slots,
    program,
    onGo,
}: {
    wake: TickWake | null;
    why: string | null;
    slots: readonly WakeSlot[];
    program: Compiled | null;
    onGo: (p: Place) => void;
}) {
    const shown = useMemo(() => (wake ? badges(wake) : []), [wake]);
    const reason = tickReason(why, wake);
    // A tick looked back on may show what the run no longer does: its badges after the run's.
    const order = useMemo(() => withSlots(slots, tickSlots(why, wake)), [slots, why, wake]);
    const of = useMemo(() => {
        const m = new Map<string, Badge[]>();
        for (const x of shown) {
            const k = slotOf(x).key;
            const l = m.get(k);
            if (l) l.push(x);
            else m.set(k, [x]);
        }
        return m;
    }, [shown]);
    const [hover, setHover] = useState<string | null>(null);
    const [picked, setPicked] = useState<string | null>(null);
    const isReason = (x: WakeSlot) => x.key === reasonSlot(x.label).key;
    const lit = (l: readonly Badge[] | undefined) => l?.find((x) => x.changed) ?? l?.[0] ?? null;
    const slot =
        order.find((x) => x.key === (hover ?? picked)) ??
        order.find((x) => (isReason(x) ? x.label === reason : of.get(x.key)?.some((b) => b.changed))) ??
        null;
    const group = slot ? of.get(slot.key) : undefined;
    const b = lit(group);
    const n = group?.reduce((t, x) => t + x.n, 0) ?? 0;
    const place = b ? placeOf(program, b.read.site) : null;
    const hovers = (x: WakeSlot) => ({
        onMouseEnter: () => setHover(x.key),
        onMouseLeave: () => setHover(null),
    });
    let detail: ReactNode = null;
    if (b) {
        detail = (
            <>
                <button type="button" className="at" onClick={() => place && onGo(place)}>
                    {where(program, place)}
                </button>
                <span className="what">
                    {badgeLabel(b)}
                    {n > 1 && <span className="bl-wake-x">×{n}</span>}
                </span>
                <Change b={b} />
            </>
        );
    } else if (slot) {
        const now = isReason(slot) && slot.label === reason;
        const vars = now && slot.label === "variables" && wake?.vars ? diffText(wake.vars) : null;
        detail = (
            <>
                <span className="at" />
                <span className="what">{slot.label}</span>
                {vars ? (
                    <Tooltip content={vars.all} wide>
                        <span className="change now">{vars.line}</span>
                    </Tooltip>
                ) : (
                    !now && <span className="change was">not this tick</span>
                )}
            </>
        );
    }
    return (
        <div className="bl-wake-open">
            <div className="bl-wake-row" role="group" aria-label="Reads">
                {order.map((x) => {
                    const l = of.get(x.key);
                    let state: string;
                    if (isReason(x)) state = x.label !== reason ? " off" : why === null ? " same" : " on";
                    else {
                        const changed = l?.filter((y) => y.changed) ?? [];
                        const same = changed.length > 0 && changed.every((y) => y.same);
                        state = l === undefined ? " off" : same ? " same" : changed.length > 0 ? " on" : "";
                    }
                    return (
                        <button
                            type="button"
                            key={x.key}
                            className={`bl-wake-b${state}${x.key === picked ? " picked" : ""}`}
                            {...hovers(x)}
                            onClick={() => {
                                setPicked(x.key === picked ? null : x.key);
                                const at = lit(l);
                                const p = at ? placeOf(program, at.read.site) : null;
                                if (p) onGo(p);
                            }}
                        >
                            {x.label}
                        </button>
                    );
                })}
            </div>
            <div className="bl-wake-detail">{detail}</div>
        </div>
    );
}

/** The reasons the ticks kept ran the script for, each with how many it woke it in; the most reads a run made. */
function Totals({
    evals,
    most,
    program,
    onGo,
}: {
    evals: readonly Eval[];
    /** The most reads a tick is skipped by. */
    most: number;
    program: Compiled | null;
    onGo: (p: Place) => void;
}) {
    // Each reason where it came first, counted again as the ticks go: none moves as the counts change.
    const [order, setOrder] = useState<readonly Woke[]>([]);
    const counts = useMemo(() => new Map(wokeCounts(evals).map((r) => [wokeKey(r), r])), [evals]);
    const fresh = [...counts.values()].filter((r) => !order.some((o) => wokeKey(o) === wokeKey(r)));
    if (fresh.length > 0) setOrder([...order, ...fresh]);
    const rows = [...order, ...fresh].map((r) => counts.get(wokeKey(r)) ?? {...r, ticks: 0});
    const read = evals.reduce((m, e) => Math.max(m, e.reads ?? 0), 0);
    const skipped = evals.filter((e) => e.why === null && !e.out && !e.same).length;
    const same = evals.filter((e) => e.same).length;
    return (
        <>
            <div className="bl-wake-most">
                Most reads a run <b>{read}</b>/{most}
            </div>
            <div className="bl-wake-totals">
                <table className="bl-quota-nums bl-prof-rows">
                    <thead>
                        <tr>
                            <th scope="col" className="num">
                                Ticks
                            </th>
                            <th scope="col">Woken by</th>
                            <th scope="col">Line</th>
                        </tr>
                    </thead>
                    <colgroup>
                        <col className="runs" />
                        <col className="what" />
                        <col className="at" />
                    </colgroup>
                    <tbody>
                        <tr className="sum">
                            <td className="runs">{skipped}</td>
                            <td className="what">skipped</td>
                            <td />
                        </tr>
                        <tr className="sum">
                            <td className="runs">{same}</td>
                            <td className="what">skipped, {ASKED_SAME}</td>
                            <td />
                        </tr>
                        {rows.map((r) => {
                            const p = r.site ? placeOf(program, r.site) : null;
                            return (
                                <tr key={wokeKey(r)} className={p ? "go" : ""} onClick={() => p && onGo(p)}>
                                    <td className="runs">{r.ticks}</td>
                                    <td className="what">{r.label}</td>
                                    <td className="at">{where(program, p)}</td>
                                </tr>
                            );
                        })}
                    </tbody>
                </table>
            </div>
        </>
    );
}

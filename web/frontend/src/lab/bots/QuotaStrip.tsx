import {memo, useState, type MouseEvent} from "react";
import {
    bars,
    bucket,
    CARRY,
    cpu,
    cpuText,
    KINDS,
    notches,
    scaleTop,
    spentIn,
    summary,
    USE_KEPT,
    type Kind,
    type TickUse,
} from "./game/cpu.ts";
import {BUDGET, EARN} from "./lang/costs.ts";

const NAMES: Record<Kind, string> = {
    interpreter: "Script",
    host: "Game calls",
    plan: "New route",
};
/** A tick's column, and the strip's height, in the drawing's units. */
const W = 4;
const H = 40;
/** The stub at the foot of a tick that took nothing. */
const IDLE = 1.5;

/** An amount in two cells, its number and its unit, so that a column of them lines up; a dash for none. */
function Amount({units}: {units: number | null}) {
    if (units === null)
        return (
            <>
                <td className="n">–</td>
                <td className="u" />
            </>
        );
    const c = cpu(units);
    return (
        <>
            <td className="n">{c.value}</td>
            <td className="u">{c.unit}</td>
        </>
    );
}

/** A tick's CPU by kind, and in all, as the hovered column's tip lists them. */
function TickTip({use, left}: {use: TickUse; left: number}) {
    return (
        // Beside its column, on the strip's side that has the room.
        <div
            className="ov-tip bl-quota-tip"
            style={{left: `${String(left * 100)}%`, translate: left > 0.5 ? "calc(-100% + 4px) 0" : "-4px 0"}}
        >
            <div className="tip-head">Tick {use.tick}</div>
            {use.skipped && <div className="bad">{use.out ? "Out of CPU" : "Skipped"}</div>}
            <table className="bl-quota-nums">
                <tbody>
                    {KINDS.map((k) => (
                        <tr key={k}>
                            <th scope="row">
                                <i className={`q-${k}`} />
                                {NAMES[k]}
                            </th>
                            <Amount units={use[k]} />
                        </tr>
                    ))}
                    <tr className="total">
                        <th scope="row">Spent</th>
                        <Amount units={spentIn(use)} />
                    </tr>
                </tbody>
            </table>
        </div>
    );
}

/**
 * A bot's CPU over its last ticks (game/cpu.ts): its bucket, how full of
 * what it holds at most, notched at each tick's earnings and as wide as the strip; each tick's CPU by kind as a stacked bar on a linear scale fitted to the ticks shown, its axis labelled, a line at the CPU a tick earns while the scale reaches it, a line on its own scale, from empty to full, at what each tick had to spend, a skipped tick marked through, one whose script did not run a stub at its foot, and
 * the numbers, the last tick's and the mean. What took it is on the code's lines
 * (CodePane). A tick's column hovered lists its CPU; clicked, it is `onPick`ed, and the numbers are the `pinned` tick's,
 * its column marked, while one is.
 */
export const QuotaStrip = memo(function QuotaStrip({
    uses,
    pinned = null,
    onPick,
    compact = false,
}: {
    uses: readonly TickUse[];
    /** The tick looked at, and what it took: kept once it is past the strip's ticks. */
    pinned?: TickUse | null;
    onPick?: (tick: number) => void;
    /** The totals alone, no row for each kind: no taller than the strip. */
    compact?: boolean;
}) {
    // The pointer's column: the tick under it changes as the strip moves on beneath it.
    const [hover, setHover] = useState<number | null>(null);
    const scale = scaleTop(uses);
    const drawn = bars(uses, scale);
    // What a tick earns, as a fraction of the strip from its top, while the scale reaches it.
    const earned = EARN <= scale ? 1 - EARN / scale : null;
    const s = summary(uses);
    const last = pinned ?? s.last;
    const x0 = (USE_KEPT - drawn.length) * W;
    // The column under the pointer, in the drawing's units: the strip's border and its stretch aside.
    const columnAt = (e: MouseEvent<SVGSVGElement>) => {
        const m = e.currentTarget.getScreenCTM();
        const x = m ? new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse()).x : 0;
        return Math.min(USE_KEPT - 1, Math.max(0, Math.floor((x + 0.5) / W)));
    };
    const tickAt = (col: number) => {
        const i = col - (USE_KEPT - drawn.length);
        return i < 0 ? undefined : uses[i];
    };
    const hovered = hover === null ? undefined : tickAt(hover);
    const hoveredAt = hovered ? uses.indexOf(hovered) : -1;
    const pinnedAt = pinned ? uses.findIndex((u) => u.tick === pinned.tick) : -1;
    const cap = last ? last.cap : CARRY;
    // Before its first tick: a new bot's own bucket is full, the pool empty.
    const saved = last ? last.saved : cap;
    return (
        <div className={`bl-quota${compact ? " compact" : ""}`}>
            <div className="bl-quota-now">
                <div className={`bl-bucket${last?.skipped ? " empty" : ""}`} key={last?.skipped ? last.tick : "bucket"}>
                    <div className="bl-bucket-head">
                        <span className="bl-quota-label">Bucket</span>
                        <table className="bl-quota-nums">
                            <tbody>
                                <tr>
                                    <Amount units={saved} />
                                    <td className="of">of {cpu(cap).value}</td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                    <span className="bl-bucket-bar" role="img" aria-label="CPU saved">
                        <b style={{width: `${String(bucket(saved, cap) * 100)}%`}} />
                        {notches(cap).map((at) => (
                            <i key={at} style={{left: `${String(at * 100)}%`}} />
                        ))}
                    </span>
                </div>
                <div className="bl-quota-chart">
                    <div className="bl-quota-axis" aria-hidden="true">
                        <span style={{top: 0}}>{cpuText(scale)}</span>
                        {earned !== null && earned > 0 && (
                            <span style={{top: `${String(earned * 100)}%`}}>{cpuText(EARN)}</span>
                        )}
                        <span style={{top: "100%"}}>0</span>
                    </div>
                    <div className="bl-quota-plot">
                        <svg
                            className={`bl-quota-strip${onPick ? " picks" : ""}`}
                            viewBox={`0 0 ${String(USE_KEPT * W)} ${String(H)}`}
                            preserveAspectRatio="none"
                            role="img"
                            aria-label="CPU by tick"
                            onMouseMove={(e) => setHover(columnAt(e))}
                            onMouseLeave={() => setHover(null)}
                            onClick={(e) => {
                                const u = tickAt(columnAt(e));
                                if (u && onPick) onPick(u.tick);
                            }}
                        >
                            {hoveredAt >= 0 && (
                                <rect className="hover" x={x0 + hoveredAt * W - 0.5} width={W} height={H} />
                            )}
                            {pinnedAt >= 0 && <rect className="pin" x={x0 + pinnedAt * W - 0.5} width={W} height={H} />}
                            {earned !== null && (
                                <line className="earned" x1={0} x2={USE_KEPT * W} y1={earned * H} y2={earned * H} />
                            )}
                            {drawn.map((b, i) => {
                                return (
                                    <g key={b.tick} data-tick={b.tick} transform={`translate(${String(x0 + i * W)} 0)`}>
                                        {b.skipped && (
                                            <rect className={b.out ? "sat" : "skipped"} width={W - 1} height={H} />
                                        )}
                                        {b.idle && (
                                            <rect
                                                className="idle"
                                                x={0.75}
                                                y={H - IDLE}
                                                width={W - 2.5}
                                                height={IDLE}
                                            />
                                        )}
                                        {b.parts.map((p) => (
                                            <rect
                                                key={p.kind}
                                                className={`q-${p.kind}`}
                                                y={H - p.to * H}
                                                width={W - 1}
                                                height={(p.to - p.from) * H}
                                            />
                                        ))}
                                        {b.over && <rect className="over" width={W - 1} height={2} />}
                                        {b.waited && <rect className="waited" y={H - 2} width={W - 1} height={2} />}
                                    </g>
                                );
                            })}
                            {drawn.length > 0 && (
                                <polyline
                                    className="had"
                                    points={drawn
                                        .map((b, i) => `${String(x0 + (i + 0.5) * W)},${String(H - b.had * H)}`)
                                        .join(" ")}
                                />
                            )}
                            {pinnedAt >= 0 && (
                                <rect className="pin-mark" x={x0 + pinnedAt * W - 0.5} width={W} height={H} />
                            )}
                        </svg>
                        {hovered && <TickTip use={hovered} left={(x0 + (hoveredAt + 0.5) * W) / (USE_KEPT * W)} />}
                    </div>
                    <div className="bl-quota-axis had" aria-hidden="true">
                        <span style={{top: 0}}>{cpuText(cap)}</span>
                        <span style={{top: "100%"}}>0</span>
                    </div>
                </div>
            </div>
            <table className="bl-quota-nums">
                <thead>
                    <tr>
                        <th scope="col">CPU</th>
                        <th scope="col" colSpan={2}>
                            Tick
                        </th>
                        <th scope="col" colSpan={2}>
                            Mean
                        </th>
                    </tr>
                </thead>
                <tbody>
                    {!compact &&
                        KINDS.map((k) => (
                            <tr key={k}>
                                <th scope="row">
                                    <i className={`q-${k}`} />
                                    {NAMES[k]}
                                </th>
                                <Amount units={last ? last[k] : null} />
                                <Amount units={s.ticks > 0 ? s.mean[k] : null} />
                            </tr>
                        ))}
                    <tr className="total">
                        <th scope="row">{compact ? "Spent" : `Spent of ${cpu(BUDGET).value}`}</th>
                        <Amount units={last ? spentIn(last) : null} />
                        <Amount units={s.ticks > 0 ? KINDS.reduce((n, k) => n + s.mean[k], 0) : null} />
                    </tr>
                    <tr className={s.skipped > 0 ? "bad" : ""}>
                        <th scope="row">
                            {!compact && <i className="skipped" />}
                            Out of CPU
                        </th>
                        <td className="n">{s.skipped}</td>
                        <td className="u" colSpan={3}>
                            of {s.ticks}
                        </td>
                    </tr>
                    {!compact && (
                        <tr>
                            <th scope="row">
                                <i className="waited" />
                                Routes waited
                            </th>
                            <td className="n">{s.waited}</td>
                            <td className="u" colSpan={3}>
                                of {s.ticks}
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
        </div>
    );
});

/** The strip's numbers in a line, for the diagnostics shut: what the last tick, or the one looked at, and the mean spent. */
export const QuotaLine = memo(function QuotaLine({
    uses,
    pinned = null,
}: {
    uses: readonly TickUse[];
    pinned?: TickUse | null;
}) {
    const s = summary(uses);
    const last = pinned ?? s.last;
    const text = (units: number | null) => {
        if (units === null) return "–";
        const c = cpu(units);
        return `${c.value} ${c.unit}`;
    };
    return (
        <span className="bl-quota-line">
            <span>
                Tick <b>{text(last ? spentIn(last) : null)}</b>
            </span>
            <span>
                Mean <b>{text(s.ticks > 0 ? KINDS.reduce((n, k) => n + s.mean[k], 0) : null)}</b>
            </span>
            {s.skipped > 0 && (
                <span className="bad">
                    Out of CPU <b>{s.skipped}</b>
                </span>
            )}
        </span>
    );
});

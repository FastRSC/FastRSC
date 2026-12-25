import {Tooltip} from "@rsc-map-renderer/world3d";
import {useEffect, useEffectEvent, useState} from "react";
import type {Tile} from "./walker.ts";
import type {RouteMark} from "./marks.ts";
import type {KnownRoute, RoutesAnswer} from "./routes.ts";

export type RouteEnd = "from" | "to";

/** What the panel has the world view draw: the route shown, the one hovered (dotted), and the marks. */
export interface RouteShown {
    route: Tile[] | null;
    hover: Tile[] | null;
    marks: RouteMark[];
}

/** The route hint whose state the panel plans for (its number, `LogLine.hint`), and its tick as the log shows it. */
export interface HintShown {
    n: number;
    when: string;
}

const at = (t: Tile) => `${String(t.x)}, ${String(t.y)}`;

/** A tile as typed, "x, y"; null for anything else. */
function tileOf(text: string): Tile | null {
    const m = /^\s*(\d+)\s*[, ]\s*(\d+)\s*$/.exec(text);
    return m ? {x: Number(m[1]), y: Number(m[2])} : null;
}

/** A trip's end as "x, y", typed over and taken on Enter or when left. */
function TileField({tile, onSet}: {tile: Tile | null; onSet: (t: Tile) => void}) {
    const [text, setText] = useState(() => (tile ? at(tile) : ""));
    const take = () => {
        const t = tileOf(text);
        if (t !== null) onSet(t);
        else setText(tile ? at(tile) : "");
    };
    return (
        <input
            className="bl-route-tile"
            value={text}
            placeholder="x, y"
            spellCheck={false}
            onChange={(e) => setText(e.target.value)}
            onBlur={take}
            onKeyDown={(e) => {
                if (e.key === "Enter") take();
            }}
        />
    );
}

/** The ends, and each transport numbered from 1 as the panel lists them: its entry (a cast has none), its landing. */
function marksOf(
    from: Tile | null,
    to: Tile | null,
    hops: readonly {entry: Tile | null; landing: Tile | null}[],
): RouteMark[] {
    const out: RouteMark[] = [];
    hops.forEach((h, i) => {
        if (h.entry) out.push({at: h.entry, kind: "entry", label: String(i + 1)});
        if (h.landing) out.push({at: h.landing, kind: "landing", label: ""});
    });
    if (from) out.push({at: from, kind: "from", label: "A"});
    if (to) out.push({at: to, kind: "to", label: "B"});
    return out;
}

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

/**
 * Every route the hosted world knows between two tiles, judged for the bot's own facts or a route hint's (`hint`), those
 * it may take first, and checked against the route its walk plans. The ends are picked on the world view (`picking`,
 * `onPick`); what it shows the view draws (`onShow`, `fit` to move the camera to the route), and a transport's name or
 * tile moves the camera there (`onGo`). `ask` is the world's worker's answer (bots/game/worker.ts, answer.ts).
 */
export function RoutePanel({
    from,
    to,
    hint,
    onLive,
    picking,
    onPick,
    onSet,
    onShow,
    onGo,
    onClose,
    ask,
}: {
    from: Tile | null;
    to: Tile | null;
    hint: HintShown | null;
    onLive: () => void;
    picking: RouteEnd | null;
    onPick: (end: RouteEnd | null) => void;
    onSet: (end: RouteEnd, tile: Tile) => void;
    onShow: (shown: RouteShown, fit: boolean) => void;
    onGo: (from: Tile | null, to: Tile) => void;
    onClose: () => void;
    ask: (from: Tile, to: Tile) => Promise<RoutesAnswer>;
}) {
    const end = (which: RouteEnd, tile: Tile | null) => (
        <div className="bl-route-end">
            <span className="bl-route-label">{which === "from" ? "From" : "To"}</span>
            <TileField key={tile ? at(tile) : ""} tile={tile} onSet={(t) => onSet(which, t)} />
            <button
                type="button"
                className={picking === which ? "on" : ""}
                onClick={() => onPick(picking === which ? null : which)}
            >
                {picking === which ? "Click the map" : "Pick"}
            </button>
        </div>
    );
    // The last answer, for the ask it answers: another ask's is not shown.
    const [answer, setAnswer] = useState<{ask: string; got: RoutesAnswer | null; failed: string | null} | null>(null);
    const asked = JSON.stringify([from, to, hint?.n ?? null]);
    // onShow and ask are the page's, posting to its view and its world: read as they are when the ends change.
    const begin = useEffectEvent((live: () => boolean) => {
        onShow({route: null, hover: null, marks: marksOf(from, to, [])}, false);
        if (from === null || to === null) return;
        ask(from, to).then(
            (got) => {
                if (live()) setAnswer({ask: asked, got, failed: null});
            },
            (e: unknown) => {
                if (live()) setAnswer({ask: asked, got: null, failed: errorText(e)});
            },
        );
    });
    useEffect(() => {
        let live = true;
        begin(() => live);
        return () => {
            live = false;
        };
    }, [asked]);
    const said = from === null || to === null ? "Pick both ends" : null;
    const shown = answer?.ask === asked ? answer : null;
    const state = shown?.got?.state ?? null;
    const coins = shown?.got?.coins ?? 0;
    return (
        <div className="bl-route" role="dialog" aria-label="Route">
            <div className="bl-route-head">
                <span>All routes</span>
                <button type="button" className="bl-route-close" aria-label="Close" onClick={onClose}>
                    ×
                </button>
            </div>
            {end("from", from)}
            {end("to", to)}
            {hint && (
                <div className="bl-route-hint">
                    <span>
                        State at {hint.when}
                        {state && `: ${String(coins)} coins, ${String(state.freeSlots)} free slots`}
                    </span>
                    <button type="button" onClick={onLive}>
                        Live
                    </button>
                </div>
            )}
            {said !== null || (shown?.failed ?? null) !== null ? (
                <div className="bl-route-out">
                    <p className="bl-route-said">{said ?? shown?.failed}</p>
                </div>
            ) : (
                <AllRoutes
                    got={shown?.got ?? null}
                    last={answer?.got ?? null}
                    from={from}
                    to={to}
                    onShow={onShow}
                    onGo={onGo}
                />
            )}
        </div>
    );
}

/**
 * Every route the hosted world knows between the ends, judged for the state, one drawn at a time: those it may take
 * first, then the rest, each lightest first. `last` stays listed, faded, while `got`, the answer to the ask now, comes.
 */
function AllRoutes({
    got,
    last,
    from,
    to,
    onShow,
    onGo,
}: {
    got: RoutesAnswer | null;
    last: RoutesAnswer | null;
    from: Tile | null;
    to: Tile | null;
    onShow: (shown: RouteShown, fit: boolean) => void;
    onGo: (from: Tile | null, to: Tile) => void;
}) {
    const busy = got === null;
    const answer = got ?? last;
    const all = answer?.all ?? null;
    const known = typeof all === "object" ? all : null;
    const routes = known?.routes.routes ?? [];
    const verdict = known?.verdict ?? null;
    const order = verdict?.order ?? [];
    const [selected, setSelected] = useState<number | null>(null);
    const [hovered, setHovered] = useState<number | "planned" | null>(null);
    // A new answer selects the route the state gets, else the first listed.
    const [seen, setSeen] = useState<RoutesAnswer | null>(null);
    if (got !== null && got !== seen) {
        setSeen(got);
        setSelected(verdict?.pick ?? order.at(0) ?? null);
        setHovered(null);
    }
    const sel = selected !== null ? routes.at(selected) : undefined;
    const planned = verdict?.planned ?? null;
    const hover = hovered === "planned" ? planned : hovered !== null ? routes.at(hovered) : undefined;
    // The camera moves to a route newly selected; a hover draws its route dotted beside it.
    // onShow is the page's, drawing on its view.
    const showSelected = useEffectEvent(() =>
        onShow({route: sel?.tiles ?? null, hover: null, marks: marksOf(from, to, sel?.transports ?? [])}, true),
    );
    const showHover = useEffectEvent(() => {
        const h = hover && hover !== sel ? hover.tiles : null;
        const marks = marksOf(from, to, (hovered === "planned" ? planned?.hops : sel?.transports) ?? []);
        onShow({route: sel?.tiles ?? null, hover: h, marks}, false);
    });
    useEffect(() => showSelected(), [sel, from, to]);
    useEffect(() => showHover(), [hover]);

    if (typeof all === "string")
        return (
            <div className="bl-route-out">
                <p className="bl-route-said">{all}</p>
            </div>
        );
    const pick = verdict?.pick ?? null;
    const completeTo = known?.routes.completeTo ?? null;
    const best = pick === null && order.length > 0 ? order[0] : null;
    // Ticks to a tenth where any route's are, so that they line up.
    const tenths = routes.some((r) => !Number.isInteger(r.ticks));
    const ticks = (t: number) => (tenths ? t.toFixed(1) : String(t));
    const go = (tile: Tile | null) =>
        tile && (
            <button type="button" className="bl-route-go" onClick={() => onGo(null, tile)}>
                {at(tile)}
            </button>
        );
    // The walks at either end: from the start to the first transport, from the last to the goal; the whole walk with
    // none.
    const firstHop = sel?.transports[0];
    const lastHop = sel?.transports.at(-1);
    const leg = (name: string, a: Tile, b: Tile) => (
        <li>
            <span className="bl-route-name">
                <button type="button" className="bl-route-go" onClick={() => onGo(a, b)}>
                    {name}
                </button>
            </span>
            <span className="bl-route-where">
                {go(a)} → {go(b)}
            </span>
        </li>
    );
    return (
        <div className={`bl-route-out${busy ? " busy" : ""}`} aria-live="polite" aria-busy={busy}>
            <p className="bl-route-sum">
                {known !== null && (
                    <>
                        <span>
                            {routes.length} {routes.length === 1 ? "route" : "routes"}
                            {known.routes.truncated &&
                                `, complete below weight ${completeTo === null ? "?" : String(completeTo)}`}
                        </span>
                        <span>{known.routes.ms.toFixed(0)} ms</span>
                        {verdict?.agrees === true && <span>planner agrees</span>}
                    </>
                )}
                {busy && <span className="bl-route-busy">Finding routes</span>}
            </p>
            {verdict?.agrees === false && (
                <p
                    className="bl-route-mismatch"
                    onMouseEnter={() => setHovered("planned")}
                    onMouseLeave={() => setHovered(null)}
                >
                    Planner mismatch: the bot gets{" "}
                    {planned
                        ? `a route of weight ${String(planned.weight)} (${String(planned.ticks)} ticks)`
                        : "no route"}
                    {pick !== null
                        ? `; route ${String(order.indexOf(pick) + 1)} weighs ${String(routes[pick].weight)}`
                        : completeTo !== null
                          ? `; no route listed fits, complete below ${String(completeTo)}`
                          : "; no route listed fits"}
                </p>
            )}
            {best !== null && <p className="bl-route-why">No route for this state</p>}
            {known !== null && routes.length === 0 && <p className="bl-route-said">No route</p>}
            {routes.length > 0 && (
                <div className="bl-routes" role="listbox" aria-label="Routes">
                    <div className="bl-routes-head" aria-hidden>
                        <span />
                        <span>ticks</span>
                        <span>coins</span>
                        <span>requirements</span>
                    </div>
                    {order.map((i, k) => (
                        <RouteRow
                            key={i}
                            number={k + 1}
                            route={routes[i]}
                            ticks={ticks(routes[i].ticks)}
                            picked={pick === i}
                            selected={selected === i}
                            onSelect={() => setSelected(i)}
                            onHover={(on) => setHovered(on ? i : null)}
                        />
                    ))}
                </div>
            )}
            {sel && from && to && (
                <ol className="bl-route-hops">
                    {leg("Start", from, firstHop ? (firstHop.entry ?? firstHop.landing ?? to) : to)}
                    {sel.transports.map((t, i) => {
                        const to = t.landing ?? t.entry;
                        return (
                            <li key={i}>
                                <span className="bl-route-name">
                                    {i + 1}{" "}
                                    {to ? (
                                        <button type="button" className="bl-route-go" onClick={() => onGo(t.entry, to)}>
                                            {t.name}
                                        </button>
                                    ) : (
                                        t.name
                                    )}
                                </span>
                                <span className="bl-route-where">
                                    {t.entry ? go(t.entry) : "cast"}
                                    {t.landing && <> → {go(t.landing)}</>}
                                </span>
                            </li>
                        );
                    })}
                    {lastHop && leg("End", lastHop.landing ?? lastHop.entry ?? from, to)}
                </ol>
            )}
        </div>
    );
}

/** A known route's line: its number, ticks and coins, and its needs, each marked met or not. */
function RouteRow({
    number,
    route,
    ticks,
    picked,
    selected,
    onSelect,
    onHover,
}: {
    number: number;
    route: KnownRoute;
    ticks: string;
    picked: boolean;
    selected: boolean;
    onSelect: () => void;
    onHover: (on: boolean) => void;
}) {
    const fares = route.fares
        .map((f) => `${f.transport} ${String(f.count)}${f.when === "true" ? "" : ` when ${f.when}`}`)
        .join("\n");
    // Its coins count each fare as if its condition holds.
    const conditional = route.fares.some((f) => f.when !== "true");
    const coins = (
        <span
            className={`bl-routes-num${conditional ? " when" : ""}${route.coins > 0 ? (route.coinsMet ? " met" : " unmet") : ""}`}
        >
            {route.coins}
        </span>
    );
    return (
        <div
            role="option"
            aria-selected={selected}
            tabIndex={0}
            className={`bl-routes-row${selected ? " sel" : ""}${picked ? " pick" : ""}${route.takes ? "" : " no"}`}
            onClick={onSelect}
            onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") onSelect();
            }}
            onMouseEnter={() => onHover(true)}
            onMouseLeave={() => onHover(false)}
        >
            <span className="bl-routes-n">{number}</span>
            <span className="bl-routes-num">{ticks}</span>
            {fares === "" ? (
                coins
            ) : (
                <Tooltip content={fares} wide>
                    {coins}
                </Tooltip>
            )}
            <span className="bl-routes-needs">
                {route.needs.map((n, k) => (
                    <Tooltip key={`n${String(k)}`} content={n.transports.join("\n")} wide>
                        <span className={`bl-chip ${n.met ? "met" : "unmet"}`}>{n.label}</span>
                    </Tooltip>
                ))}
            </span>
            {route.assumedOpen.length > 0 && (
                <span className="bl-routes-ignored">
                    ignored:{" "}
                    {route.assumedOpen.map((a, k) => (
                        <Tooltip key={`o${String(k)}`} content={a.transport}>
                            <span>
                                {k > 0 && ", "}
                                {a.label}
                            </span>
                        </Tooltip>
                    ))}
                </span>
            )}
        </div>
    );
}

import {
    memo,
    type KeyboardEvent,
    type MouseEvent,
    type ReactNode,
    type RefObject,
    useLayoutEffect,
    useRef,
    useState,
} from "react";
import type {ItemFacts} from "@rsc-map-renderer/livemap/ItemGrid.tsx";
import {StatsPanel, type StatsSkill} from "@rsc-map-renderer/livemap/StatsPanel.tsx";
import {statsLayout} from "@rsc-map-renderer/livemap/statsLayout.ts";
import type {WornSlot} from "@rsc-map-renderer/world3d/wornSlots.ts";
import {num} from "../home/numbers";
import type {Box, StaffEdit} from "../staff/api";
import {BOX_NAME, type EditCell, type Editor, Spawn, whole} from "./Edits";

/*
 * Edits entered where the value is shown: a number clicked turns into a field over it, in its place, its size and its
 * font, nothing around it moved; an item's cell clicked gets its amount over it and what can be done with it under it.
 * Each field and menu is laid over its wrapper (position: relative), never in the flow.
 */

/** What an open field covers, in the viewport's coordinates, and the element whose font it takes (none keeps its own). */
interface Spot {
    rect: DOMRect;
    font: Element | null;
}

/** `put` run on each render, and again as `wrap` resizes, the window resizes or anything scrolls. */
function usePlaced(wrap: HTMLElement, put: () => void) {
    const putRef = useRef(put);
    useLayoutEffect(() => {
        putRef.current = put;
        put();
    });
    useLayoutEffect(() => {
        const again = () => putRef.current();
        const seen = new ResizeObserver(again);
        seen.observe(wrap);
        window.addEventListener("scroll", again, true);
        window.addEventListener("resize", again);
        return () => {
            seen.disconnect();
            window.removeEventListener("scroll", again, true);
            window.removeEventListener("resize", again);
        };
    }, [wrap]);
}

/** The placings asked for since the last frame: each reads the layout, then hands back what it writes. */
let placing: Set<RefObject<() => () => void>> | null = null;

/**
 * `measure` run at the next frame with every other placing asked for by then, each once: all of them read the layout
 * before any writes, so the layout is worked out once for them all, not once for each.
 */
function placeSoon(measure: RefObject<() => () => void>) {
    if (placing === null) {
        const all = new Set<RefObject<() => () => void>>();
        placing = all;
        requestAnimationFrame(() => {
            placing = null;
            for (const write of [...all].map((m) => m.current())) write();
        });
    }
    placing.add(measure);
}

/** `rect` in the coordinates of `wrap`'s padding box, which its absolutely placed children are in. */
function within(wrap: HTMLElement, rect: DOMRect) {
    const w = wrap.getBoundingClientRect();
    return {left: rect.left - w.left - wrap.clientLeft, top: rect.top - w.top - wrap.clientTop};
}

const FONT = ["fontFamily", "fontSize", "fontWeight", "fontStyle", "lineHeight", "letterSpacing", "color"] as const;

type Done = (text: string | null, how: "enter" | "escape" | "blur") => void;

/**
 * A number's field over `locate`'s spot, focused with its text selected: Enter or leaving it is done with its text,
 * Escape with none, once; Enter waits while `accepts` refuses the text. Its text past the spot's width widens it. Focus
 * moving into `keep` is not leaving it. A phone offers its digits for it unless `words`.
 */
function Field({
    wrap,
    locate,
    label,
    value,
    onChange,
    onDone,
    className,
    accepts,
    keep,
    words,
}: {
    wrap: HTMLElement;
    locate: () => Spot | null;
    label: string;
    value: string;
    onChange: (v: string) => void;
    onDone: Done;
    className?: string;
    accepts?: (text: string) => boolean;
    keep?: RefObject<HTMLElement | null>;
    words?: boolean;
}) {
    const ref = useRef<HTMLInputElement>(null);
    const doneRef = useRef(false);
    const finish: Done = (text, how) => {
        if (doneRef.current) return;
        doneRef.current = true;
        onDone(text, how);
    };
    usePlaced(wrap, () => {
        const el = ref.current;
        if (!el) return;
        const spot = locate();
        el.style.visibility = spot ? "" : "hidden";
        if (!spot) return;
        const at = within(wrap, spot.rect);
        if (spot.font) {
            const cs = getComputedStyle(spot.font);
            for (const k of FONT) el.style[k] = cs[k];
        }
        el.style.left = `${at.left}px`;
        el.style.top = `${at.top}px`;
        el.style.height = `${spot.rect.height}px`;
        el.style.width = `${spot.rect.width}px`;
        if (el.scrollWidth > el.clientWidth) el.style.width = `${el.scrollWidth + 2}px`;
    });
    useLayoutEffect(() => {
        const el = ref.current;
        el?.focus({preventScroll: true});
        el?.select();
    }, []);
    return (
        <input
            ref={ref}
            className={"st-inplace-field" + (className ? " " + className : "")}
            aria-label={label}
            inputMode={words ? "text" : "numeric"}
            autoComplete="off"
            spellCheck={false}
            value={value}
            onChange={(e) => onChange(e.target.value)}
            onKeyDown={(e) => {
                if (e.key === "Enter") {
                    e.preventDefault();
                    if (!accepts || accepts(value)) finish(value, "enter");
                } else if (e.key === "Escape") {
                    e.preventDefault();
                    finish(null, "escape");
                }
            }}
            onBlur={(e) => {
                if (e.relatedTarget instanceof Node && keep?.current?.contains(e.relatedTarget)) return;
                finish(value, "blur");
            }}
        />
    );
}

/** The runs of digits in `el`'s text (`pattern`'s matches), each as a range over its text nodes. */
function numberRanges(el: Element, pattern = /\d+/g): Range[] {
    const texts: Text[] = [];
    const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) texts.push(n as Text);
    const at = (offset: number, end: boolean): [Text, number] => {
        let o = offset;
        for (const t of texts) {
            if (o < t.data.length || (end && o === t.data.length)) return [t, o];
            o -= t.data.length;
        }
        const last = texts[texts.length - 1];
        return [last, last.data.length];
    };
    return [
        ...texts
            .map((t) => t.data)
            .join("")
            .matchAll(pattern),
    ].map((m) => {
        const r = document.createRange();
        r.setStart(...at(m.index, false));
        r.setEnd(...at(m.index + m[0].length, true));
        return r;
    });
}

/** The index of the range nearest `x` across. */
function nearest(ranges: readonly Range[], x: number): number {
    let best = 0;
    let gap = Infinity;
    ranges.forEach((r, i) => {
        const b = r.getBoundingClientRect();
        const d = x < b.left ? b.left - x : x > b.right ? x - b.right : 0;
        if (d < gap) {
            gap = d;
            best = i;
        }
    });
    return best;
}

/**
 * A press target over `locate`'s spot that shows nothing, for a number on a line the panel makes no button of: a tap
 * near it would otherwise go to the nearest line that is one.
 */
function Hit({
    wrap,
    locate,
    label,
    onOpen,
}: {
    wrap: HTMLElement;
    locate: () => Spot | null;
    label: string;
    onOpen: () => void;
}) {
    const ref = useRef<HTMLSpanElement>(null);
    // It shows nothing, so it is placed with the frame's other placings, not at once.
    const measureRef = useRef<() => () => void>(() => () => undefined);
    usePlaced(wrap, () => {
        measureRef.current = () => {
            const el = ref.current;
            const spot = el ? locate() : null;
            const at = spot ? within(wrap, spot.rect) : null;
            return () => {
                if (!el) return;
                el.style.visibility = spot ? "" : "hidden";
                if (!spot || !at) return;
                el.style.left = `${at.left}px`;
                el.style.top = `${at.top}px`;
                el.style.width = `${spot.rect.width}px`;
                el.style.height = `${spot.rect.height}px`;
            };
        };
        placeSoon(measureRef);
    });
    return (
        <span
            ref={ref}
            className="st-inplace-hit"
            role="button"
            tabIndex={0}
            aria-label={label}
            onMouseDown={(e) => e.preventDefault()}
            onClick={onOpen}
            onKeyDown={(e) => {
                if (e.key !== "Enter") return;
                e.preventDefault();
                onOpen();
            }}
        />
    );
}

/** A number of the stats panel: its line (the panel grid's child) and which of the line's numbers. */
interface StatAt {
    line: number;
    run: number;
}

/**
 * The field open over the panel: a number of a line, or the shown skill's Total xp under the grid, its skill picked
 * while it is open where it was not (`picked`), so the panel keeps showing it.
 */
type Open = {kind: "line"; at: StatAt; value: string} | {kind: "xp"; skill: number; picked: boolean; value: string};

/** The panel's Total xp line under its grid. */
const totalXp = (wrap: HTMLElement | null) =>
    Array.from(wrap?.querySelector(".stats-overall")?.children ?? []).find((s) =>
        s.textContent.startsWith("Total xp:"),
    );

/** The whole experience a field takes: digits, grouped or not. */
const experienceTyped = (text: string): number | null => {
    const n = whole(text.replace(/,/g, ""));
    return n != null && n >= 0 && n <= Number.MAX_SAFE_INTEGER ? n : null;
};

/**
 * The stats tab ({@link StatsPanel}) the same in editing mode, its numbers editable where they are shown: a skill's
 * current level and its maximum where `stats`, and the Total xp of the skill shown under the grid (hovered, focused or
 * picked); the fatigue where `fatigue`. Quest points and fatigue are shown where the realm has them (null where not), as
 * the client shows them. A number clicked, or a skill's line given Enter (its current level), or the Total
 * xp line given Enter, is a field over it; Enter or leaving it stages the edit, Escape drops it.
 */
export const StatsEdit = memo(function StatsEdit({
    skills,
    names,
    questPoints,
    fatiguePercent,
    combatLevel,
    stats,
    fatigue: fatigueEditable,
    editor,
}: {
    skills: readonly StatsSkill[];
    names: readonly (string | null)[];
    questPoints: number | null;
    fatiguePercent: number | null;
    combatLevel: number;
    stats: boolean;
    fatigue: boolean;
    editor: Editor | null;
}) {
    const fatigue = fatigueEditable && fatiguePercent != null;
    const [wrap, setWrap] = useState<HTMLDivElement | null>(null);
    const [open, setOpen] = useState<Open | null>(null);
    const cells = statsLayout(skills.length, questPoints != null, fatiguePercent != null);
    const lines = () => wrap?.querySelector(".stats-grid")?.children ?? null;
    const editable = (line: number) => {
        const c = cells.at(line);
        return editor != null && ((c?.kind === "skill" && stats) || (c?.kind === "fatigue" && fatigue));
    };
    const valueAt = ({line, run}: StatAt): number | null => {
        const c = cells.at(line);
        if (c?.kind === "fatigue") return fatiguePercent;
        const k = c?.kind === "skill" ? skills.at(c.skill ?? 0) : undefined;
        return k ? (run === 0 ? k.level : k.maxLevel) : null;
    };
    const openAt = (at: StatAt) => {
        const v = valueAt(at);
        if (v != null) setOpen({kind: "line", at, value: String(v)});
    };
    const lineOf = (el: Element): number | null => {
        const line = el.closest(".stats-line");
        const all = lines();
        if (!line || !all) return null;
        const i = Array.prototype.indexOf.call(all, line);
        return i < 0 ? null : i;
    };
    const skillLine = (skill: number) =>
        lines()?.item(cells.findIndex((c) => c.kind === "skill" && c.skill === skill)) as
            HTMLElement | null | undefined;
    // The Total xp line under the grid, and the skill it is of: none while the panel shows the overall lines.
    const xpLine = (): {el: HTMLElement; skill: number} | null => {
        const all = lines();
        const on = all ? Array.prototype.findIndex.call(all, (l: Element) => l.classList.contains("on")) : -1;
        const c = on < 0 ? undefined : cells.at(on);
        const el = totalXp(wrap);
        return c?.kind === "skill" && el instanceof HTMLElement ? {el, skill: c.skill ?? 0} : null;
    };
    const xpEditable = editor != null && stats;
    // The Total xp line is no button of the panel's: it is made one here, for the keyboard to reach.
    useLayoutEffect(() => {
        const el = totalXp(wrap);
        if (!(el instanceof HTMLElement)) return;
        if (xpEditable) {
            el.tabIndex = 0;
            el.setAttribute("role", "button");
            el.classList.add("st-xp");
        } else {
            el.removeAttribute("tabindex");
            el.removeAttribute("role");
            el.classList.remove("st-xp");
        }
    });
    const openXp = () => {
        const x = xpLine();
        const k = x ? skills.at(x.skill) : undefined;
        if (!x || !k) return;
        const line = skillLine(x.skill);
        const picked = line != null && line.getAttribute("aria-pressed") !== "true";
        if (picked) line.click();
        setOpen({kind: "xp", skill: x.skill, picked, value: String(k.xp)});
    };
    const numberAt = (e: MouseEvent): {b: Element; line: number} | null => {
        const b = e.target instanceof Element ? e.target.closest(".stats-line b") : null;
        const line = b ? lineOf(b) : null;
        return b && line != null && editable(line) ? {b, line} : null;
    };
    const onXp = (e: MouseEvent | KeyboardEvent) => {
        const x = xpEditable ? xpLine() : null;
        return x != null && e.target instanceof Node && x.el.contains(e.target);
    };
    // The press on a number leaves the focus where it is: the line it is on would take it, and its blur would drop the
    // line's lines under the panel back to the overall ones; an open field stays open until the click takes it over.
    const onMouseDown = (e: MouseEvent) => {
        if (numberAt(e) || onXp(e)) e.preventDefault();
    };
    const onClick = (e: MouseEvent) => {
        if (onXp(e)) {
            e.stopPropagation();
            if (open?.kind === "xp") return;
            if (open) done(open, open.value, "blur");
            openXp();
            return;
        }
        const hit = numberAt(e);
        if (!hit) return;
        // The number's own click: the line's pick (the panel's) is left to the rest of the line.
        e.stopPropagation();
        const at = {line: hit.line, run: nearest(numberRanges(hit.b), e.clientX)};
        if (open?.kind === "line" && open.at.line === at.line && open.at.run === at.run) return;
        if (open) done(open, open.value, "blur");
        openAt(at);
    };
    const onKey = (e: KeyboardEvent) => {
        if (e.key !== "Enter") return;
        if (onXp(e)) {
            e.preventDefault();
            e.stopPropagation();
            openXp();
            return;
        }
        if (!(e.target instanceof Element) || !e.target.classList.contains("stats-skill")) return;
        const line = lineOf(e.target);
        if (line == null || !editable(line)) return;
        e.preventDefault();
        e.stopPropagation();
        openAt({line, run: 0});
    };
    const locate = (o: Open) => (): Spot | null => {
        if (o.kind === "xp") {
            const el = xpLine()?.el;
            const r = el ? numberRanges(el, /\d[\d,]*/g)[0] : undefined;
            return el && r ? {rect: r.getBoundingClientRect(), font: el} : null;
        }
        const b = lines()?.item(o.at.line)?.querySelector("b");
        const r = b ? numberRanges(b)[o.at.run] : undefined;
        return b && r ? {rect: r.getBoundingClientRect(), font: b} : null;
    };
    const done = (o: Open, text: string | null, how: string) => {
        setOpen(null);
        if (o.kind === "xp") {
            const line = skillLine(o.skill);
            if (how !== "blur") line?.focus({preventScroll: true});
            if (o.picked && line?.getAttribute("aria-pressed") === "true") line.click();
            const k = skills.at(o.skill);
            const n = text == null ? null : experienceTyped(text);
            if (n == null || !editor || !k || n === k.xp) return;
            editor.stage({
                edit: {kind: "xp", skill: o.skill, xp: n},
                what: `${names[o.skill] ?? `Skill ${o.skill}`} xp`,
                before: num(k.xp),
                after: num(n),
            });
            return;
        }
        const at = o.at;
        if (how !== "blur") (lines()?.item(at.line) as HTMLElement | null | undefined)?.focus({preventScroll: true});
        const n = text == null ? null : whole(text);
        const c = cells.at(at.line);
        if (n == null || !editor || n === valueAt(at)) return;
        if (c?.kind === "fatigue") {
            if (fatiguePercent != null && n >= 0 && n <= 100) stageFatigue(editor, fatiguePercent, n);
            return;
        }
        const i = c?.skill ?? 0;
        const k = skills.at(i);
        if (!k) return;
        const current = at.run === 0 ? n : k.level;
        const max = at.run === 1 ? n : k.maxLevel;
        editor.stage({
            edit: {kind: "stat", skill: i, current, max},
            what: names[i] ?? `Skill ${i}`,
            before: `${k.level}/${k.maxLevel}`,
            after: `${current}/${max}`,
        });
    };
    const on = editor != null;
    const fatigueAt = {line: cells.findIndex((c) => c.kind === "fatigue"), run: 0};
    return (
        <div
            ref={setWrap}
            className={"st-inplace" + (on && stats ? " st-edit-stats" : "") + (on && fatigue ? " st-edit-fatigue" : "")}
            onMouseDownCapture={on ? onMouseDown : undefined}
            onClickCapture={on ? onClick : undefined}
            onKeyDownCapture={on ? onKey : undefined}
        >
            <StatsPanel skills={skills} questPoints={questPoints} fatigue={fatiguePercent} combatLevel={combatLevel} />
            {wrap && on && fatigue && !(open?.kind === "line" && open.at.line === fatigueAt.line) && (
                <Hit
                    wrap={wrap}
                    locate={locate({kind: "line", at: fatigueAt, value: ""})}
                    label={`Fatigue ${fatiguePercent}`}
                    onOpen={() => {
                        if (open) done(open, open.value, "blur");
                        openAt(fatigueAt);
                    }}
                />
            )}
            {open && wrap && on && (
                <Field
                    key={open.kind === "xp" ? `xp/${open.skill}` : `${open.at.line}/${open.at.run}`}
                    wrap={wrap}
                    locate={locate(open)}
                    className="through"
                    label={
                        open.kind === "xp"
                            ? "Total xp"
                            : cells.at(open.at.line)?.kind === "fatigue"
                              ? "Fatigue"
                              : open.at.run === 0
                                ? "Level"
                                : "Max"
                    }
                    value={open.value}
                    accepts={open.kind === "xp" ? (t) => experienceTyped(t) != null : undefined}
                    onChange={(value) => setOpen({...open, value})}
                    onDone={(text, how) => done(open, text, how)}
                />
            )}
        </div>
    );
});

function stageFatigue(editor: Editor, percent: number, n: number) {
    editor.stage({edit: {kind: "fatigue", percent: n}, what: "Fatigue", before: `${percent}%`, after: `${n}%`});
}

/**
 * A value of the page's own text, editable where it is shown while `on`: clicked, or given Enter, it is a field over
 * itself holding `text`; `onText` takes what is typed and confirmed (Enter or leaving it) when it differs. `words` for
 * one that is more than a number.
 */
function InPlaceValue({
    text,
    label,
    on,
    onText,
    words,
}: {
    text: string;
    label: string;
    on: boolean;
    onText: (text: string) => void;
    words?: boolean;
}) {
    const [wrap, setWrap] = useState<HTMLSpanElement | null>(null);
    const [open, setOpen] = useState<string | null>(null);
    const shownRef = useRef<HTMLSpanElement>(null);
    const start = () => {
        if (open == null) setOpen(text);
    };
    return (
        <span
            ref={setWrap}
            className={"st-inplace st-inplace-num" + (on ? " on" : "")}
            role={on ? "button" : undefined}
            tabIndex={on ? 0 : undefined}
            aria-label={on ? `${label} ${text}` : undefined}
            onClick={on ? start : undefined}
            onKeyDown={
                on
                    ? (e) => {
                          if (e.key !== "Enter" || e.target !== e.currentTarget) return;
                          e.preventDefault();
                          start();
                      }
                    : undefined
            }
        >
            <span ref={shownRef}>{text}</span>
            {open != null && wrap && on && (
                <Field
                    wrap={wrap}
                    locate={() => {
                        const el = shownRef.current;
                        return el ? {rect: el.getBoundingClientRect(), font: el} : null;
                    }}
                    label={label}
                    value={open}
                    words={words}
                    onChange={setOpen}
                    onDone={(typed, how) => {
                        setOpen(null);
                        if (how !== "blur") wrap.focus({preventScroll: true});
                        if (typed != null && typed.trim() !== text) onText(typed);
                    }}
                />
            )}
        </span>
    );
}

/** What a value of a table's row is, opened in place ({@link RowsEdit}). */
export interface ValueAt {
    /** Which value it is, among the table's. */
    key: string;
    label: string;
    /** The field's text as it opens. */
    value: string;
    /** More than a number. */
    words?: boolean;
    /** Whether Enter takes the text; leaving the field with text it does not take drops it. */
    accepts?: (text: string) => boolean;
    /** The text typed, confirmed (Enter, or leaving the field) and different from what it opened with. */
    onText: (text: string) => void;
    /** What else can be done with it, in a menu under it, each closing it. */
    ops?: {label: string; ok: boolean; run: () => void; cls?: string}[];
}

/** A value opened in a table: the element shown for it and what it is. */
interface OpenValue {
    el: HTMLElement;
    at: ValueAt;
    text: string;
}

/**
 * A table's rows (`children`, given what opens a value and the key of the one open) whose values are edited where they
 * are shown while `on`: a value clicked, or given Enter, is a field over it, in its size and font, with its ops in a menu
 * under it; Enter or leaving it confirms the text, Escape drops it, and the focus goes back to the value. The field keeps
 * what is typed while the rows change under it.
 */
export function RowsEdit({
    on,
    children,
}: {
    on: boolean;
    children: (open: (el: HTMLElement, at: ValueAt) => void, openKey: string | null) => ReactNode;
}) {
    const [wrap, setWrap] = useState<HTMLDivElement | null>(null);
    const [open, setOpen] = useState<OpenValue | null>(null);
    const menuRef = useRef<HTMLDivElement>(null);
    const close = (back: boolean) => {
        if (back && open?.el.isConnected) open.el.focus({preventScroll: true});
        setOpen(null);
    };
    const spot = (): Spot | null =>
        open?.el.isConnected ? {rect: open.el.getBoundingClientRect(), font: open.el} : null;
    return (
        <div ref={setWrap} className="st-inplace st-rows-edit">
            {children(
                (el, at) => {
                    if (open?.at.key === at.key) return;
                    // The press leaves the focus in the open field: its text is confirmed here, as leaving it would.
                    const t = open?.text.trim();
                    if (open && t != null && t !== open.at.value && (!open.at.accepts || open.at.accepts(t))) {
                        open.at.onText(t);
                    }
                    setOpen({el, at, text: at.value});
                },
                on ? (open?.at.key ?? null) : null,
            )}
            {on && open && wrap && (
                <Field
                    key={open.at.key}
                    wrap={wrap}
                    locate={spot}
                    label={open.at.label}
                    value={open.text}
                    words={open.at.words}
                    keep={menuRef}
                    accepts={open.at.accepts}
                    onChange={(text) => setOpen({...open, text})}
                    onDone={(text, how) => {
                        close(how !== "blur");
                        const t = text?.trim();
                        if (t == null || t === open.at.value) return;
                        if (!open.at.accepts || open.at.accepts(t)) open.at.onText(t);
                    }}
                />
            )}
            {on && open && wrap && open.at.ops && (
                <ValueOps
                    key={`${open.at.key}/ops`}
                    wrap={wrap}
                    menuRef={menuRef}
                    under={spot}
                    at={open.at}
                    onClose={close}
                />
            )}
        </div>
    );
}

/** The ops of an open value in a menu under it: each run closes it, as does Escape or the focus leaving it. */
function ValueOps({
    wrap,
    menuRef,
    under,
    at,
    onClose,
}: {
    wrap: HTMLElement;
    menuRef: RefObject<HTMLDivElement | null>;
    under: () => Spot | null;
    at: ValueAt;
    onClose: (back: boolean) => void;
}) {
    usePlaced(wrap, () => placeMenu(menuRef.current, wrap, under()?.rect ?? null));
    return (
        <div
            ref={menuRef}
            className="st-inplace-menu"
            role="group"
            aria-label={at.label}
            onMouseDown={(e) => e.preventDefault()}
            onKeyDown={(e) => {
                if (e.key !== "Escape") return;
                e.preventDefault();
                onClose(true);
            }}
            onBlur={(e) => {
                const to = e.relatedTarget;
                if (
                    to instanceof Element &&
                    (menuRef.current?.contains(to) || to.classList.contains("st-inplace-field"))
                )
                    return;
                onClose(false);
            }}
        >
            {(at.ops ?? []).map((o) => (
                <button
                    key={o.label}
                    type="button"
                    className={"btn sm" + (o.cls ? " " + o.cls : "")}
                    disabled={!o.ok}
                    onClick={() => {
                        onClose(true);
                        o.run();
                    }}
                >
                    {o.label}
                </button>
            ))}
        </div>
    );
}

/**
 * A value of a table's row as {@link RowsEdit} opens it: `text` shown, a button over itself while `open` is given, which
 * it is handed with Enter or a click.
 */
export function RowValue({
    text,
    at,
    open,
    className,
}: {
    text: string;
    at: ValueAt;
    open: ((el: HTMLElement, at: ValueAt) => void) | null;
    className?: string;
}) {
    if (!open) return <span className={className}>{text}</span>;
    return (
        <span
            className={"st-inplace-num on" + (className ? " " + className : "")}
            role="button"
            tabIndex={0}
            aria-label={`${at.label} ${text}`}
            onMouseDown={(e) => e.preventDefault()}
            onClick={(e) => open(e.currentTarget, at)}
            onKeyDown={(e) => {
                if (e.key !== "Enter" || e.target !== e.currentTarget) return;
                e.preventDefault();
                open(e.currentTarget, at);
            }}
        >
            {text}
        </span>
    );
}

/** The fatigue in the header's facts, as raw and as the client's percent; the percent editable while `editor` is given. */
export function FatigueFact({fatigue, percent, editor}: {fatigue: number; percent: number; editor: Editor | null}) {
    return (
        <span className="num">
            {num(fatigue)} ·{" "}
            <InPlaceValue
                text={String(percent)}
                label="Fatigue"
                on={editor != null}
                onText={(t) => {
                    const n = whole(t);
                    if (editor && n != null && n >= 0 && n <= 100) stageFatigue(editor, percent, n);
                }}
            />
            %
        </span>
    );
}

const tileText = (x: number, y: number, floor: number) => `${x}, ${y}${floor > 0 ? ` · floor ${floor}` : ""}`;

/** A tile as the game names it: x, its row on its floor (y, 0 to 943) and the floor (0 to 3). */
export interface Tile {
    x: number;
    y: number;
    floor: number;
}

/** The character moved from `from` to `to` (the Tile fact's edit), staged for confirming; a tile off the floors is not. */
export function stageTile(editor: Editor, from: Tile, to: Tile) {
    if (!Number.isInteger(to.x) || !Number.isInteger(to.y) || !Number.isInteger(to.floor)) return;
    if (to.y < 0 || to.y >= 944 || to.floor < 0 || to.floor > 3) return;
    editor.stage({
        edit: {kind: "location", x: to.x, y: to.floor * 944 + to.y},
        what: "Tile",
        before: tileText(from.x, from.y, from.floor),
        after: tileText(to.x, to.y, to.floor),
    });
}

/**
 * The character's tile in the header's facts: x, y within its floor, and the floor; editable while `editor` is given as
 * the text shown, its numbers read in order, the floor kept where only two are typed.
 */
export function TileFact({x, y, floor, editor}: {x: number; y: number; floor: number; editor: Editor | null}) {
    const move = (t: string) => {
        const n = (t.match(/-?\d+/g) ?? []).map(Number);
        if (!editor || n.length < 2 || n.length > 3) return;
        const [nx, ny, nf = floor] = n;
        stageTile(editor, {x, y, floor}, {x: nx, y: ny, floor: nf});
    };
    return (
        <span className="num">
            <InPlaceValue text={tileText(x, y, floor)} label="Tile" on={editor != null} onText={move} words />
        </span>
    );
}

/**
 * A stack's amount over `locate`'s field spot and what can be done with it in a menu under its `under` box: set to the
 * amount (Enter, or leaving the field with it changed), remove that many, move that many between the inventory and the
 * bank, put an unworn wearable on (forced past its quest requirements with `force`), take a worn one off, or drop them
 * while the character is online. A worn item leaves its slot only by Unequip. Each op names the slot, the item and the
 * amount shown, so one of a slot that has changed since is refused.
 */
function ItemEdit({
    wrap,
    locate,
    box,
    cell,
    facts,
    online,
    force,
    editor,
    onClose,
}: {
    wrap: HTMLElement;
    locate: () => {field: Spot; under: DOMRect} | null;
    box: Box;
    cell: EditCell;
    facts: ItemFacts | undefined;
    online: boolean;
    force: boolean;
    editor: Editor;
    onClose: () => void;
}) {
    const [amount, setAmount] = useState(String(cell.amount));
    const [forced, setForced] = useState(false);
    const menuRef = useRef<HTMLDivElement>(null);
    const n = whole(amount);
    const c = cell;
    const name = (facts?.[String(c.item)]?.name ?? `Item ${c.item}`) + (c.noted ? " (noted)" : "");
    const base = {slot: c.slot, item: c.item, noted: c.noted, expected: c.amount};
    const stage = (edit: StaffEdit, after: string) => {
        editor.stage({edit, what: `${name} · ${BOX_NAME[box]} ${c.slot}`, before: num(c.amount), after});
        onClose();
    };
    const canSet = n != null && n >= 0 && n < c.amount;
    const some = n != null && n >= 1 && n <= c.amount;
    const set = () => n != null && stage({kind: "remove", from: box, ...base, amount: c.amount - n}, num(n));
    usePlaced(wrap, () => placeMenu(menuRef.current, wrap, locate()?.under ?? null));
    const ops: {label: string; ok: boolean; run: () => void; cls?: string}[] = [
        {label: "Set", ok: canSet, run: set, cls: "primary"},
        {
            label: "Remove",
            ok: some,
            run: () => n != null && stage({kind: "remove", from: box, ...base, amount: n}, num(c.amount - n)),
            cls: "danger",
        },
    ];
    if (box === "inventory") {
        ops.push({
            label: "To bank",
            ok: some,
            run: () =>
                n != null &&
                stage(
                    {kind: "move", from: "inventory", ...base, amount: n, to: "bank"},
                    `${num(c.amount - n)} · bank +${num(n)}`,
                ),
        });
    }
    if (box === "bank") {
        ops.push({
            label: "To inventory",
            ok: some,
            run: () =>
                n != null &&
                stage(
                    {kind: "move", from: "bank", ...base, amount: n, to: "inventory"},
                    `${num(c.amount - n)} · inventory +${num(n)}`,
                ),
        });
    }
    const wearable = box === "inventory" && !c.noted && c.worn !== true && facts?.[String(c.item)]?.wearable === true;
    if (wearable) {
        ops.push({
            label: "Equip",
            ok: true,
            run: () =>
                stage({kind: "equip", ...base, force: force && forced}, force && forced ? "worn · forced" : "worn"),
        });
    }
    if (box === "equipment" || (box === "inventory" && c.worn === true)) {
        ops.push({
            label: "Unequip",
            ok: true,
            run: () =>
                stage({kind: "unequip", from: box === "equipment" ? "equipment" : "inventory", ...base}, "not worn"),
        });
    }
    if (box === "inventory" && online) {
        ops.push({
            label: "Drop",
            ok: some,
            run: () =>
                n != null && stage({kind: "drop", ...base, amount: n}, `${num(c.amount - n)} · ground +${num(n)}`),
        });
    }
    return (
        <>
            <Field
                wrap={wrap}
                locate={() => locate()?.field ?? null}
                className="count"
                label="Amount"
                value={amount}
                onChange={setAmount}
                keep={menuRef}
                accepts={(text) => {
                    const t = whole(text);
                    return t != null && t >= 0 && t <= c.amount;
                }}
                onDone={(text) => {
                    if (text != null && canSet) set();
                    else onClose();
                }}
            />
            <div
                ref={menuRef}
                className="st-inplace-menu"
                role="group"
                aria-label={name}
                onMouseDown={(e) => e.preventDefault()}
                onBlur={(e) => {
                    const to = e.relatedTarget;
                    if (
                        to instanceof Element &&
                        (menuRef.current?.contains(to) || to.classList.contains("st-inplace-field"))
                    )
                        return;
                    onClose();
                }}
            >
                {ops.map((o) => (
                    <button
                        key={o.label}
                        type="button"
                        className={"btn sm" + (o.cls ? " " + o.cls : "")}
                        disabled={!o.ok}
                        onClick={o.run}
                    >
                        {o.label}
                    </button>
                ))}
                {wearable && force && (
                    <label className="st-check">
                        <input type="checkbox" checked={forced} onChange={(e) => setForced(e.target.checked)} />
                        Force
                    </label>
                )}
            </div>
        </>
    );
}

/** The bottom of what can be seen of `el`: the viewport's, or the nearest box it scrolls in. */
function seenBottom(el: HTMLElement): number {
    for (let p = el.parentElement; p; p = p.parentElement) {
        if (/auto|scroll|hidden|clip/.test(getComputedStyle(p).overflowY)) {
            return Math.min(innerHeight, p.getBoundingClientRect().bottom);
        }
    }
    return innerHeight;
}

/**
 * `menu` under `under`, inside `wrap`'s width, or over it where under it would be out of sight; hidden while there is
 * nothing to be under.
 */
function placeMenu(menu: HTMLElement | null, wrap: HTMLElement, under: DOMRect | null) {
    if (!menu) return;
    menu.style.visibility = under ? "" : "hidden";
    if (!under) return;
    const at = within(wrap, under);
    const h = menu.offsetHeight;
    const over = under.bottom + 4 + h > seenBottom(wrap) && under.top - 4 - h >= 0;
    menu.style.left = `${Math.max(0, Math.min(at.left, wrap.clientWidth - menu.offsetWidth))}px`;
    menu.style.top = `${over ? at.top - 4 - h : at.top + under.height + 4}px`;
}

/** A new stack's {@link Spawn} in a menu under an empty slot, its item's search focused; Escape or leaving it closes it. */
function SpawnMenu({
    wrap,
    under,
    to,
    facts,
    editor,
    onClose,
}: {
    wrap: HTMLElement;
    under: () => DOMRect | null;
    to: "inventory" | "bank";
    facts: ItemFacts | undefined;
    editor: Editor;
    onClose: () => void;
}) {
    const menuRef = useRef<HTMLDivElement>(null);
    usePlaced(wrap, () => placeMenu(menuRef.current, wrap, under()));
    useLayoutEffect(() => {
        menuRef.current?.querySelector("input")?.focus({preventScroll: true});
    }, []);
    return (
        <div
            ref={menuRef}
            className="st-inplace-menu st-inplace-spawn"
            role="group"
            aria-label="Spawn"
            tabIndex={-1}
            onKeyDown={(e) => e.key === "Escape" && onClose()}
            onBlur={(e) => {
                if (e.relatedTarget instanceof Node && menuRef.current?.contains(e.relatedTarget)) return;
                onClose();
            }}
        >
            <Spawn to={to} facts={facts} editor={editor} onStaged={onClose} />
        </div>
    );
}

/**
 * The height of the band over a slot's top that its amount's field takes: the stack count's line, whose font it takes
 * where the slot shows one.
 */
const COUNT_BAND = 18;

/** A stack's cell `el`, opened: the band over its top for its amount's field, where its count is, and under it its ops. */
const cellSpot = (el: HTMLElement) => (): {field: Spot; under: DOMRect} | null => {
    if (!el.isConnected) return null;
    const r = el.getBoundingClientRect();
    const band = new DOMRect(r.x, r.y, r.width, Math.min(COUNT_BAND, r.height));
    return {field: {rect: band, font: el.querySelector(".slot-count")}, under: r};
};

/** A stack's cell opened in a box, and its stack in it. */
interface OpenCell {
    el: HTMLElement;
    box: Box;
    cell: EditCell;
}

/**
 * The open stack's amount and ops over its cell ({@link ItemEdit}); closed, the focus goes back to the cell where it was
 * in the edit.
 */
function CellEdit({
    wrap,
    open,
    facts,
    online,
    force,
    editor,
    onClose,
}: {
    wrap: HTMLElement;
    open: OpenCell;
    facts: ItemFacts | undefined;
    online: boolean;
    force: boolean;
    editor: Editor;
    onClose: () => void;
}) {
    return (
        <ItemEdit
            key={`${open.box}/${open.cell.slot}/${open.cell.item}/${open.cell.amount}`}
            wrap={wrap}
            locate={cellSpot(open.el)}
            box={open.box}
            cell={open.cell}
            facts={facts}
            online={online}
            force={force}
            editor={editor}
            onClose={() => {
                if (document.activeElement && wrap.contains(document.activeElement))
                    open.el.focus({preventScroll: true});
                onClose();
            }}
        />
    );
}

/**
 * An item grid of the game's (`children`, given what opens a stack's cell: the inventory's or the bank's) the same in
 * editing mode: while `editor` is given, a stack's cell clicked, or given Enter, opens its amount over the cell's top,
 * where the count is, and its ops under it ({@link CellEdit}); with `spawn`, an empty slot clicked opens a new stack's
 * search under it. `cellAt` names the stack of a cell's `data-slot`.
 */
export const GridEdit = memo(function GridEdit({
    box,
    cellAt,
    facts,
    online,
    force = false,
    editor,
    spawn,
    children,
}: {
    box: "inventory" | "bank";
    cellAt: (slot: number) => EditCell | null;
    facts: ItemFacts | undefined;
    online: boolean;
    /** Whether the viewer may force an equip past its quest requirements (`force_equip`). */
    force?: boolean;
    editor: Editor | null;
    spawn: boolean;
    children: (open: ((e: MouseEvent<HTMLElement>) => void) | undefined) => ReactNode;
}) {
    const [wrap, setWrap] = useState<HTMLDivElement | null>(null);
    const [open, setOpen] = useState<OpenCell | null>(null);
    const [spawning, setSpawning] = useState<HTMLElement | null>(null);
    const openCell = (e: MouseEvent<HTMLElement>) => {
        const el = e.currentTarget;
        const cell = cellAt(Number(el.dataset.slot));
        if (!cell) return;
        setSpawning(null);
        setOpen({el, box, cell});
    };
    const onEmptyClick = (e: MouseEvent) => {
        const slot = e.target instanceof Element ? e.target.closest<HTMLElement>(".slot-grid > .slot.slot-none") : null;
        if (!slot || !wrap?.contains(slot)) return;
        e.stopPropagation();
        setOpen(null);
        setSpawning(slot);
    };
    return (
        <div
            ref={setWrap}
            className={"st-inplace st-grid-edit" + (editor ? " on" : "") + (editor && spawn ? " spawn" : "")}
            onClickCapture={editor && spawn ? onEmptyClick : undefined}
        >
            {children(editor ? openCell : undefined)}
            {spawning && wrap && editor && (
                <SpawnMenu
                    wrap={wrap}
                    under={() => (spawning.isConnected ? spawning.getBoundingClientRect() : null)}
                    to={box}
                    facts={facts}
                    editor={editor}
                    onClose={() => setSpawning(null)}
                />
            )}
            {open && wrap && editor && (
                <CellEdit
                    wrap={wrap}
                    open={open}
                    facts={facts}
                    online={online}
                    force={force}
                    editor={editor}
                    onClose={() => setOpen(null)}
                />
            )}
        </div>
    );
});

/** The inventory's stack of a cell's slot: the grid lays them out in order. */
export const packCellAt = (cells: readonly EditCell[]) => (slot: number) => cells[slot] ?? null;

/** The bank's stack of a cell's slot. */
export const bankCellAt =
    (bank: readonly {slot: number; id: number; amount: number}[]) =>
    (slot: number): EditCell | null => {
        const s = bank.find((b) => b.slot === slot);
        return s ? {slot: s.slot, item: s.id, amount: s.amount, noted: false} : null;
    };

/**
 * The paper doll (`children`, given what opens a slot) the same in editing mode: while `editor` is given, a worn item's
 * slot clicked, or given Enter, opens its amount over the slot's top and its ops under it, as a grid's stack does
 * ({@link CellEdit}). `wornAt` names the stack a slot shows and the container it is in.
 */
export const DollEdit = memo(function DollEdit({
    wornAt,
    facts,
    online,
    force = false,
    editor,
    children,
}: {
    wornAt: (slot: WornSlot) => {box: Box; cell: EditCell} | null;
    facts: ItemFacts | undefined;
    online: boolean;
    /** As {@link GridEdit}'s: what a menu it opens offers under `force_equip`. */
    force?: boolean;
    editor: Editor | null;
    children: (open: ((e: MouseEvent<HTMLElement>, slot: WornSlot) => void) | undefined) => ReactNode;
}) {
    const [wrap, setWrap] = useState<HTMLDivElement | null>(null);
    const [open, setOpen] = useState<OpenCell | null>(null);
    const openSlot = (e: MouseEvent<HTMLElement>, slot: WornSlot) => {
        const at = wornAt(slot);
        if (at) setOpen({el: e.currentTarget, ...at});
    };
    return (
        <div ref={setWrap} className={"st-inplace st-doll-edit" + (editor ? " on" : "")}>
            {children(editor ? openSlot : undefined)}
            {open && wrap && editor && (
                <CellEdit
                    wrap={wrap}
                    open={open}
                    facts={facts}
                    online={online}
                    force={force}
                    editor={editor}
                    onClose={() => setOpen(null)}
                />
            )}
        </div>
    );
});

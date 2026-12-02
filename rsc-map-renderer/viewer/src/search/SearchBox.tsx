import {useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject} from "react";
import {createPortal} from "react-dom";
import type {NpcSpawnInfo} from "../api";
import type {SearchMarks} from "./searchOverlay";
import {viewportHeight} from "../viewportHeight";
import {
    FLOOR_NAME,
    FLOOR_TILES,
    newArea,
    npcEntries,
    placeEntries,
    queryKey,
    search,
    type SearchEntry,
    type SearchGroup,
} from "./worldSearch";
import {ClearableInput} from "../ui/ClearableInput";
import {Tooltip} from "../ui/Tooltip";
import "./search.css";

// How long the text must sit still before it is reported, and the matches before they are outlined:
// outlining a query typed past is wasted, and one letter can outline thousands of tiles.
const REPORT_AFTER_MS = 400;
const OUTLINE_AFTER_MS = 150;

// Every line's height, taller under a finger, held to it in search.css.
const LINE_PX = matchMedia("(pointer: coarse)").matches ? 36 : 20;
const OVERSCAN = 12;
// A pointed group lights its entries only up to this many.
const LIGHT_GROUP_MAX = 1000;

const FLOOR_TAG = ["", "F1", "F2", "UG"];
const floorOf = (z: number) => Math.floor(z / FLOOR_TILES);

// A list line the cursor can stand on; the cursor holds its `key`, so it keeps its place as the list grows.
type Item =
    | {type: "group"; key: string; group: SearchGroup; open: boolean}
    | {type: "row"; key: string; entry: SearchEntry; area: boolean};

/**
 * `onGo` takes the camera to an entry. `onMarks` receives what the world should show each time it
 * changes. `onTextSettled` and `onExactChange` report the text, once settled, and the exact toggle.
 */
interface Props {
    spawns: readonly NpcSpawnInfo[];
    onGo: (entry: SearchEntry) => void;
    onMarks: (marks: SearchMarks) => void;
    initialText?: string;
    initialExact?: boolean;
    onExactChange?: (exact: boolean) => void;
    onTextSettled?: (text: string) => void;
    /** Entries of the host's own, such as live players, searched with the rest; keep its identity while unchanged. */
    extra?: readonly SearchEntry[];
    /** Which entries may be listed; all, without it. Keep its identity while unchanged. */
    keep?: (entry: SearchEntry) => boolean;
    /**
     * An NPC entry's detail, in place of its server index, and the marks' labels without ids or indices: for a viewer
     * those mean nothing to. Keep its identity while unchanged.
     */
    npcDetail?: (spawn: NpcSpawnInfo) => string;
    /**
     * Where the results are drawn: under the field without it; in this element when given; nowhere when null, as while
     * the host's slot shows something else.
     */
    resultsHost?: HTMLElement | null;
    /** Told whether the field has a query to list, whenever that changes. */
    onQueryChange?: (hasQuery: boolean) => void;
    /** Told when the field takes focus. */
    onFocus?: () => void;
    placeholder?: string;
    /** Said when nothing matches, after "No matches for “…”." */
    emptyHint?: string;
    /** The field's input, for a host's shortcut to focus it. */
    inputRef?: RefObject<HTMLInputElement | null>;
    /** Asked first on Escape in the field: true when the host took the key (its selection cleared), the query kept. */
    onEscape?: () => boolean;
    /** The key of what is selected (`npc:<index>`, `pl:<index>`): its row, where listed, is marked. */
    selectedKey?: string | null;
}

/**
 * A search box over every NPC spawn, transport and placed object. Matches are listed in groups,
 * pointing at a row or group lights it in the world, and clicking a row goes there. Transports and
 * objects are fetched on first focus, or at once when it opens with text.
 */
export function SearchBox({
    spawns,
    onGo,
    onMarks,
    initialText = "",
    onTextSettled,
    initialExact = false,
    onExactChange,
    extra = NO_ENTRIES,
    keep,
    npcDetail,
    resultsHost,
    onQueryChange,
    onFocus,
    placeholder = "Search…",
    emptyHint,
    inputRef,
    onEscape,
    selectedKey,
}: Props) {
    const [text, setText] = useState(initialText);
    const [exact, setExact] = useState(initialExact);
    const toggleExact = () => {
        setExact(!exact);
        onExactChange?.(!exact);
    };
    const [wanted, setWanted] = useState(initialText !== "");
    const settledRef = useRef(initialText);
    useEffect(() => {
        if (!onTextSettled || text === settledRef.current) return;
        const t = setTimeout(() => {
            settledRef.current = text;
            onTextSettled(text);
        }, REPORT_AFTER_MS);
        return () => clearTimeout(t);
    }, [text, onTextSettled]);
    const [places, setPlaces] = useState<SearchEntry[] | null>(null);
    useEffect(() => {
        if (!wanted) return;
        let alive = true;
        placeEntries().then(
            (list) => alive && setPlaces(list),
            (e: unknown) => {
                console.warn("[search] places:", e);
                if (alive) setPlaces([]);
            },
        );
        return () => {
            alive = false;
        };
    }, [wanted]);
    const npcs = useMemo(() => npcEntries(spawns, npcDetail), [spawns, npcDetail]);
    const index = useMemo(() => {
        const all = [...npcs, ...(places ?? []), ...extra];
        return keep ? all.filter(keep) : all;
    }, [npcs, places, extra, keep]);
    const groups = useMemo(() => search(index, text, exact), [index, text, exact]);
    const total = useMemo(() => groups.reduce((n, g) => n + g.entries.length, 0), [groups]);

    // The collapsed groups and the cursor are stamped with the query they belong to, so a new query
    // starts with its own defaults.
    const q = queryKey(text, exact);
    const [collapsed, setCollapsed] = useState<{q: string; keys: ReadonlySet<string>}>({q: "", keys: NO_KEYS});
    const [cursor, setCursor] = useState<{q: string; key: string} | null>(null);
    const shut = collapsed.q === q ? collapsed.keys : NO_KEYS;

    const items = useMemo(() => {
        const out: Item[] = [];
        for (const group of groups) {
            const open = !shut.has(group.key);
            out.push({type: "group", key: group.key, group, open});
            if (!open) continue;
            group.entries.forEach((entry, k) => {
                const area = k > 0 && newArea(group.entries[k - 1], entry);
                out.push({type: "row", key: entry.key, entry, area});
            });
        }
        return out;
    }, [groups, shut]);

    const at = cursor?.q === q ? items.findIndex((item) => item.key === cursor.key) : -1;
    const pointed: Item | null = at >= 0 ? items[at] : null;
    const matches = useMemo(() => groups.flatMap((g) => g.entries), [groups]);
    const lit = useMemo(
        () =>
            pointed?.type === "row"
                ? [pointed.entry]
                : pointed && pointed.group.entries.length <= LIGHT_GROUP_MAX
                  ? pointed.group.entries
                  : NO_ENTRIES,
        [pointed],
    );
    const [settled, setSettled] = useState<readonly SearchEntry[]>(NO_ENTRIES);
    useEffect(() => {
        const t = setTimeout(() => setSettled(matches), OUTLINE_AFTER_MS);
        return () => clearTimeout(t);
    }, [matches]);
    // No outlines until the matches settle, rather than an older query's.
    const outlined = settled === matches ? matches : NO_ENTRIES;
    const plain = npcDetail != null;
    useEffect(() => onMarks({matches: outlined, lit, plain}), [outlined, lit, plain, onMarks]);

    const listRef = useRef<HTMLDivElement>(null);
    const point = (i: number) => {
        setCursor({q, key: items[i].key});
        const list = listRef.current;
        if (!list) return;
        // By the line's index, since the line may not be drawn yet.
        const top = i * LINE_PX;
        if (top < list.scrollTop) list.scrollTop = top;
        else if (top + LINE_PX > list.scrollTop + list.clientHeight) list.scrollTop = top + LINE_PX - list.clientHeight;
    };
    const activate = (item: Item) => {
        if (item.type === "row") {
            onGo(item.entry);
            return;
        }
        const keys = new Set(shut);
        if (!keys.delete(item.group.key)) keys.add(item.group.key);
        setCollapsed({q, keys});
    };
    const hover = (item: Item) => {
        // On mouse move, not enter: rows sliding under a resting mouse while the keys scroll must not take the cursor.
        if (cursor?.q !== q || cursor.key !== item.key) setCursor({q, key: item.key});
    };
    const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            if (items.length === 0) return;
            const step = e.key === "ArrowDown" ? 1 : -1;
            point(at < 0 ? (step > 0 ? 0 : items.length - 1) : (at + step + items.length) % items.length);
        } else if (e.key === "Enter") {
            if (pointed) activate(pointed);
            else if (items.length > 0) activate(items.find((i) => i.type === "row") ?? items[0]);
        } else if (e.key === "Escape") {
            if (onEscape?.()) e.stopPropagation();
            else if (text) setText("");
            else e.currentTarget.blur();
        }
    };

    const line = (item: Item, i: number) => {
        const style = {top: i * LINE_PX};
        return item.type === "group" ? (
            <div
                key={item.key}
                style={style}
                className={"wsearch-group" + (i === at ? " pointed" : "")}
                onMouseMove={() => hover(item)}
                onClick={() => activate(item)}
            >
                <span className="wsearch-caret">{item.open ? "▾" : "▸"}</span>
                <span className={"wsearch-kind " + item.group.kind}>{item.group.kind}</span>
                <span className="wsearch-title">
                    {item.group.title}
                    {item.group.defId != null && <span className="wsearch-id"> ({item.group.defId})</span>}
                </span>
                <span className="wsearch-count">{item.group.entries.length}</span>
            </div>
        ) : (
            <div
                key={item.key}
                style={style}
                className={
                    "wsearch-row" +
                    (i === at ? " pointed" : "") +
                    (item.area ? " area" : "") +
                    (item.entry.key === selectedKey ? " selected" : "")
                }
                onMouseMove={() => hover(item)}
                onClick={() => activate(item)}
            >
                <span className="wsearch-detail">{item.entry.detail}</span>
                {floorOf(item.entry.z) > 0 && (
                    <Tooltip content={FLOOR_NAME[floorOf(item.entry.z)]}>
                        <span className="wsearch-floor">{FLOOR_TAG[floorOf(item.entry.z)]}</span>
                    </Tooltip>
                )}
                <span className="wsearch-at">
                    {item.entry.x}, {item.entry.z}
                </span>
            </div>
        );
    };

    const query = text.trim();
    const hasQuery = query !== "";
    useEffect(() => onQueryChange?.(hasQuery), [hasQuery, onQueryChange]);
    const results = hasQuery && (
        <div className="wsearch-results" onMouseLeave={() => setCursor(null)}>
            <div className="wsearch-summary">
                {total === 0
                    ? `No matches for “${query}”.${emptyHint ? ` ${emptyHint}` : ""}`
                    : `${total} ${total === 1 ? "match" : "matches"}`}
                {wanted && !places && <span className="wsearch-loading"> · loading objects…</span>}
            </div>
            {/* Remounted per query, so a new query starts at the top. */}
            <Lines key={q} items={items} listRef={listRef} render={line} />
        </div>
    );
    return (
        <div className="wsearch">
            <div className="wsearch-field">
                <ClearableInput
                    ref={inputRef}
                    // onKeyDown clears on Escape itself, once the host has passed on it.
                    escapeClears={false}
                    type="text"
                    role="combobox"
                    aria-expanded={hasQuery}
                    aria-label="Search"
                    placeholder={placeholder}
                    spellCheck={false}
                    value={text}
                    onFocus={() => {
                        setWanted(true);
                        onFocus?.();
                    }}
                    onChange={(e) => setText(e.target.value)}
                    onKeyDown={onKeyDown}
                />
                <Tooltip content="Exact names">
                    <button
                        aria-label="Exact names"
                        type="button"
                        className={"wsearch-exact" + (exact ? " on" : "")}
                        aria-pressed={exact}
                        // Keeps focus in the input, so the next Enter is the search's.
                        onMouseDown={(e) => e.preventDefault()}
                        onClick={toggleExact}
                    >
                        =
                    </button>
                </Tooltip>
            </div>
            {resultsHost === undefined ? results : resultsHost && results && createPortal(results, resultsHost)}
        </div>
    );
}

// Draws only the lines in view, each placed by its index.
function Lines({
    items,
    listRef,
    render,
}: {
    items: readonly Item[];
    listRef: RefObject<HTMLDivElement | null>;
    render: (item: Item, i: number) => ReactNode;
}) {
    const [scrollTop, setScrollTop] = useState(0);
    const [viewH, setViewH] = useState(viewportHeight);
    useEffect(() => {
        const resized = () => setViewH(viewportHeight());
        window.addEventListener("resize", resized);
        // A phone's keyboard resizes only the visual viewport.
        window.visualViewport?.addEventListener("resize", resized);
        return () => {
            window.removeEventListener("resize", resized);
            window.visualViewport?.removeEventListener("resize", resized);
        };
    }, []);
    const first = Math.max(0, Math.floor(scrollTop / LINE_PX) - OVERSCAN);
    const last = Math.min(items.length, Math.ceil((scrollTop + viewH) / LINE_PX) + OVERSCAN);
    return (
        <div className="wsearch-list" ref={listRef} onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}>
            <div style={{position: "relative", height: items.length * LINE_PX}}>
                {items.slice(first, last).map((item, k) => render(item, first + k))}
            </div>
        </div>
    );
}

const NO_KEYS: ReadonlySet<string> = new Set();
const NO_ENTRIES: readonly SearchEntry[] = [];

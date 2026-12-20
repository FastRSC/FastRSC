import {memo, useCallback, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore} from "react";
import {stripRscMarkup} from "@rsc-map-renderer/world3d";
import {
    BottomRows,
    ChatEmpty,
    ChatFrame,
    type ChatTab,
    dayKey,
    DaySeparator,
    hhmmss,
    noop,
    RowMenu,
    RscText,
    useToday,
} from "@rsc-map-renderer/livemap";
import type {ChatFeed, ChatLines} from "./chatFeed";
import type {WorldChatLine} from "./worldApi";

const KINDS = [null, "public", "private", "clan", "global"] as const;
const TABS: readonly ChatTab[] = [
    {label: "All"},
    {label: "Public"},
    {label: "Private"},
    {label: "Clan"},
    {label: "Global"},
];
const LOCAL_KEY = "fastrsc-map.chat-local";
const FOLDED_KEY = "fastrsc-map.chat-folded";
const NO_HEARERS: string[] = [];
// A line's and a day's rule's heights before they are drawn: a line on one row, the rule's 12px and its margins.
const LINE_PX = 12;
const DAY_PX = 18;

type Item = {key: string; line: WorldChatLine; day?: undefined} | {key: string; day: string; line?: undefined};

const days = new WeakMap<WorldChatLine, string>();

function dayOf(l: WorldChatLine): string {
    let d = days.get(l);
    if (d === undefined) days.set(l, (d = dayKey(l.at)));
    return d;
}

/** The lines as the box lists them: a day's rule before each day's first line, and after them all, today's. */
function withDayRules(lines: readonly WorldChatLine[], today: string): Item[] {
    const out: Item[] = [];
    let day = "";
    let latest = "";
    for (const l of lines) {
        const d = dayOf(l);
        if (d !== day) {
            day = d;
            if (day > latest) latest = day;
            out.push({key: `d${l.seq}`, day});
        }
        out.push({key: String(l.seq), line: l});
    }
    if (out.length > 0 && latest < today) out.push({key: "today", day: today});
    return out;
}

function sender(l: WorldChatLine): string {
    switch (l.kind) {
        case "global":
            return `@cya@Global$@ora@[@gre@${l.from}@ora@]`;
        case "clan":
            return `@ora@[${l.to ?? "clan"}] @whi@${l.from}`;
        case "private":
            return `@cya@${l.from}`;
        default:
            return `@yel@${l.from}`;
    }
}

function body(l: WorldChatLine): string {
    switch (l.kind) {
        case "global":
            return `@ora@: @cya@${l.text}`;
        case "clan":
            return `@ora@: @whi@${l.text}`;
        case "private":
            return `@cya@ tells ${l.to ?? "?"}: ${l.text}`;
        default:
            return `@yel@: ${l.text}`;
    }
}

function readFlag(key: string): boolean {
    try {
        return localStorage.getItem(key) === "1";
    } catch {
        return false;
    }
}

function storeFlag(key: string, on: boolean): void {
    try {
        localStorage.setItem(key, on ? "1" : "0");
    } catch {
        // A viewer without storage starts from the default each time.
    }
}

const ChatRow = memo(function ChatRow({
    line,
    onPanToPlayer,
    onMenu,
}: {
    line: WorldChatLine;
    onPanToPlayer: (name: string, index: number) => void;
    onMenu: (open: boolean) => void;
}) {
    const text = useCallback(
        () => `${hhmmss(line.at)} ${stripRscMarkup(sender(line))}${stripRscMarkup(body(line))}`,
        [line],
    );
    return (
        <div className={"rsc-row" + (line.distant ? " distant" : "")}>
            <span className="rsc-line">
                <span className="rsc-time rsc-time-still">{hhmmss(line.at)}</span>{" "}
                <button type="button" className="rsc-sender" onClick={() => onPanToPlayer(line.from, line.fromIndex)}>
                    <RscText text={sender(line)} />
                </button>
                <RscText text={body(line)} />
            </span>
            <RowMenu text={text} heardBy={NO_HEARERS} onSelectBot={noop} onOpenChange={onMenu} />
        </div>
    );
});

interface WorldChatProps {
    feed: ChatFeed;
    /** Pans the map to the player who sent a line. */
    onPanToPlayer: (name: string, index: number) => void;
    /** Whether the box offers to show only the lines its viewer's characters heard (staff, whose lines are marked). */
    localToggle: boolean;
    /** A tab chosen from outside (the stock chat box's tabs while the page plays): each new request selects its kind. */
    tabRequest?: {kind: WorldChatKind};
}

/** The kinds the box has a tab for, null its All tab. */
export type WorldChatKind = (typeof KINDS)[number];

/**
 * A world's chat as the viewer hears it, in the game's chat box: each kind a tab; for staff, a Local switch. The lines
 * stand still while the viewer holds them (scrolled up, pointing into them, or with a line's menu open), the newest
 * coming in again once let go.
 */
export const WorldChat = memo(function WorldChat({feed, onPanToPlayer, localToggle, tabRequest}: WorldChatProps) {
    const [tab, setTab] = useState(0);
    const [request, setRequest] = useState(tabRequest);
    if (tabRequest !== request) {
        setRequest(tabRequest);
        if (tabRequest !== undefined) setTab(KINDS.indexOf(tabRequest.kind));
    }
    const [local, setLocal] = useState(() => readFlag(LOCAL_KEY));
    const [folded, setFolded] = useState(() => readFlag(FOLDED_KEY));
    const live = useSyncExternalStore(feed.subscribe, feed.snapshot);
    const [held, setHeld] = useState<ChatLines | null>(null);
    const shown = held?.epoch === live.epoch ? held : live;
    const shownRef = useRef(shown);
    useLayoutEffect(() => {
        shownRef.current = shown;
    }, [shown]);
    const holdsRef = useRef({rows: false, menus: 0});
    const hold = useCallback(() => {
        const h = holdsRef.current;
        const on = h.rows || h.menus > 0;
        setHeld((prev) => (on ? (prev ?? shownRef.current) : null));
    }, []);
    const onRowsHeld = useCallback(
        (on: boolean) => {
            holdsRef.current.rows = on;
            hold();
        },
        [hold],
    );
    const onMenu = useCallback(
        (open: boolean) => {
            holdsRef.current.menus += open ? 1 : -1;
            hold();
        },
        [hold],
    );
    const kind = KINDS[tab];
    const localOnly = localToggle && local;
    const today = useToday();
    const items = useMemo(
        () =>
            withDayRules(
                kind == null && !localOnly
                    ? shown.lines
                    : shown.lines.filter((l) => (kind == null || l.kind === kind) && !(localOnly && l.distant)),
                today,
            ),
        [shown, kind, localOnly, today],
    );
    const render = useCallback(
        (it: Item) =>
            it.line ? (
                <ChatRow line={it.line} onPanToPlayer={onPanToPlayer} onMenu={onMenu} />
            ) : (
                <DaySeparator day={it.day} />
            ),
        [onPanToPlayer, onMenu],
    );
    return (
        <ChatFrame
            list={
                <BottomRows
                    items={items}
                    estimate={estimate}
                    render={render}
                    onHold={onRowsHeld}
                    empty={<ChatEmpty />}
                />
            }
            tabs={TABS}
            tab={tab}
            onTab={setTab}
            control="chat"
            collapsed={folded}
            onCollapsed={(c) => {
                setFolded(c);
                storeFlag(FOLDED_KEY, c);
            }}
            tools={
                localToggle && (
                    <button
                        type="button"
                        role="switch"
                        aria-checked={local}
                        className="chat-local"
                        onClick={() => {
                            setLocal(!local);
                            storeFlag(LOCAL_KEY, !local);
                        }}
                    >
                        <span className={"switch" + (local ? " on" : "")} aria-hidden="true" />
                        Local
                    </button>
                )
            }
        />
    );
});

function estimate(it: Item): number {
    return it.line ? LINE_PX : DAY_PX;
}

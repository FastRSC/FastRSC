import {useEffect, useRef, useState, type ReactNode} from "react";
import {ApiError} from "../home/api";
import {sortClick, type Sort} from "../home/logic";
import {follow} from "../home/router";
import {SortHead} from "../home/SortHead";
import type {ActionPage, StaffRow} from "./api";
import {ACTION_COLUMNS, detailText, playerHref, type ActionSort} from "./logic";
import {ACTION_COLS, RowsToCome} from "./toCome";

/** A time as the staff pages write it: the viewer's short date and time. */
export function when(ms: number): string {
    return new Date(ms).toLocaleString([], {dateStyle: "short", timeStyle: "short"});
}

/** A failed read's line: the database's absence or the refusal, as the website words it. */
export function Failed({error}: {error: unknown}) {
    const text =
        error instanceof ApiError
            ? error.code === "database_unavailable"
                ? "Database unavailable"
                : error.message
            : "Unavailable";
    return (
        <div className="st-empty st-error" role="alert">
            {text}
        </div>
    );
}

/** A player's page by an account's name, showing `realm`'s characters where one is named. */
export function PlayerLink({name, realm}: {name: string; realm?: string}) {
    return (
        <a className="st-link" href={playerHref({account: name}, realm ?? null)} onClick={follow}>
            {name}
        </a>
    );
}

/** A table's head row that does not sort: its columns' labels. */
export function Head({className, children}: {className: string; children: ReactNode}) {
    return <div className={`st-thead ${className}`}>{children}</div>;
}

/** What a staff row did: its plain line, its raw detail behind it where it has one, the line opening it. */
function ActionLine({row}: {row: StaffRow}) {
    const raw = detailText(row);
    const line = row.line || raw;
    if (raw === "" || raw === line) return <span className="st-act-detail">{line}</span>;
    return (
        <details className="st-act-detail">
            <summary>{line}</summary>
            <span className="muted">{raw}</span>
        </details>
    );
}

/**
 * Staff rows in `sort`'s order, its headings sorting them by `onSort`: when, the action by its label, who did it, about
 * whom (its account, else its user), where, and what on one line, which does not sort; `toCome`, still to come.
 */
export function ActionRows({
    rows,
    sort,
    onSort,
    toCome = false,
}: {
    rows: StaffRow[];
    sort: Sort<ActionSort>;
    onSort: (sort: Sort<ActionSort>) => void;
    toCome?: boolean;
}) {
    return (
        <>
            <SortHead
                className="st-thead st-act"
                columns={ACTION_COLUMNS}
                sort={sort}
                onSort={(c) => onSort(sortClick(sort, c.key, c.desc ?? false))}
            />
            {toCome && <RowsToCome cls="st-act" cols={ACTION_COLS} />}
            {rows.map((r, i) => (
                // The rows only grow at their end, a page at a time, so a row's place is its key.
                <div key={i} className="st-row st-act">
                    <span className="num muted">{when(r.atMs)}</span>
                    <span className="st-action">{r.label}</span>
                    <span className="st-by">{r.by}</span>
                    <span className="st-by">
                        {r.account ? (
                            <PlayerLink name={r.account} />
                        ) : r.user ? (
                            <a className="st-link" href={playerHref({user: r.user}, null)} onClick={follow}>
                                @{r.user}
                            </a>
                        ) : (
                            ""
                        )}
                    </span>
                    <span className="num muted r">{r.world || "—"}</span>
                    <ActionLine row={r} />
                </div>
            ))}
        </>
    );
}

/**
 * A list read a page at a time, the first asked again whenever `key` changes: the rows so far, and the next page asked
 * for by `more`.
 */
export function usePages<T>(
    load: (cursor: string | null) => Promise<{rows: T[]; cursor: string | null}>,
    key: string,
): {rows: T[]; error: unknown; done: boolean; loading: boolean; more: () => void} {
    const loadRef = useRef(load);
    useEffect(() => {
        loadRef.current = load;
    });
    const [want, setWant] = useState<{key: string; cursor: string | null}>({key, cursor: null});
    const cursor = want.key === key ? want.cursor : null;
    const [got, setGot] = useState<{
        key: string | null;
        through: string | null;
        rows: T[];
        next: string | null;
        error: unknown;
    }>({key: null, through: null, rows: [], next: null, error: null});
    useEffect(() => {
        let alive = true;
        loadRef.current(cursor).then(
            (p) =>
                alive &&
                setGot((g) => ({
                    key,
                    through: cursor,
                    rows: cursor != null && g.key === key ? [...g.rows, ...p.rows] : p.rows,
                    next: p.cursor,
                    error: null,
                })),
            (error: unknown) =>
                alive &&
                setGot((g) =>
                    g.key === key
                        ? {...g, through: cursor, error}
                        : {key, through: cursor, rows: [], next: null, error},
                ),
        );
        return () => {
            alive = false;
        };
    }, [key, cursor]);
    const mine = got.key === key;
    return {
        rows: mine ? got.rows : [],
        error: mine ? got.error : null,
        done: mine && got.error == null && got.through === cursor && got.next == null,
        loading: !mine || got.through !== cursor,
        more: () => mine && got.next != null && setWant({key, cursor: got.next}),
    };
}

/** A staff action page as {@link usePages} reads it. */
export const actionPage = (p: ActionPage) => ({rows: p.actions, cursor: p.cursor});

/** Whether a list read a page at a time has its first page still to come. */
export const firstToCome = (pages: {rows: unknown[]; error: unknown; loading: boolean}): boolean =>
    pages.loading && pages.rows.length === 0 && pages.error == null;

/** A list's foot: "More" while there is more, "—" for an empty list; none while its first page is still to come. */
export function More({count, done, loading, more}: {count: number; done: boolean; loading: boolean; more: () => void}) {
    if (count === 0 && done) return <div className="st-empty muted">—</div>;
    if (done || (count === 0 && loading)) return null;
    return (
        <div className="st-foot">
            <button type="button" className="btn sm" disabled={loading} onClick={more}>
                More
            </button>
        </div>
    );
}

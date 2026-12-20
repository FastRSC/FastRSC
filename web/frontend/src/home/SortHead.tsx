import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import type {Sort, SortColumn} from "./logic";
import "./sorthead.css";

/**
 * A table's head whose headings sort it: a click sorts by the column, another the other way round; the column sorted by
 * is lit, with an arrow up for the lowest first and down for the most first, on the heading's inner side. `rest` cells
 * follow, for the columns that do not sort.
 */
export function SortHead<K extends string>({
    className,
    columns,
    sort,
    onSort,
    rest = 1,
}: {
    className: string;
    columns: readonly SortColumn<K>[];
    sort: Sort<K>;
    onSort: (column: SortColumn<K>) => void;
    rest?: number;
}) {
    return (
        <div className={className}>
            {columns.map((c) => {
                const on = sort.by === c.key;
                const arrow = on && <Icon name={sort.desc ? "chev" : "up"} size={12} />;
                return (
                    <button
                        type="button"
                        key={c.key}
                        className={"sort-h" + (c.right ? " r" : "") + (on ? " on" : "")}
                        aria-pressed={on}
                        data-sort={on ? (sort.desc ? "desc" : "asc") : undefined}
                        onClick={() => onSort(c)}
                    >
                        {c.right && arrow}
                        <span>{c.label}</span>
                        {!c.right && arrow}
                    </button>
                );
            })}
            {Array.from({length: rest}, (_, i) => (
                <span key={`rest-${i}`} />
            ))}
        </div>
    );
}

/**
 * A phone's sort, where a table's headings do not fit and are hidden: the column chosen, its first way, then the way
 * round.
 */
export function PhoneSort<K extends string>({
    columns,
    sort,
    onSort,
}: {
    columns: readonly SortColumn<K>[];
    sort: Sort<K>;
    onSort: (sort: Sort<K>) => void;
}) {
    return (
        <div className="cf-sort">
            <label className="field">
                <select
                    value={sort.by}
                    aria-label="Sort"
                    onChange={(e) => {
                        const c = columns.find((x) => x.key === e.target.value);
                        if (c) onSort({by: c.key, desc: c.desc ?? false});
                    }}
                >
                    {columns.map((c) => (
                        <option key={c.key} value={c.key}>
                            {c.label}
                        </option>
                    ))}
                </select>
                <Icon name="chev" />
            </label>
            <button
                type="button"
                className="btn icon cf-way"
                aria-label="Descending"
                aria-pressed={sort.desc}
                onClick={() => onSort({by: sort.by, desc: !sort.desc})}
            >
                <Icon name={sort.desc ? "chev" : "up"} />
            </button>
        </div>
    );
}

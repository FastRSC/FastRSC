import {memo, type MouseEvent, useLayoutEffect, useMemo, useRef, useState} from "react";
import {ClearableInput} from "@rsc-map-renderer/world3d/ui/ClearableInput.tsx";
import type {BankSlot} from "./api";
import {thousands} from "./format";
import {type ItemFacts, ItemSlot, SLOT_ASPECT, SlotTips, useItemAtlas} from "./ItemGrid";

const SORTS = {bank: "bank order", name: "name", value: "value", amount: "amount"} as const;
export type Sort = keyof typeof SORTS;

/** The stacks of `bank` whose names hold `filter`, in `sort`'s order, bank order breaking ties. */
export function bankShown(
    bank: readonly BankSlot[],
    name: (id: number) => string,
    defsFull: FullDefs,
    filter: string,
    sort: Sort,
): BankSlot[] {
    const q = filter.trim().toLowerCase();
    const hits = q ? bank.filter((s) => name(s.id).toLowerCase().includes(q)) : [...bank];
    const value = (s: BankSlot) => priceOf(defsFull, s.id) * s.amount;
    const order: Record<Sort, (a: BankSlot, b: BankSlot) => number> = {
        bank: () => 0,
        name: (a, b) => name(a.id).localeCompare(name(b.id)),
        value: (a, b) => value(b) - value(a),
        amount: (a, b) => b.amount - a.amount,
    };
    return hits.sort((a, b) => order[sort](a, b) || a.slot - b.slot);
}

/** The game's own total of a bank: every stack at its item's base price, but for those that cannot be traded. */
export function bankWorth(bank: readonly BankSlot[], defsFull: FullDefs): number {
    return bank.reduce(
        (sum, s) => (defsFull?.[String(s.id)]?.untradeable ? sum : sum + priceOf(defsFull, s.id) * s.amount),
        0,
    );
}

/** The search box and the order picker over a bank's slots. */
export function BankFind({
    filter,
    onFilter,
    sort,
    onSort,
    found,
}: {
    filter: string;
    onFilter: (f: string) => void;
    sort: Sort;
    onSort: (s: Sort) => void;
    found: number;
}) {
    return (
        <>
            <ClearableInput
                type="search"
                className="bank-filter"
                placeholder="search"
                value={filter}
                onChange={(e) => onFilter(e.target.value)}
            />
            {filter.trim() && <span className="item-window-meta">{found} found</span>}
            <select value={sort} aria-label="order" onChange={(e) => onSort(e.target.value as Sort)}>
                {Object.entries(SORTS).map(([key, label]) => (
                    <option key={key} value={key}>
                        {label}
                    </option>
                ))}
            </select>
        </>
    );
}

const BANK_COLUMNS = 5;

/**
 * How many slots fill `el`'s height, in rows to its foot (the last cut by it) and in the rows wholly inside it, kept as
 * it resizes; 0 until it is laid out. Its slots are as wide as its columns share of it and as tall as the game's are
 * for that width (slots.css).
 */
function useSlotsThatFit(el: HTMLElement | null): {fill: number; whole: number} {
    const [fit, setFit] = useState({fill: 0, whole: 0});
    useLayoutEffect(() => {
        if (!el) return;
        const measure = () => {
            const css = getComputedStyle(el);
            const inner = el.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
            const slotW = (inner - (BANK_COLUMNS - 1) * parseFloat(css.columnGap)) / BANK_COLUMNS;
            const row = slotW * SLOT_ASPECT + parseFloat(css.rowGap);
            const tall = el.clientHeight - parseFloat(css.paddingTop) - parseFloat(css.paddingBottom);
            const fill = row > 0 ? Math.ceil(el.clientHeight / row) * BANK_COLUMNS : 0;
            const whole = row > 0 ? Math.floor((tall + parseFloat(css.rowGap)) / row) * BANK_COLUMNS : 0;
            setFit((f) => (f.fill === fill && f.whole === whole ? f : {fill, whole}));
        };
        measure();
        const seen = new ResizeObserver(measure);
        seen.observe(el);
        return () => seen.disconnect();
    }, [el]);
    return fit;
}

/**
 * A bank to look at, not to use: its stacks searched and sorted as the bot's bank window does, each with its name and
 * count in its tooltip, in a grid that fills the room it is given with the empty slots after them, as the inventory
 * does. A bank not yet known (null) is that grid of empty slots, breathing, the tools already there, so the stacks fill
 * in place; an empty bank says `emptyNote` over its empty slots ("Bank empty" without it), and a search that matches
 * nothing says so. `defs` prices the stacks for the value order; `name` is kept from render to render, or the order
 * is worked out again each time. Each stack's cell carries its bank slot in `data-slot`; with `onClick`, each is a
 * button that reports its click (from the pointer or the keyboard) with its stack, and only the stacks that changed
 * are drawn again while `onClick` is kept from render to render.
 */
export const BankGrid = memo(function BankGrid({
    bank,
    defs,
    name,
    emptyNote = "Bank empty",
    onClick,
}: {
    bank: readonly BankSlot[] | null;
    defs: ItemFacts | undefined;
    name: (id: number) => string;
    emptyNote?: string;
    onClick?: (e: MouseEvent<HTMLElement>, stack: BankSlot) => void;
}) {
    const atlas = useItemAtlas();
    const defsFull = defs;
    const [sort, setSort] = useKept("sort");
    const [filter, setFilter] = useState("");
    const [grid, setGrid] = useState<HTMLDivElement | null>(null);
    const fit = useSlotsThatFit(grid);
    const shown = useMemo(
        () => (bank ? bankShown(bank, name, defsFull, filter, sort) : []),
        [bank, name, defsFull, filter, sort],
    );
    // One handler for every cell, kept while `onClick` is, which finds the cell's stack in the bank as it is now.
    const stacksRef = useRef(new Map<number, BankSlot>());
    useLayoutEffect(() => {
        stacksRef.current = new Map(bank?.map((s) => [s.slot, s]));
    }, [bank]);
    const cellClick = useMemo(
        () =>
            onClick &&
            ((e: MouseEvent<HTMLElement>) => {
                const s = stacksRef.current.get(Number(e.currentTarget.dataset.slot));
                if (s) onClick(e, s);
            }),
        [onClick],
    );
    const empty = Math.max(fit.fill, Math.ceil(shown.length / BANK_COLUMNS) * BANK_COLUMNS) - shown.length;
    // Only the empty slots past the foot would scroll: none to scroll to.
    const still = bank == null || shown.length <= fit.whole;
    const note = bank == null ? null : bank.length === 0 ? emptyNote : shown.length === 0 ? "No match" : null;
    return (
        <>
            <div className="bank-tools">
                <BankFind filter={filter} onFilter={setFilter} sort={sort} onSort={setSort} found={shown.length} />
            </div>
            <div className="bank-grid">
                <div
                    ref={setGrid}
                    className={
                        "slot-grid bank-slots" + (bank == null ? " slots-loading" : "") + (still ? " slots-still" : "")
                    }
                    aria-busy={bank == null}
                >
                    {shown.map((s) => (
                        <ItemSlot
                            key={s.slot}
                            atlas={atlas}
                            id={s.id}
                            name={name(s.id)}
                            count={s.amount}
                            banked
                            native
                            slot={s.slot}
                            tip={`${name(s.id)} ${thousands(s.amount)}`}
                            onClick={cellClick}
                        />
                    ))}
                    {Array.from({length: empty}, (_, i) => (
                        <span
                            key={`e${i}`}
                            className={"slot " + (bank == null ? "slot-skeleton" : "slot-none")}
                            aria-hidden="true"
                        />
                    ))}
                    <SlotTips />
                </div>
                {note && (
                    <div className="bank-note">
                        <span>{note}</span>
                    </div>
                )}
            </div>
        </>
    );
});
export type Rearrange = "none" | "swap" | "insert";

interface Kept {
    sort: Sort;
    rearrange: Rearrange;
    noted: boolean;
}

// What the next bank opened on the page starts with: what the last one was left at.
const kept: Kept = {sort: "bank", rearrange: "none", noted: false};

export function useKept<K extends keyof Kept>(key: K): [Kept[K], (value: Kept[K]) => void] {
    const [value, setValue] = useState(kept[key]);
    return [
        value,
        (next) => {
            kept[key] = next;
            setValue(next);
        },
    ];
}

type FullDefs = ItemFacts | undefined;

export const priceOf = (defs: FullDefs, id: number) => defs?.[String(id)]?.basePrice ?? 0;

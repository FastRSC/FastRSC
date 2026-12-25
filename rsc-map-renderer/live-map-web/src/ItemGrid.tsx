import {type ButtonHTMLAttributes, memo, type MouseEvent, useCallback, useEffect, useState} from "react";
import {wholeThousands} from "@rsc-map-renderer/world3d/numbers.ts";
import {getItemAtlas, ITEM_GAME_SCALE, ItemIcon, type ItemAtlasIndex} from "@rsc-map-renderer/world3d/ItemIcon.tsx";
import {showsStackCount, stackCountLabel} from "@rsc-map-renderer/world3d/stackCount.ts";
import {DataTips} from "@rsc-map-renderer/world3d/ui/Tooltip.tsx";
import type {ItemDefFull} from "./api";
import "./slots.css";

const ICON = 32;
// Room for the largest sprite at the game's size: 48 by 32 px, as the game draws it in its 49 by 34 px slots.
// https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L8029-L8063
export const GAME_ICON = 50;
/** A slot's height over its width: 50 by 35 px, room for a game sprite inside a 1 px border. */
export const SLOT_ASPECT = 35 / 50;

/** What the item panels read of an item's definition, by its id as a string: as the bake's full definitions give it. */
export type ItemFacts = Readonly<Record<string, Partial<ItemDefFull>>>;

/** The item sprites of the asset root, once they have loaded. */
export function useItemAtlas(): ItemAtlasIndex | null {
    const [atlas, setAtlas] = useState<ItemAtlasIndex | null>(null);
    useEffect(() => {
        let alive = true;
        void getItemAtlas().then((a) => alive && setAtlas(a));
        return () => {
            alive = false;
        };
    }, []);
    return atlas;
}

/** What makes a slot a drag's source or its target. */
export type SlotDrag = Pick<
    ButtonHTMLAttributes<HTMLButtonElement>,
    "draggable" | "onDragStart" | "onDragOver" | "onDragLeave" | "onDrop" | "onDragEnd"
>;

/**
 * An item's cell: its sprite, with its count in the game's stack label unless `count` is left out, in the bank's green
 * where `banked`, else the pack's yellow. `className` is added to the cell's own. A cell with none of `onClick`,
 * `onContextMenu` and `drag` is only shown, at full strength; `off` makes it a dimmed button that does nothing, for a
 * stack that cannot be acted on where the others can. `native` draws the sprite at the game's size, else it is fitted
 * to the window's smaller slots. `slot` is its slot's number, in `data-slot`. A cell whose props are the same as before
 * is not drawn again: a bank of hundreds redraws only the stacks that changed. Its `tip` shows through the
 * {@link SlotTips} of the element it is in.
 */
export const ItemSlot = memo(function ItemSlot(props: {
    atlas: ItemAtlasIndex | null;
    id: number;
    name: string;
    count?: number;
    banked?: boolean;
    worn?: boolean;
    noted?: boolean;
    native?: boolean;
    off?: boolean;
    className?: string;
    slot?: number;
    tip: string;
    onClick?: (e: MouseEvent<HTMLElement>) => void;
    onContextMenu?: (e: MouseEvent) => void;
    drag?: SlotDrag;
}) {
    const className =
        "slot" +
        (props.worn ? " slot-worn" : "") +
        (props.noted ? " slot-noted" : "") +
        (props.className ? " " + props.className : "");
    const body = (
        <>
            {props.native ? (
                <ItemIcon
                    atlas={props.atlas}
                    id={props.id}
                    name={props.name}
                    box={GAME_ICON}
                    maxScale={ITEM_GAME_SCALE}
                />
            ) : (
                <ItemIcon atlas={props.atlas} id={props.id} name={props.name} box={ICON} />
            )}
            {props.count !== undefined && <StackCount n={props.count} banked={props.banked} />}
        </>
    );
    if (!props.off && !props.onClick && !props.onContextMenu && !props.drag) {
        return (
            <span className={className} data-slot={props.slot} data-tip={props.tip} role="img" aria-label={props.tip}>
                {body}
            </span>
        );
    }
    return (
        <button
            type="button"
            className={className}
            data-slot={props.slot}
            data-tip={props.tip}
            aria-label={props.tip}
            disabled={props.off}
            onClick={props.onClick}
            onContextMenu={props.onContextMenu}
            {...props.drag}
        >
            {body}
        </button>
    );
});

/** @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Inventory.java#L30">Inventory.MAX_SIZE</a> */
export const INVENTORY_SLOTS = 30;

/** One of an inventory's stacks: its item, how many, and whether it is worn or a bank note. */
export interface PackCell {
    id: number;
    amount: number;
    worn: boolean;
    noted: boolean;
}

/**
 * An inventory as the game lays it out: `items` in order, five to a row, then empty slots up to `slots` in all. Null is
 * one not yet known: every slot empty, breathing, so the stacks fill in place. A stack's count shows as the game's does
 * ({@link showsStackCount}), by its item's `defs`; `name` names an item in its tip, by default its `defs` name.
 * Each stack's cell carries its index, its slot, in `data-slot`. `cellClass` adds a class to a cell; `onClick` and
 * `onContextMenu` make every stack's cell a button that reports its click (from the pointer or the keyboard) or its
 * right click with its stack.
 */
function InventoryGridOf<C extends PackCell>({
    items,
    defs,
    name,
    slots = INVENTORY_SLOTS,
    cellClass,
    onClick,
    onContextMenu,
}: {
    items: readonly C[] | null;
    defs: ItemFacts | undefined;
    name?: (id: number) => string;
    slots?: number;
    cellClass?: (cell: C) => string | undefined;
    onClick?: (e: MouseEvent<HTMLElement>, cell: C) => void;
    onContextMenu?: (e: MouseEvent, cell: C) => void;
}) {
    const atlas = useItemAtlas();
    const named = name ?? ((id: number) => defs?.[String(id)]?.name ?? "Item");
    if (items == null) {
        return (
            <div className="slot-grid insp-slots slots-loading" aria-busy="true">
                {Array.from({length: slots}, (_, i) => (
                    <span key={i} className="slot slot-skeleton" aria-hidden="true" />
                ))}
            </div>
        );
    }
    return (
        <div className="slot-grid insp-slots">
            {items.map((c, i) => (
                <ItemSlot
                    key={i}
                    atlas={atlas}
                    id={c.id}
                    name={named(c.id)}
                    count={showsStackCount(c.amount, defs?.[String(c.id)]?.stackable, c.noted) ? c.amount : undefined}
                    worn={c.worn}
                    noted={c.noted}
                    native
                    className={cellClass?.(c)}
                    slot={i}
                    tip={
                        (c.amount > 1 ? `${named(c.id)} ${wholeThousands(c.amount)}` : named(c.id)) +
                        (c.worn ? " (worn)" : "")
                    }
                    onClick={onClick && ((e) => onClick(e, c))}
                    onContextMenu={onContextMenu && ((e) => onContextMenu(e, c))}
                />
            ))}
            {Array.from({length: Math.max(0, slots - items.length)}, (_, i) => (
                <span key={`e${i}`} className="slot slot-none" aria-hidden="true" />
            ))}
            <SlotTips />
        </div>
    );
}
// memo loses the type parameter; the cast puts it back, the component unchanged.
export const InventoryGrid = memo(InventoryGridOf) as typeof InventoryGridOf;

/**
 * One tip for every cell in the element this is put in (a `data-tip` of it): the one under the pointer's. Thirty cells
 * then mount nothing of a tip's each.
 */
export function SlotTips() {
    const [root, setRoot] = useState<HTMLElement | null>(null);
    const hold = useCallback((el: HTMLElement | null) => setRoot(el?.parentElement ?? null), []);
    return (
        <>
            <span ref={hold} style={{display: "none"}} />
            <DataTips root={root} />
        </>
    );
}

/**
 * A slot's count as the game draws it: {@link stackCountLabel} in the slot's top left, in the bank's green where
 * `banked`, else the pack's yellow; thousands always white and millions green.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/com/openrsc/interfaces/misc/CustomBankInterface.java#L399
 */
export function StackCount({n, banked}: {n: number; banked?: boolean}) {
    const {text, tone} = stackCountLabel(n);
    return <span className={"slot-count" + (banked ? " banked" : "") + (tone ? " " + tone : "")}>{text}</span>;
}

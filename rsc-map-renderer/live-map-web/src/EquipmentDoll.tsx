import {memo, type MouseEvent} from "react";
import {wholeThousands} from "@rsc-map-renderer/world3d/numbers.ts";
import {ITEM_GAME_SCALE, ItemIcon, type ItemAtlasIndex} from "@rsc-map-renderer/world3d/ItemIcon.tsx";
import {showsStackCount} from "@rsc-map-renderer/world3d/stackCount.ts";
import type {WornItem, WornSlot} from "@rsc-map-renderer/world3d/wornSlots.ts";
import {GAME_ICON, type ItemFacts, SlotTips, StackCount, useItemAtlas} from "./ItemGrid";

// The equipment tab's grid, as the custom client lays it out: three columns, the slots in their cells.
// https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L86-L87
const EQUIPMENT_GRID: (WornSlot | null)[][] = [
    [null, "head", null],
    ["cape", "amulet", "ammo"],
    ["weapon", "body", "shield"],
    [null, "legs", null],
    ["gloves", "boots", "ring"],
];

/** An item's sprite at the game's size. */
function GameIcon({atlas, id, name}: {atlas: ItemAtlasIndex | null; id: number; name: string}) {
    return <ItemIcon atlas={atlas} id={id} name={name} box={GAME_ICON} maxScale={ITEM_GAME_SCALE} />;
}

/**
 * The equipment tab's paper doll: `worn` in their slots of the custom client's grid, each with its count where the game
 * shows one, and the empty slots an item worn leaves no use for (a 2-hander's shield) showing that item dimmed, by its
 * `defs` ({@link ItemFacts} `blocks`). Each slot carries its name in `data-slot`. With `onClick`, every slot is a button
 * that reports its click with its slot's name, from the pointer or the keyboard.
 */
export const EquipmentDoll = memo(function EquipmentDoll({
    worn,
    defs,
    onClick,
}: {
    worn: readonly WornItem[];
    defs: ItemFacts | undefined;
    onClick?: (e: MouseEvent<HTMLElement>, slot: WornSlot) => void;
}) {
    const atlas = useItemAtlas();
    const bySlot = new Map(worn.map((w) => [w.slot, w]));
    // The empty slots something worn leaves no use for, by what, as the bake derives it.
    const blockedBy = new Map<string, WornItem>();
    for (const w of worn) {
        for (const s of defs?.[String(w.id)]?.blocks ?? []) {
            if (!bySlot.has(s as WornSlot) && !blockedBy.has(s)) blockedBy.set(s, w);
        }
    }
    return (
        <div className="insp-equipment" role="group" aria-label="Equipment">
            {EQUIPMENT_GRID.flat().map((slot, i) => {
                if (!slot) return <span key={i} />;
                const w = bySlot.get(slot);
                const name = w ? (defs?.[String(w.id)]?.name ?? "Item") : slot;
                const by = w ? undefined : blockedBy.get(slot);
                const byName = by ? (defs?.[String(by.id)]?.name ?? "Item") : null;
                const cell = {
                    className: "slot" + (w ? "" : " empty") + (by ? " blocked" : ""),
                    "aria-label": w ? name : byName ? `${slot}, blocked by ${byName}` : `${slot}, empty`,
                    "data-slot": slot,
                    "data-tip": w
                        ? w.amount > 1
                            ? `${name} ${wholeThousands(w.amount)}`
                            : name
                        : byName
                          ? `Blocked by ${byName}`
                          : undefined,
                };
                const body = (
                    <>
                        {w && <GameIcon atlas={atlas} id={w.id} name={name} />}
                        {by && byName && <GameIcon atlas={atlas} id={by.id} name={byName} />}
                        {w && showsStackCount(w.amount, defs?.[String(w.id)]?.stackable, false) && (
                            <StackCount n={w.amount} />
                        )}
                    </>
                );
                return onClick ? (
                    <button key={i} type="button" {...cell} onClick={(e) => onClick(e, slot)}>
                        {body}
                    </button>
                ) : (
                    <span key={i} {...cell}>
                        {body}
                    </span>
                );
            })}
            <SlotTips />
        </div>
    );
});

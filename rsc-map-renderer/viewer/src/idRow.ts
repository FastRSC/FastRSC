/** A card's row: what it is called, its text, and what a click copies. */
interface IdRow {
    label: string;
    value: string;
    copy: string;
}

/**
 * A card's row of what the world's static data numbers a thing by: an NPC's type id and its spawn's server index, an
 * object's, a boundary's or a ground item's id; a click copies them as "id, index". Never a player's: a player's id or
 * index is staff's alone.
 */
export function idRow(id: number | null | undefined, index?: number | null): IdRow | null {
    const ided = id != null;
    const indexed = index != null && index >= 0;
    if (!ided && !indexed) return null;
    return {
        label: "id",
        value: [ided ? String(id) : null, indexed ? `#${index}` : null].filter((s) => s != null).join(" · "),
        copy: [ided ? id : null, indexed ? index : null].filter((n) => n != null).join(", "),
    };
}

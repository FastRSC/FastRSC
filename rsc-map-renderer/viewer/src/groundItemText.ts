import {wholeThousands} from "./numbers.ts";

/** A ground item's name as every label shows it: its definition's, else "Item"; never its id. */
export function groundItemName(name: string | null | undefined): string {
    return name && name.trim() !== "" ? name : "Item";
}

/**
 * The hover readout of a ground item at tile `x`, `z` (z absolute): its name, its stack when more than one, and how
 * many more items lie on the tile.
 */
export function groundItemHover(
    name: string | null | undefined,
    x: number,
    z: number,
    amount: number | null = null,
    more = 0,
): string {
    const stack = amount != null && amount > 1 ? ` ${wholeThousands(amount)}` : "";
    const rest = more > 0 ? ` +${more} more` : "";
    return `${groundItemName(name)}${stack}${rest} · tile ${x},${z}`;
}

/** `items` with each nameless one named from `names` (item definition names by id). */
export function nameGroundItems<T extends {id: number; name?: string | null}>(
    items: readonly T[],
    names: Readonly<Record<string, string>>,
): T[] {
    return items.map((g) => (g.name ? g : {...g, name: names[String(g.id)] ?? null}));
}

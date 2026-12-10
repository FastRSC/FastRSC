/** One of a login's characters online in the world watched, at its tile (docs/2026-11-24-world-map.md §7.5). */
export interface OwnCharacter {
    name: string;
    x: number;
    z: number;
}

/** The characters of the `own` event's data, `{world, characters: [{name, x, z}]}`; null for another world's, or another shape. */
export function ownCharactersOf(d: unknown, world: number | null): OwnCharacter[] | null {
    if (d == null || typeof d !== "object") return null;
    const o = d as {world?: unknown; characters?: unknown};
    if (o.world !== world || !Array.isArray(o.characters)) return null;
    const characters: OwnCharacter[] = [];
    for (const c of o.characters as unknown[]) {
        if (c == null || typeof c !== "object") continue;
        const {name, x, z} = c as {name?: unknown; x?: unknown; z?: unknown};
        if (typeof name === "string" && typeof x === "number" && typeof z === "number") characters.push({name, x, z});
    }
    return characters;
}

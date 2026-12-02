/** The kinds of thing a tile's hover lists by name. */
export type TileThing = "npc" | "player" | "object" | "wall";

const PLAIN_NAME: Record<TileThing, string> = {npc: "NPC", player: "Player", object: "Object", wall: "Wall"};

/**
 * A thing's line in a tile's hover: its name and a note beside it. `plain` is the public's: the name alone, no
 * definition id or server index; staff also see the id, and a nameless thing named by it.
 */
export function tileThingText(
    kind: TileThing,
    thing: {name?: string | null; id: number; serverIndex: number; inCombat?: boolean},
    plain: boolean,
): {name: string; note: string} {
    const fighting = thing.inCombat === true ? "combat" : "";
    if (plain) return {name: thing.name ?? PLAIN_NAME[kind], note: fighting};
    const id = kind === "player" ? thing.serverIndex : thing.id;
    return {
        name: thing.name ?? `${kind} #${id}`,
        note: [kind === "player" ? "" : `#${id}`, fighting].filter(Boolean).join(" · "),
    };
}

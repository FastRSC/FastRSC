import type {Selection} from "@world3d";

/**
 * A selection carried across logging in or out: a player's under `key`, the key the new audience knows it by (staff's
 * on logging in, the public's id on logging out, null where that audience cannot be shown the player now), and never
 * with its name, which the public is not told; any other selection as it is.
 */
export function carriedSelection(sel: Selection | null, key: number | null): Selection | null {
    if (sel?.thing?.kind !== "player") return sel;
    return {thing: {...sel.thing, serverIndex: key, name: null}, ...(sel.route ? {route: sel.route} : {})};
}

/** The key a selection names its player by, in the audience it was made in; null for no player. */
export function selectedPlayerKey(sel: Selection | null): number | null {
    return sel?.thing?.kind === "player" ? (sel.thing.serverIndex ?? null) : null;
}

import type {Selection} from "@rsc-map-renderer/world3d";

/** The key a selection names its player by, in the audience it was made in; null for no player. */
export function selectedPlayerKey(sel: Selection | null): number | null {
    return sel?.thing?.kind === "player" ? (sel.thing.serverIndex ?? null) : null;
}

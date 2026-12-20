/** A ghost's respawn window on its plate, ` · 12t` or ` · 8–12t`, `?` when assumed; nothing for a live NPC. */
export function respawnSuffix(t: {
    ghost?: boolean;
    respawnTicks?: number | null;
    respawnTicksMin?: number | null;
    respawnAssumed?: boolean | null;
}): string {
    if (!t.ghost || t.respawnTicks == null) return "";
    const window =
        t.respawnTicksMin != null && t.respawnTicksMin !== t.respawnTicks
            ? `${t.respawnTicksMin}–${t.respawnTicks}`
            : `${t.respawnTicks}`;
    return ` · ${window}t${t.respawnAssumed ? "?" : ""}`;
}

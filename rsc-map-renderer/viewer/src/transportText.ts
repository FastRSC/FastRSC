/** What the pointer is told of a transport place: its name, and what is done there when that is one thing. */
export function transportHoverText(p: {title: string; routes: readonly {action: string | null}[]}): string {
    const actions = [...new Set(p.routes.map((r) => r.action).filter((a): a is string => a != null))];
    if (actions.length !== 1) return p.title;
    return actions[0].includes(p.title) ? actions[0] : `${p.title} · ${actions[0]}`;
}

/** What a way on is taken by, as the player sees it, when the bake names no action of its own; by the place's kind. */
export const TRANSPORT_VERB: Readonly<Record<string, string | undefined>> = {
    stairs: "Climb",
    door: "Go through",
    boat: "Board",
    glider: "Fly",
    shortcut: "Cross",
    teleport: "Teleport",
    other: "Go",
};

const FLOOR_NAMES = ["", "1st floor", "2nd floor", "underground"];

/** A tile as a way on lands on it: its coordinates, and its floor's name off the ground floor (z absolute). */
export function landingText(x: number, z: number): string {
    const floor = Math.floor(z / 944);
    return `${x}, ${z}` + (floor > 0 && floor < FLOOR_NAMES.length ? ` (${FLOOR_NAMES[floor]})` : "");
}

/** One way on as the inspector and a place's hover list it: what to do, where it lands and its fare. */
export function routeLine(
    kind: string,
    r: {action: string | null; x: number; z: number; fare: string | null},
): {action: string; to: string; fare: string | null} {
    return {action: r.action ?? TRANSPORT_VERB[kind] ?? "Go", to: landingText(r.x, r.z), fare: r.fare};
}

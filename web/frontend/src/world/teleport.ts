import type {GameTile} from "./gameTile";

/** The embedded map's address offers "Teleport player" on a tile's menu: its page may move the character. */
export const TELEPORT_PARAM = "teleport";

/** "Teleport player" chosen on `tile`: the page holding the embedded map is asked, on this origin alone. */
export function askTeleport(tile: GameTile) {
    window.parent.postMessage({teleport: tile}, location.origin);
}

/** The tile `e` asks the page to move the character to, when it is such a message from `frame` on this origin. */
export function teleportAsked(e: MessageEvent, frame: Window | null | undefined): GameTile | null {
    if (e.origin !== location.origin || frame == null || e.source !== frame) return null;
    const t: unknown = (e.data as {teleport?: unknown} | null)?.teleport;
    if (typeof t !== "object" || t == null) return null;
    const {x, y, floor} = t as Record<string, unknown>;
    return Number.isInteger(x) && Number.isInteger(y) && Number.isInteger(floor)
        ? {x: x as number, y: y as number, floor: floor as number}
        : null;
}

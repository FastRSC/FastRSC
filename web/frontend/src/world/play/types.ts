// The page's side of play over the map link (docs/2026-11-24-world-map.md §7.8): the shapes its parts share. Tiles are
// absolute, z with its floor's 944 rows.

/** A control's state as the world last said it (CONTROLLED), or the page's while it waits for the answer. */
export type ControlState =
    | {state: "asking"}
    | {state: "granted"}
    /** The login's answer byte, as the custom client reads it. */
    | {state: "refused"; code: number}
    /** 0 logged out, 1 left the world, 2 signed out, 3 the link's rules; "lost" while the link that held it is gone. */
    | {state: "ended"; code: number | "lost"};

/** CONTROLLED's ended codes. */
export const ENDED_LOGGED_OUT = 0;
export const ENDED_LEFT_WORLD = 1;
export const ENDED_SIGNED_OUT = 2;
export const ENDED_LINK_RULES = 3;

/** CONTROLLED's refused codes the page tells apart: the session changing hands for a tick or two, which passes. */
export const REFUSED_IN_TRANSITION = 4;

/**
 * What a view had under the pointer when it was clicked or hovered while the page plays (viewInput.ts): everything a click there could name, nearest first, as the client's own picking lists each model under its mouse.
 */
export interface Under {
    /** Players and NPCs, by the keys the world's pools carry them under (`npc:<index>`, `pl:<index>`). */
    mobs: readonly {kind: "npc" | "player"; key: string}[];
    /** The ground items on the tile under the pointer. */
    items: readonly {id: number; x: number; z: number}[];
    walls: readonly {id: number; x: number; z: number; dir: number}[];
    /** Scenery: its anchor tile, its direction, and its footprint's size as placed. */
    objects: readonly {id: number; x: number; z: number; dir: number; w: number; h: number}[];
    /** The ground tile under the pointer; null off the map. */
    tile: {x: number; z: number} | null;
}

/**
 * What a walk heads for, as the client's walkTo variants take it (Client_Base mudclient.java walkToActionSource and its
 * callers): a tile, `entity` for an action's walk to it (a spell cast on the land); a player or NPC of the client's
 * lists by index, reached at the tile its position between tiles rounds to; a ground item, reached beside it; scenery,
 * reached at its footprint's edge; a boundary, reached on either side as it faces.
 */
export type WalkTarget =
    | {kind: "tile"; x: number; z: number; entity?: boolean}
    | {kind: "mob"; npc: boolean; index: number}
    | {kind: "item"; x: number; z: number}
    | {kind: "object"; x: number; z: number; w: number; h: number; dir: number; id: number}
    | {kind: "boundary"; x: number; z: number; dir: number; id: number};

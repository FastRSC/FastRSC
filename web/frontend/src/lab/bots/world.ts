// The packets a bot's script sends (`Packet`), as a run's result shows them, and the clock the page shows a tick at.

/** Something the client sees, by the client's own handle on it: a scenery, wall, NPC, player or ground item, or a slot. */
export interface Ref {
    /**
     * `slot` an inventory slot's, `worn` an equipment tab slot's, `route` a step of a route's (bot.route), `tile` a tile
     * of one; `tradeRequest`, `trade`, `tradeItem` and `privateMessage` by their numbers.
     */
    kind:
        | "scenery"
        | "wall"
        | "npc"
        | "player"
        | "ground"
        | "slot"
        | "worn"
        | "route"
        | "tile"
        | "tradeRequest"
        | "trade"
        | "tradeItem"
        | "privateMessage";
    /** The client's own handle on it; -1 for one not found. */
    id: number;
}

/** A packet the client sends, its targets resolved; `idle` and `stop` send nothing. */
export type Packet =
    /** The waypoints, the first a tile, each later one within a byte of it an axis. */
    | {k: "walk"; tiles: {x: number; y: number}[]}
    /** The target's first or second command. */
    | {k: "interact"; ref: Ref; op: 1 | 2}
    | {k: "use"; slot: number; on: Ref}
    /** Spells, prayers and items by id. */
    | {k: "cast"; spell: number; on: Ref | null}
    | {k: "prayer"; prayer: number; on: boolean}
    | {k: "combatStyle"; style: number}
    | {k: "talkTo"; ref: Ref}
    | {k: "attack"; ref: Ref}
    | {k: "take"; ref: Ref}
    /** The item's command, by its place among them. */
    | {k: "itemCommand"; slot: number; command: number}
    | {k: "equip"; slot: number}
    | {k: "unequip"; slot: number}
    /** An item off the equipment tab, by its slot there; so the worn ones below. */
    | {k: "remove"; slot: number}
    | {k: "drop"; slot: number}
    | {k: "dropWorn"; slot: number}
    | {k: "wornCommand"; slot: number; command: number}
    /** A worn item used on a wall, the one target the game takes one on. */
    | {k: "useWorn"; slot: number; on: Ref}
    /** A worn item straight into the open bank; everything worn when `slot` is null. */
    | {k: "depositWorn"; slot: number | null}
    /** Wears the item from the open bank. */
    | {k: "equipFromBank"; item: number}
    | {k: "answer"; option: number}
    /** The sleep screen's word. */
    | {k: "sleepWord"; word: string}
    | {k: "withdraw"; item: number; amount: number}
    | {k: "deposit"; item: number; amount: number}
    | {k: "closeBank"}
    | {k: "buy"; item: number}
    | {k: "sell"; item: number}
    | {k: "closeShop"}
    | {k: "logout"}
    /** A trade request to the player, or the answer to theirs. */
    | {k: "tradeWith"; ref: Ref}
    /** The trade offer's amount of the item set. */
    | {k: "offer"; item: number; amount: number}
    /** The open trade's screen accepted: its offer, or its confirm. */
    | {k: "acceptTrade"}
    | {k: "declineTrade"}
    | {k: "privateMessage"; name: string; text: string}
    /** A `bot.packet` call's command, sent as the script made it. */
    | {k: "packet"}
    | {k: "idle"}
    | {k: "stop"; why: string};

/** What a call came to this tick: met (done), run (commands sent), wait (idle), warn (nothing could be done). */
export type GoalState = "met" | "run" | "wait" | "warn";

export function clock(ticks: number, tickMs: number): string {
    const s = Math.floor((ticks * tickMs) / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

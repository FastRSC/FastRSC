import type {Footprint} from "./footprint";

/** The kinds of pick the view itself reports. */
type PickKind = "player" | "bot" | "npc" | "object" | "boundary";

/** A ground item of a picked pile: its definition id, name, stack size and whether it is a bank note. */
export interface PickedItem {
    id: number;
    name: string | null;
    amount: number;
    noted: boolean;
    /** A drop only its owner sees yet, where the feed says so. */
    privateItem?: boolean;
}

/** What a click in the world landed on, as the view reports it. */
export interface PickedEntity {
    /** Any string, so an overlay can report picks of its own kinds. */
    kind: PickKind | (string & {});
    /** Null when it has no name yet or carries only a definition id. */
    name: string | null;
    /** The definition id of an NPC, scenery or boundary object; null for a player. */
    npcId: number | null;
    /** An NPC's or a player's server index (its public id's, for a public player); absent or null for anything else. */
    serverIndex?: number | null;
    inCombat: boolean;
    /** A scenery object's tiles, its whole footprint, z absolute; absent for anything else. */
    foot?: Footprint | null;
    /** A scenery object's or a boundary's direction. */
    dir?: number | null;
    /** Where a boundary or a pile of ground items is, z absolute. */
    at?: {x: number; z: number} | null;
    /** The ground items on the picked tile. */
    items?: readonly PickedItem[];
    /** A player's appearance token. */
    appearance?: string | null;
    skulled?: boolean;
    /** An NPC spawn drawn as a ghost: no NPC of it is seen. */
    ghost?: boolean;
}

/** One labelled line of a card; a click copies `value`. */
export interface CardRow {
    label: string;
    /** As shown: with its units, floor and separators. */
    value: string;
    /** What a click copies, the raw value without the decoration; `value` when absent. */
    copy?: string;
}

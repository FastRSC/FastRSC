import {asset, perAssets} from "./api";
import {decodeTransports, type TransportsWire} from "./transportWire.ts";

/** What a transport is drawn as, in the order of the bake's `kinds`. */
export type TransportKind = "stairs" | "door" | "boat" | "glider" | "shortcut" | "teleport" | "other";

/** One way on from a place: what is done, where it lands (z absolute), its fare and what it needs. */
export interface TransportRoute {
    action: string | null;
    x: number;
    z: number;
    fare: string | null;
    needs: string | null;
    /** Where it is taken from: the tile it stands the player on, z absolute. */
    from: {x: number; z: number};
}

/** One way on of one place, lit on the map: the place's key and the route's index among its routes. */
export interface LitRoute {
    place: string;
    route: number;
}

/** Transports taken at one tile (z absolute), of one kind and under one name. */
export interface TransportPlace {
    /** Unique among the realm's places. */
    key: string;
    kind: TransportKind;
    title: string;
    x: number;
    z: number;
    floor: number;
    /** The scenery it is, for its sprite; null for none. */
    object: {id: number; dir: number} | null;
    /** The NPC it is, for its sprite; null for none. */
    npc: number | null;
    routes: TransportRoute[];
}

export const TRANSPORT_COLOUR: Record<TransportKind, string> = {
    stairs: "#7ee3ff",
    door: "#d2a8ff",
    boat: "#4c8dff",
    glider: "#ffd166",
    shortcut: "#ff7b72",
    teleport: "#f778ba",
    other: "#c9d1d9",
};

/** A dot whose routes are of several kinds. */
export const MIXED_TRANSPORT_COLOUR = "#9aa7b4";

/** A dot's colour: its kind's, or the mixed one for null. */
export const dotColour = (kind: TransportKind | null): string =>
    kind ? TRANSPORT_COLOUR[kind] : MIXED_TRANSPORT_COLOUR;

export const TRANSPORT_WORD: Record<TransportKind, string> = {
    stairs: "Ladder or stairs",
    door: "Door or gate",
    boat: "Boat",
    glider: "Glider",
    shortcut: "Shortcut",
    teleport: "Teleport",
    other: "Transport",
};

/** The realm's transports, fetched once per bake; empty where the bake has none. */
export const fetchTransports: () => Promise<TransportPlace[]> = perAssets(async () => {
    const r = await fetch(asset("/api/map/transports.json"));
    if (r.status === 404) return [];
    if (!r.ok) throw new Error(`/api/map/transports.json → ${r.status}`);
    return decodeTransports((await r.json()) as TransportsWire);
});

export {landingText, routeLine, TRANSPORT_VERB, transportHoverText} from "./transportText";

/** The place a transport pick names, by its tile and title. */
export function placeOfPick(
    places: readonly TransportPlace[],
    pick: {name: string | null; at?: {x: number; z: number} | null},
): TransportPlace | null {
    const at = pick.at;
    if (!at) return null;
    return places.find((p) => p.x === at.x && p.z === at.z && p.title === pick.name) ?? null;
}

export {arcPoints, arrowHead, dotLinks, drawnLink, routeLink, type TransportLink} from "./transportLines.ts";

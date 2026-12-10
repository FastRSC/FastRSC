import {noteAnswer} from "../pageState";
import type {ClientFlags} from "./stock/model";

/** A realm the map shows: its worlds, and the root its map's assets are served under. */
export interface Realm {
    key: string;
    /** What the world picker heads its worlds with. */
    name: string;
    /** Named by the assets' content: a new bake is a new root. */
    root: string;
    /** Whether its 3D world is baked. */
    baked: boolean;
    /** In the world picker's order. */
    worlds: number[];
    /** The conf's flags the stock game GUI draws by; absent where the website has no conf for the realm. */
    client?: ClientFlags;
}

export async function fetchRealms(): Promise<Realm[]> {
    const r = await fetch("/api/realms");
    noteAnswer(r);
    if (!r.ok) throw new Error(`/api/realms → ${r.status}`);
    return (await r.json()) as Realm[];
}

/** The realm of world `world`; the first realm for a world none has, and for none. */
export function realmOf(realms: readonly Realm[], world: number | null): Realm {
    return realms.find((r) => world != null && r.worlds.includes(world)) ?? realms[0];
}

/**
 * The page's URL watching world `world`, the camera at `view` when given (tiles, as the views write `x`, `z` and
 * `zoom`): what a world of another realm opens, since that realm's map is another page's.
 */
export function urlWatching(world: number, view: {x: number; z: number; zoom: number} | null): string {
    const p = new URLSearchParams(location.search);
    p.set("world", String(world));
    if (view) {
        p.set("x", view.x.toFixed(1));
        p.set("z", view.z.toFixed(1));
        p.set("zoom", view.zoom.toFixed(1));
    }
    return `${location.pathname}?${p}`;
}

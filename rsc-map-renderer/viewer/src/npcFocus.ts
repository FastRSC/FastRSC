import type {LitRoute} from "./transportPlaces";
import type {MapEntity, NpcSpawnInfo} from "./api";
import type {PickedEntity} from "./picked";

/**
 * The one way the map points at an NPC: by its index, which is its spawn's and its server index alike. There is no
 * separate "spawn" to point at; a spawn is where the NPC stands while it is not in the world. Selection, the
 * inspector, the URL, the search, hover, the camera's follow and the wander-zone overlays all hold an NpcFocus and
 * ask {@link resolveNpc} what it is now.
 */
export interface NpcFocus {
    readonly npc: number;
}

/** What a focus is at a moment: the NPC in the world (`live`), or its ghost at its spawn while it is not. */
export interface ResolvedNpc {
    focus: NpcFocus;
    /** The spawn the index stands for; null for an NPC the spawn table has not (one the server made later). */
    spawn: NpcSpawnInfo | null;
    /** The NPC as the world shows it now; null while it is dead, respawning or out of every viewer's sight. */
    live: MapEntity | null;
    /** Its definition id. */
    id: number;
    name: string | null;
    /** Where it is: the live NPC's tile, else its spawn's; z absolute. */
    x: number;
    z: number;
}

export function npcFocus(index: number): NpcFocus {
    return {npc: index};
}

/** The key both views draw an NPC under, live or ghost: `npc:<index>`. */
export function focusKey(f: NpcFocus): string {
    return `npc:${f.npc}`;
}

/** The focus an entity key names; null for any key not an NPC's. */
export function focusOfKey(key: string | null | undefined): NpcFocus | null {
    const m = key ? /^npc:(\d+)$/.exec(key) : null;
    return m ? npcFocus(Number(m[1])) : null;
}

/** The spawn table by index, for {@link resolveNpc}. */
export function spawnsByIndex(spawns: readonly NpcSpawnInfo[]): ReadonlyMap<number, NpcSpawnInfo> {
    return new Map(spawns.map((s) => [s.serverIndex, s]));
}

const BY_INDEX = new WeakMap<readonly NpcSpawnInfo[], ReadonlyMap<number, NpcSpawnInfo>>();

/**
 * The spawn of server index `index` in `spawns`, wherever it stands in the table, which need not be in index order
 * nor hold every index; undefined for none.
 */
export function spawnAt(spawns: readonly NpcSpawnInfo[], index: number | null | undefined): NpcSpawnInfo | undefined {
    if (index == null) return undefined;
    let byIndex = BY_INDEX.get(spawns);
    if (!byIndex) {
        byIndex = spawnsByIndex(spawns);
        BY_INDEX.set(spawns, byIndex);
    }
    return byIndex.get(index);
}

/**
 * The focus as the world shows it now: the NPC at its index while one of its spawn's kind is there, else its ghost at
 * the spawn. Null when neither is known, as an index the spawn table has not and no live NPC holds.
 */
export function resolveNpc(
    f: NpcFocus,
    npcs: readonly MapEntity[],
    spawns: ReadonlyMap<number, NpcSpawnInfo>,
): ResolvedNpc | null {
    const spawn = spawns.get(f.npc) ?? null;
    // The index is the spawn's; a different kind at it is not this NPC.
    const live = npcs.find((n) => n.serverIndex === f.npc && (spawn == null || n.id === spawn.id)) ?? null;
    if (live) return {focus: f, spawn, live, id: live.id, name: live.name ?? spawn?.name ?? null, x: live.x, z: live.z};
    if (spawn) return {focus: f, spawn, live: null, id: spawn.id, name: spawn.name, x: spawn.x, z: spawn.z};
    return null;
}

/** The URL parameter a focus goes by. */
export const FOCUS_PARAM = "npc";

/** Writes the focus into `p`, or takes it out for none. */
export function writeFocus(p: URLSearchParams, f: NpcFocus | null): void {
    if (f) p.set(FOCUS_PARAM, String(f.npc));
    else p.delete(FOCUS_PARAM);
}

/** The focus `p` names; null for none or anything but a whole non-negative index. */
export function readFocus(p: URLSearchParams): NpcFocus | null {
    const v = p.get(FOCUS_PARAM);
    return v != null && /^\d+$/.test(v) ? npcFocus(Number(v)) : null;
}

/**
 * What is selected: an NPC, by its focus and nothing else, so it is the same NPC live, dead or respawned; or any other
 * pick as the view reported it; with `route`, the way on of its own chosen, lit on the map.
 */
export type Selection =
    {npc: NpcFocus; thing?: never; route?: LitRoute} | {thing: PickedEntity; npc?: never; route?: LitRoute};

/**
 * A pick as a selection: an NPC's by its index alone. Null for an NPC pick that names no focusable NPC: one without an
 * index, or one of another kind than the spawn its index is, which {@link resolveNpc} would not take for that spawn's.
 */
export function selectionOf(p: PickedEntity, spawns: ReadonlyMap<number, NpcSpawnInfo>): Selection | null {
    if (p.kind !== "npc") return {thing: p};
    if (p.serverIndex == null) return null;
    const spawn = spawns.get(p.serverIndex);
    return spawn && p.npcId != null && spawn.id !== p.npcId ? null : {npc: npcFocus(p.serverIndex)};
}

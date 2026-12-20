import {useEffect, useMemo, useState} from "react";
import {
    fetchNpcDefs,
    fetchNpcSpawns,
    type Footprint,
    npcEntries,
    npcFocus,
    type NpcDefInfo,
    type NpcSpawnInfo,
    type PickedEntity,
    playerEntries,
    resolveNpc,
    type ResolvedNpc,
    type SearchEntry,
    type SearchMarks,
    spawnsByIndex,
} from "@rsc-map-renderer/world3d";
import type {BotLive, MapEntity} from "./api";
import {noop} from "./errors";

/** The NPC spawns and definitions, by spawn server index and by id; empty and null until loaded. */
export interface NpcData {
    spawns: readonly NpcSpawnInfo[];
    byIndex: ReadonlyMap<number, NpcSpawnInfo>;
    defs: ReadonlyMap<number, NpcDefInfo> | null;
}

const NO_NPC_DATA: NpcData = {spawns: [], byIndex: new Map(), defs: null};

/** Loads the NPC spawns and definitions once `wanted`; the definitions stay null where the host serves none. */
export function useNpcData(wanted: boolean): NpcData {
    const [loadWanted, setLoadWanted] = useState(wanted);
    if (wanted && !loadWanted) setLoadWanted(true);
    const [data, setData] = useState(NO_NPC_DATA);
    useEffect(() => {
        if (!loadWanted) return;
        let alive = true;
        Promise.all([fetchNpcSpawns(), fetchNpcDefs().catch(() => null)]).then(([spawns, defs]) => {
            if (alive) {
                setData({spawns, byIndex: spawnsByIndex(spawns), defs: defs && new Map(defs.map((d) => [d.id, d]))});
            }
        }, noop);
        return () => {
            alive = false;
        };
    }, [loadWanted]);
    return data;
}

/**
 * What the search lists beyond the NPC spawns: the NPCs in the world that no spawn names (as spawns of their own
 * tile), then the bots, the players they see and the players `beyond` their sight, each player once by name.
 */
export function useSearchExtra(
    bots: readonly BotLive[],
    npcs: readonly MapEntity[],
    players: readonly MapEntity[],
    beyond: readonly {name?: string | null; x: number; z: number}[],
    spawns: ReadonlyMap<number, NpcSpawnInfo>,
): SearchEntry[] {
    const unspawned = useMemo(
        () =>
            npcEntries(
                npcs
                    .filter((n) => !spawns.has(n.serverIndex))
                    .map((n) => ({...n, minX: n.x, minZ: n.z, maxX: n.x, maxZ: n.z})),
            ),
        [npcs, spawns],
    );
    const people = useMemo(() => {
        const ours = playerEntries(
            bots.flatMap((b, i) =>
                b.position ? [{name: b.username, serverIndex: i, x: b.position.x, z: b.position.z}] : [],
            ),
        ).map((e) => ({...e, key: `bot:${e.title.toLowerCase()}`}));
        const named = new Set(ours.map((e) => e.title.toLowerCase()));
        const seen = playerEntries(players.filter((p) => !named.has(p.name?.toLowerCase() ?? "")));
        for (const e of seen) named.add(e.title.toLowerCase());
        const far = playerEntries(
            beyond
                .filter((g) => g.name != null && !named.has(g.name.toLowerCase()))
                .map((g, i) => ({...g, serverIndex: i})),
        ).map((e) => ({...e, key: `global:${e.title.toLowerCase()}`}));
        return [...ours, ...seen, ...far];
    }, [bots, players, beyond]);
    return useMemo(() => [...unspawned, ...people], [unspawned, people]);
}

/**
 * Where a search entry's camera goes, and what it picks: an NPC's entry goes to the NPC where it is now, its spawn
 * while it is not in the world. `names` spells a player's pick as the game does (the search capitalises them).
 */
export function searchGo(
    e: SearchEntry,
    npcs: readonly MapEntity[],
    spawns: ReadonlyMap<number, NpcSpawnInfo>,
    names: () => Iterable<string | null | undefined>,
): {x: number; z: number; pick: PickedEntity | null} {
    const now = e.npc ? resolveNpc(npcFocus(e.npc.serverIndex), npcs, spawns) : null;
    const at = {x: now?.x ?? e.x, z: now?.z ?? e.z};
    if (e.npc) {
        return {
            ...at,
            pick: {kind: "npc", name: e.title, npcId: e.npc.id, serverIndex: e.npc.serverIndex, inCombat: false},
        };
    }
    if (e.kind === "player") {
        const lc = e.title.toLowerCase();
        let name = e.title;
        for (const n of names()) {
            if (n?.toLowerCase() === lc) {
                name = n;
                break;
            }
        }
        return {...at, pick: {kind: "player", name, npcId: null, inCombat: false}};
    }
    if (e.kind === "object" || e.kind === "boundary") {
        const foot = e.kind === "object" ? (e.foot ?? {x0: e.x, z0: e.z, x1: e.x, z1: e.z}) : null;
        return {
            ...at,
            pick: {kind: e.kind, name: e.title, npcId: e.defId, inCombat: false, foot, at: {x: e.x, z: e.z}},
        };
    }
    return {...at, pick: null};
}

/** A pick as the world shows it now. */
export interface PickedNow {
    /** The picked NPC where it is, or its spawn while it is not in the world. */
    npc: ResolvedNpc | null;
    /** The picked player among the players the bots see. */
    seen: MapEntity | null;
    /** The bot the pick names, by its username. */
    bot: string | null;
    /** The picked NPC or player now; null once gone, and for anything else. */
    live: MapEntity | null;
}

/** Resolves a pick against the world, the bots and the spawns. */
export function usePickedNow(
    pick: PickedEntity | null,
    bots: Readonly<Record<string, BotLive>>,
    botNames: readonly string[],
    npcs: readonly MapEntity[],
    players: readonly MapEntity[],
    spawns: ReadonlyMap<number, NpcSpawnInfo>,
): PickedNow {
    const npc =
        pick?.kind === "npc" && pick.serverIndex != null ? resolveNpc(npcFocus(pick.serverIndex), npcs, spawns) : null;
    const lc = pick?.kind === "player" ? pick.name?.toLowerCase() : undefined;
    const bot = lc != null ? (botNames.find((n) => n.toLowerCase() === lc) ?? null) : null;
    const seen = useMemo(() => {
        if (pick?.kind !== "player") return null;
        // By index, and by name where both have one, so a newcomer given a gone player's index is not taken.
        const named = (p: MapEntity) => !lc || !p.name || p.name.toLowerCase() === lc;
        if (pick.serverIndex != null) {
            const byIndex = players.find((p) => p.serverIndex === pick.serverIndex && named(p));
            if (byIndex) return byIndex;
        }
        return lc ? (players.find((p) => p.name?.toLowerCase() === lc) ?? null) : null;
    }, [pick, lc, players]);
    // A bot no other bot sees, as its own feed has it.
    const botLive = bot ? bots[bot] : undefined;
    const asBot = useMemo((): MapEntity | null => {
        const b = botLive;
        return b?.position
            ? {
                  serverIndex: b.serverIndex ?? -1,
                  id: 0,
                  name: b.username,
                  x: b.position.x,
                  z: b.position.z,
                  inCombat: b.inCombat ?? false,
                  appearance: b.appearance,
                  combatLvl: b.combatLvl,
                  skulled: b.skulled,
                  hp: b.hits,
                  maxHp: b.maxHits,
              }
            : null;
    }, [botLive]);
    const live = pick?.kind === "npc" ? (npc?.live ?? null) : (seen ?? asBot);
    return {npc, seen, bot, live};
}

/**
 * The pick's keys: the views' (`npc:<index>`, `pl:<index>`), the 3D view's, which draws the bots apart from the players
 * they see under `bot:<name>`, and the search's; all null without a pick.
 */
export function selectionKeys(
    pick: PickedEntity | null,
    now: PickedNow,
): {key: string | null; key3d: string | null; search: string | null} {
    if (!pick) return {key: null, key3d: null, search: null};
    const key =
        pick.kind === "npc" && pick.serverIndex != null
            ? `npc:${pick.serverIndex}`
            : now.seen
              ? `pl:${now.seen.serverIndex}`
              : null;
    const asBot = now.bot != null && !now.seen;
    return {
        key,
        key3d: asBot ? `bot:${now.bot}` : key,
        search: asBot ? `bot:${now.bot?.toLowerCase()}` : (key?.replace(/^pl:/, "player:") ?? null),
    };
}

/** The tiles a still pick stands on, boxed by the views: an object's footprint, an item's or a boundary's tile. */
export function pickFoot(pick: PickedEntity | null): Footprint | null {
    if (!pick) return null;
    if (pick.kind === "object") return pick.foot ?? null;
    const at = pick.at;
    return (pick.kind === "item" || pick.kind === "boundary") && at ? {x0: at.x, z0: at.z, x1: at.x, z1: at.z} : null;
}

/** The search's marks with the picked NPC's spawn tile and wander zone, as the search draws a lit NPC's. */
export function useFocusMarks(marks: SearchMarks, now: PickedNow): SearchMarks {
    const spawn = now.npc?.spawn ?? null;
    const focus = useMemo(() => (spawn ? (npcEntries([spawn])[0] ?? null) : null), [spawn]);
    return useMemo(() => ({...marks, focus}), [marks, focus]);
}

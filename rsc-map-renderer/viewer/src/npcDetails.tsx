import type {CardRow} from "./picked";
import {idRow} from "./idRow.ts";
import type {MapEntity, NpcDefInfo, NpcSpawnInfo} from "./api";
import {spawnAt} from "./npcFocus";
import {FLOOR_NAME, FLOOR_TILES, wanderBox} from "./search/worldSearch";

/**
 * Everything known of an NPC, as rows: its definition id and spawn index, its spawn (by server index, which the spawn table fixes)
 * with its wander box, its definition's respawn, combat stats and examine text, how many spawns it has, and, given
 * `live`, where it stands now, its hits and whether it fights. The same rows describe a spawn nobody sees.
 */
export function npcDetailRows(
    npc: {npcId: number | null; serverIndex?: number | null; inCombat?: boolean},
    spawns: readonly NpcSpawnInfo[],
    defs: ReadonlyMap<number, NpcDefInfo> | null,
    live: MapEntity | null = null,
): CardRow[] {
    const rows: CardRow[] = [];
    const id = npc.npcId;
    const i = npc.serverIndex;
    // A spawn of another definition at the index means a stale pick.
    const at = spawnAt(spawns, i);
    const spawn = at?.id === id ? at : null;
    const ids = idRow(id, i);
    if (ids) rows.push(ids);
    if (live) {
        const floor = Math.floor(live.z / FLOOR_TILES);
        rows.push({
            label: "at",
            value: `${live.x}, ${live.z}` + (floor > 0 ? ` (${FLOOR_NAME[floor]})` : ""),
            copy: `${live.x}, ${live.z}`,
        });
        if (live.hp != null && live.maxHp != null) rows.push({label: "hp", value: `${live.hp}/${live.maxHp}`});
    }
    if (spawn) {
        const floor = Math.floor(spawn.z / FLOOR_TILES);
        rows.push({
            label: "spawn",
            value: `${spawn.x}, ${spawn.z}` + (floor > 0 ? ` (${FLOOR_NAME[floor]})` : ""),
            copy: `${spawn.x}, ${spawn.z}`,
        });
        const box = wanderBox(spawn);
        const radius = Math.max(spawn.x - box.x0, box.x1 - spawn.x, spawn.z - box.z0, box.z1 - spawn.z);
        rows.push({label: "radius", value: String(radius)});
        rows.push({
            label: "wander",
            value: `${box.x0}, ${box.z0} – ${box.x1}, ${box.z1}`,
            copy: `${box.x0}, ${box.z0}, ${box.x1}, ${box.z1}`,
        });
    }
    const def = id != null ? defs?.get(id) : undefined;
    if (def) {
        rows.push({
            label: "respawn",
            value: def.respawnSeconds > 0 ? `${def.respawnSeconds}s` : "never",
            copy: String(def.respawnSeconds),
        });
        if (def.attackable) {
            rows.push({label: "combat", value: String(def.combatLevel)});
            rows.push({label: "hits", value: String(def.hits)});
            rows.push({
                label: "stats",
                value: `att ${def.attack} · str ${def.strength} · def ${def.defense}`,
                copy: `${def.attack}, ${def.strength}, ${def.defense}`,
            });
            if (def.maxHit >= 0) rows.push({label: "max hit", value: String(def.maxHit)});
            rows.push({label: "aggro", value: def.aggressive ? "yes" : "no"});
        } else {
            rows.push({label: "combat", value: "not attackable"});
        }
        if (def.members) rows.push({label: "members", value: "yes"});
        if (def.description) rows.push({label: "examine", value: def.description});
    }
    if (id != null) rows.push({label: "spawns", value: String(spawns.filter((s) => s.id === id).length)});
    if (live?.inCombat ?? npc.inCombat) rows.push({label: "state", value: "in combat"});
    return rows;
}

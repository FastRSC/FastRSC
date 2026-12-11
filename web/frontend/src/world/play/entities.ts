// The client's NPC, scenery and boundary definitions (:stock-ui's entities.json, tools/stock-ui ClientDefs) under a
// realm's flags, as the world menus and the controller read them.
import type {ClientFlags} from "../stock/model.ts";
import type {MenuDefs, NpcDef, SceneryDef} from "./worldMenu.ts";

type NpcRow = [string, string, string | null, string | null, boolean, number, number, number, number];
type ObjectRow = [string, string, string, string, number, number];
type DoorRow = [string, string, string, string];
type Kind = "npcs" | "objects" | "doors";
/** A flag's changes: by kind, by id, by field index, the value with the flag on. */
type Diff = Partial<Record<Kind, Record<string, Record<string, unknown>>>>;

export interface EntitiesJson {
    npcs: NpcRow[];
    objects: ObjectRow[];
    doors: DoorRow[];
    flags: Record<string, Diff>;
}

/** The flags entities.json carries changes for, by the page's names. */
type EntityFlag =
    | "rightClickBank"
    | "rightClickTrade"
    | "spawnAuctionNpcs"
    | "openpkPoints"
    | "improvedItemObjectNames"
    | "leftclickWebs"
    | "batchProgression";

export interface ClientEntities {
    npc: (id: number) => NpcDef | null;
    object: (id: number) => (SceneryDef & {w: number; h: number}) | null;
    door: (id: number) => SceneryDef | null;
}

/** Rune Mysteries' quest, and the NPCs whose commands it changes once done (updateQuestCommandOptions, :18848-18866). */
const RUNE_MYSTERIES = 50;
const AUBURY = 54;
const SEDRIDOR = 803;

/**
 * The definitions as the client holds them on a realm of `flags`; `questDone(id)`, whether a quest is done, for the
 * NPC commands the client changes after it (orsc/mudclient.java:18848-18866 at 273e630b6).
 */
export function entitiesFor(
    json: EntitiesJson,
    flags: ClientFlags,
    questDone: (id: number) => boolean,
): ClientEntities {
    const rows: Record<Kind, unknown[][]> = {
        npcs: json.npcs.map((r) => [...r]),
        objects: json.objects.map((r) => [...r]),
        doors: json.doors.map((r) => [...r]),
    };
    for (const [flag, diff] of Object.entries(json.flags)) {
        if (!flags[flag as EntityFlag]) continue;
        for (const kind of ["npcs", "objects", "doors"] as const) {
            for (const [id, fields] of Object.entries(diff[kind] ?? {})) {
                const row = rows[kind][Number(id)];
                for (const [f, v] of Object.entries(fields)) row[Number(f)] = v;
            }
        }
    }
    const npcs = rows.npcs.map((r): NpcDef => {
        const [name, description, command1, command2, attackable, attack, strength, defense, hits] = r as NpcRow;
        return {name, description, command1: command1 ?? "", command2, attackable, attack, strength, defense, hits};
    });
    const runeMysteries = (id: number, d: NpcDef): NpcDef => {
        if (!flags.runecraft || !questDone(RUNE_MYSTERIES)) return d;
        if (id === AUBURY) return {...d, command1: "Teleport", command2: flags.rightClickTrade ? "Trade" : d.command2};
        if (id === SEDRIDOR) return {...d, command1: "Teleport"};
        return d;
    };
    return {
        npc: (id) => {
            const d = npcs[id] as NpcDef | undefined;
            return d ? runeMysteries(id, d) : null;
        },
        object: (id) => {
            const r = rows.objects[id] as ObjectRow | undefined;
            return r ? {name: r[0], description: r[1], command1: r[2], command2: r[3], w: r[4], h: r[5]} : null;
        },
        door: (id) => {
            const r = rows.doors[id] as DoorRow | undefined;
            return r ? {name: r[0], description: r[1], command1: r[2], command2: r[3]} : null;
        },
    };
}

/** The menus' definitions: the entities, and the items' names. */
export function menuDefsOf(e: ClientEntities, itemName: (id: number) => string): MenuDefs {
    return {npc: e.npc, object: e.object, door: e.door, itemName};
}

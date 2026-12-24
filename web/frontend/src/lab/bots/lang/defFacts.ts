// A def's facts as a script reads them (`ItemId.X.value`, a scenery's `gives`), from the realm's game data.

import {
    defName,
    item as itemData,
    npc as npcData,
    PRAYER_LEVELS,
    scenery as sceneryData,
    spell as spellData,
    wall as wallData,
} from "../gamedata/index.ts";
import type {Realm} from "./api.ts";
import {defValue, type Def, type Value} from "./value.ts";

/** A def's facts, the realm's game data; the def of a thing kept since it left view has none: "", NaN, false, none. */
export function defFact(d: Def, name: string, realm: Realm): Value {
    const none = d.id < 0;
    const defs = (ids: readonly number[]) => ids.map((id) => defValue("item", id));
    if (name === "kind") return `${d.def}Def`;
    if (name === "id") return d.id;
    if (name === "name") return none ? "" : defName(d.def, d.id);
    switch (d.def) {
        case "item": {
            const i = none ? null : itemData(d.id, realm);
            switch (name) {
                case "commands":
                    return [...(i?.commands ?? [])];
                case "stackable":
                case "members":
                case "wearable":
                    return i?.[name] ?? false;
                case "value":
                case "heals":
                case "wieldLevel":
                    return i?.[name] ?? NaN;
                case "wieldSkill":
                    return i?.wieldSkill ?? "";
            }
            break;
        }
        case "npc": {
            const n = none ? null : npcData(d.id, realm);
            switch (name) {
                case "commands":
                    return [...(n?.commands ?? [])];
                case "combatLevel":
                case "maxHit":
                case "attack":
                case "strength":
                case "defense":
                case "hits":
                    return n?.[name] ?? NaN;
            }
            break;
        }
        case "scenery": {
            const s = none ? null : sceneryData(d.id, realm);
            switch (name) {
                case "commands":
                    return [...(s?.commands ?? [])];
                case "width":
                case "height":
                    return s?.[name] ?? NaN;
                case "level":
                    return s?.gathers[0]?.level ?? NaN;
                case "gives":
                    return defs(s?.gathers[0]?.gives ?? []);
                case "level2":
                    return s?.gathers[1]?.level ?? NaN;
                case "gives2":
                    return defs(s?.gathers[1]?.gives ?? []);
            }
            break;
        }
        case "wall":
            if (name === "commands") return none ? [] : [...wallData(d.id, realm).commands];
            break;
        case "prayer":
            if (name === "level") return none ? NaN : PRAYER_LEVELS[d.id];
            break;
        case "spell":
            if (name === "level") return none ? NaN : spellData(d.id).level;
            break;
    }
    throw new Error(`a ${d.def} def's ${name}`);
}

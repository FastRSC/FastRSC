// The world's right-click menu as the custom client builds it (Client_Base orsc/mudclient.java at 273e630b6: drawUiTab0,
// :7749-8130, and addPlayerToMenu, :1371-1510): an entry for each player, NPC, ground item, scenery and boundary under
// the pointer, then the ground tile's, each with its label, coloured actor, MenuItemAction priority and what choosing it
// does. Line numbers are mudclient.java's unless a comment names another file.
import {nameKey} from "../own/client.ts";
import {type Command, INVENTORY_SLOTS, type Targeting} from "../stock/model.ts";
import type {Under} from "./types.ts";

/** A scenery's or boundary's definition as the client's EntityHandler holds it. */
export interface SceneryDef {
    name: string;
    description: string;
    command1: string;
    command2: string;
}

/** An NPC's definition as the client's EntityHandler holds it: `command2` null for none. */
export interface NpcDef {
    name: string;
    description: string;
    command1: string;
    command2: string | null;
    attackable: boolean;
    attack: number;
    strength: number;
    defense: number;
    hits: number;
}

export interface MenuDefs {
    npc(id: number): NpcDef | null;
    object(id: number): SceneryDef | null;
    door(id: number): SceneryDef | null;
    /** An item's name, EntityHandler.getItemDef(id).getName(). */
    itemName(id: number): string;
}

/** A player in the character's view: its server index, tile, name and combat level. */
export interface MenuPlayer {
    index: number;
    x: number;
    z: number;
    name: string;
    level: number;
}

/** An NPC in the character's view: the index its client knows it by, its tile and id. */
export interface MenuNpc {
    index: number;
    x: number;
    z: number;
    id: number;
}

/** What the character's client knows that its menus read. Tiles absolute, z with its floor's rows. */
export interface MenuScene {
    self: {x: number; z: number; level: number};
    /** playerStatBase: attack, defense, strength, hits first. */
    base: readonly number[];
    /** The player or NPC under one of {@link Under.mobs}' keys, null for one the view no longer holds or the self. */
    player(key: string): MenuPlayer | null;
    npc(key: string): MenuNpc | null;
    members: boolean;
    /** The Android client's menus: no ground item Examine (:7948). */
    android: boolean;
    /**
     * On a realm with parties (S_WANT_PARTIES) and in one, the client's party arrays its player menus read (:1450-1480):
     * the five names (empty where the client's arrays never held one), and the first member's partyMembersTotal. Null
     * otherwise.
     */
    party?: {names: readonly string[]; total: number} | null;
}

export type AddEntry = (label: string, actor: string, priority: number, command: Command | null) => void;

/** MenuItemAction's priorities (orsc/enumerations/MenuItemAction.java). */
export const PRIORITY = {
    REPORT_ABUSE: 2833,
    PLAYER_PARTY_INVITE: 2850,
    PLAYER_FOLLOW: 2820,
    PLAYER_TRADE: 2810,
    PLAYER_DUEL: 2806,
    PLAYER_ATTACK_SIMILAR: 805,
    PLAYER_ATTACK_DIVERGENT: 2805,
    PLAYER_USE_ITEM: 810,
    PLAYER_CAST_SPELL: 800,
    CANCEL: 4000,
    WALL_CAST_SPELL: 300,
    WALL_USE_ITEM: 310,
    WALL_COMMAND1: 320,
    WALL_COMMAND2: 2300,
    WALL_EXAMINE: 3300,
    OBJECT_USE_ITEM: 410,
    OBJECT_COMMAND1: 420,
    OBJECT_COMMAND2: 2400,
    OBJECT_EXAMINE: 3400,
    OBJECT_CAST_SPELL: 400,
    GROUND_ITEM_CAST_SPELL: 200,
    GROUND_ITEM_TAKE: 220,
    GROUND_ITEM_EXAMINE: 3200,
    GROUND_ITEM_USE_ITEM: 210,
    NPC_CAST_SPELL: 700,
    NPC_ATTACK1: 715,
    NPC_ATTACK2: 2715,
    NPC_TALK_TO: 720,
    NPC_COMMAND1: 725,
    NPC_COMMAND2: 833,
    NPC_EXAMINE: 3700,
    NPC_USE_ITEM: 710,
    SELF_CAST_SPELL: 1000,
    LANDSCAPE_CAST_SPELL: 900,
    LANDSCAPE_WALK_HERE: 920,
    ITEM_CAST_SPELL: 600,
    ITEM_USE_ITEM: 610,
} as const;

/** A floor's rows: a tile's row on its floor is its z less its floor's. */
const FLOOR_ROWS = 944;
/** The client's world offsets, as the server sends them (PacketHandler.java:1971-1979): x 2304, z 1776 less floors. */
const OFFSET_X = 2304;
const OFFSET_Z = 1776;
/** The wilderness's edge in the client's own z (:1373, :5498). */
const WILDERNESS_Z = 2203;
const WILDERNESS_EAST = 2640;
/** The NPC whose Attack is coloured white near the player's level, and always first in the wilderness (:7995, :8031). */
const SPECIAL_NPC = 804;

/** The client's own z of a tile (midRegionBaseZ + local z + worldOffsetZ). */
const clientZ = (z: number) => (((z % FLOOR_ROWS) + FLOOR_ROWS) % FLOOR_ROWS) + OFFSET_Z;

/** How deep in the wilderness the client counts a tile, above 0 within it (:5498-5501, :1373-1376). */
export function wildernessDepth(x: number, z: number): number {
    if (x + OFFSET_X >= WILDERNESS_EAST) return -50;
    return WILDERNESS_Z - clientZ(z);
}

/** The colour code of a level difference, the viewer's less the other's (:1386-1416, :7978-8008). */
function levelColour(delta: number, none: string): string {
    let c = none;
    if (delta < 0) c = "@or1@";
    if (delta < -3) c = "@or2@";
    if (delta < -6) c = "@or3@";
    if (delta < -9) c = "@red@";
    if (delta > 0) c = "@gr1@";
    if (delta > 3) c = "@gr2@";
    if (delta > 6) c = "@gr3@";
    if (delta > 9) c = "@gre@";
    return c;
}

/** "Use X with" (:7810) or "Cast X on" (:7806). */
function verb(t: Targeting): string {
    return t.kind === "item" ? `Use ${t.name} with` : `Cast ${t.name} on`;
}

/**
 * The entries for what is under the pointer, added in the client's order: each mob, ground item, boundary and scenery,
 * then the spell's self cast, then the ground tile's.
 */
export function worldMenu(
    under: Under,
    scene: MenuScene,
    defs: MenuDefs,
    targeting: Targeting | null,
    add: AddEntry,
): void {
    const spell = targeting?.kind === "spell" ? targeting : null;
    const item = targeting?.kind === "item" ? targeting : null;
    for (const m of under.mobs) {
        if (m.kind === "player") {
            const p = scene.player(m.key);
            if (p) playerEntries(p, scene, targeting, add);
        } else {
            const n = scene.npc(m.key);
            if (n) npcEntries(n, scene, defs, targeting, add);
        }
    }
    for (const g of under.items) {
        const actor = "@lre@" + defs.itemName(g.id);
        if (spell) {
            if (spell.type === 3) {
                add(verb(spell), actor, PRIORITY.GROUND_ITEM_CAST_SPELL, {
                    kind: "cast_ground",
                    spell: spell.spell,
                    x: g.x,
                    z: g.z,
                    id: g.id,
                });
            }
        } else if (item) {
            add(verb(item), actor, PRIORITY.GROUND_ITEM_USE_ITEM, {
                kind: "use_on_ground",
                slot: item.index,
                x: g.x,
                z: g.z,
                id: g.id,
            });
        } else {
            add("Take", actor, PRIORITY.GROUND_ITEM_TAKE, {kind: "ground_take", x: g.x, z: g.z, id: g.id});
            if (!scene.android)
                add("Examine", actor, PRIORITY.GROUND_ITEM_EXAMINE, {kind: "examine", of: "ground", id: g.id});
        }
    }
    // One set of entries for each boundary and scenery however many of its faces are under the pointer (:7783, :7848).
    const walls = new Set<string>();
    for (const w of under.walls) {
        const k = `${w.x},${w.z},${w.dir}`;
        if (walls.has(k)) continue;
        walls.add(k);
        const def = defs.door(w.id);
        if (!def) continue;
        const actor = "@cya@" + def.name;
        if (spell) {
            if (spell.type === 4) {
                add(verb(spell), actor, PRIORITY.WALL_CAST_SPELL, {
                    kind: "cast_boundary",
                    spell: spell.spell,
                    x: w.x,
                    z: w.z,
                    dir: w.dir,
                });
            }
        } else if (item) {
            const worn = item.index > INVENTORY_SLOTS;
            add(verb(item), actor, PRIORITY.WALL_USE_ITEM, {
                kind: "use_on_boundary",
                slot: worn ? -1 : item.index,
                x: w.x,
                z: w.z,
                dir: w.dir,
                ...(worn ? {id: item.id} : {}),
            });
        } else {
            const at = {x: w.x, z: w.z, dir: w.dir};
            if (def.command1.toLowerCase() !== "walkto") {
                add(def.command1, actor, PRIORITY.WALL_COMMAND1, {kind: "boundary_command1", ...at});
            }
            if (def.command2.toLowerCase() !== "examine") {
                add(def.command2, actor, PRIORITY.WALL_COMMAND2, {kind: "boundary_command2", ...at});
            }
            add("Examine", actor, PRIORITY.WALL_EXAMINE, {kind: "examine", of: "boundary", id: w.id});
        }
    }
    const objects = new Set<string>();
    for (const o of under.objects) {
        const k = `${o.x},${o.z}`;
        if (objects.has(k)) continue;
        objects.add(k);
        const def = defs.object(o.id);
        if (!def) continue;
        const actor = "@cya@" + def.name;
        if (spell) {
            if (spell.type === 5) {
                add(verb(spell), actor, PRIORITY.OBJECT_CAST_SPELL, {
                    kind: "cast_object",
                    spell: spell.spell,
                    x: o.x,
                    z: o.z,
                });
            }
        } else if (item) {
            add(verb(item), actor, PRIORITY.OBJECT_USE_ITEM, {kind: "use_on_object", slot: item.index, x: o.x, z: o.z});
        } else {
            if (def.command1.toLowerCase() !== "walkto") {
                add(def.command1, actor, PRIORITY.OBJECT_COMMAND1, {kind: "object_command1", x: o.x, z: o.z});
            }
            if (def.command2.toLowerCase() !== "examine") {
                add(def.command2, actor, PRIORITY.OBJECT_COMMAND2, {kind: "object_command2", x: o.x, z: o.z});
            }
            add("Examine", actor, PRIORITY.OBJECT_EXAMINE, {kind: "examine", of: "object", id: o.id});
        }
    }
    // :8092-8095.
    if (spell && spell.type <= 1) {
        add(`Cast ${spell.name} on self`, "", PRIORITY.SELF_CAST_SPELL, {kind: "cast_self", spell: spell.spell});
    }
    // :8097-8114.
    const tile = under.tile;
    if (tile) {
        if (spell) {
            if (spell.type === 6) {
                add(`Cast ${spell.name} on ground`, "", PRIORITY.LANDSCAPE_CAST_SPELL, {
                    kind: "cast_land",
                    spell: spell.spell,
                    x: tile.x,
                    z: tile.z,
                });
            }
        } else if (!item) {
            add("Walk here", "", PRIORITY.LANDSCAPE_WALK_HERE, {kind: "walk_here", x: tile.x, z: tile.z});
        }
    }
}

/**
 * Whether the party's entries name the player a member (:1452-1476): the five names in turn, each with a size it needs
 * of the first member's total (the first two of more than one), the first that fits taken.
 */
function partyMember(name: string, party: {names: readonly string[]; total: number}): boolean {
    const key = nameKey(name);
    const needs = [1, 1, 2, 3, 4];
    for (let i = 0; i < 5; i++) {
        if (key !== null && key === nameKey(party.names[i]) && party.total > needs[i]) return true;
    }
    return false;
}

/** addPlayerToMenu (:1371-1510), without the staff's entries. */
function playerEntries(p: MenuPlayer, scene: MenuScene, targeting: Targeting | null, add: AddEntry): void {
    const delta = scene.self.level > 0 && p.level > 0 ? scene.self.level - p.level : 0;
    const actor = `@whi@${p.name} @whi@${levelColour(delta, "")}(level-${p.level})`;
    if (targeting?.kind === "spell") {
        if (targeting.type === 1 || targeting.type === 2) {
            add(verb(targeting), actor, PRIORITY.PLAYER_CAST_SPELL, {
                kind: "cast_player",
                spell: targeting.spell,
                index: p.index,
            });
        }
        return;
    }
    if (targeting?.kind === "item") {
        add(verb(targeting), actor, PRIORITY.PLAYER_USE_ITEM, {
            kind: "use_on_player",
            slot: targeting.index,
            index: p.index,
        });
        return;
    }
    if (wildernessDepth(scene.self.x, scene.self.z) > 0 && clientZ(p.z) < WILDERNESS_Z) {
        const similar = delta >= 0 && delta < 5;
        add("Attack", actor, similar ? PRIORITY.PLAYER_ATTACK_SIMILAR : PRIORITY.PLAYER_ATTACK_DIVERGENT, {
            kind: "player_attack",
            index: p.index,
        });
    } else if (scene.members) {
        add("Duel with", actor, PRIORITY.PLAYER_DUEL, {kind: "player_duel", index: p.index});
    }
    add("Trade with", actor, PRIORITY.PLAYER_TRADE, {kind: "player_trade", index: p.index});
    add("Follow", actor, PRIORITY.PLAYER_FOLLOW, {kind: "player_follow", index: p.index});
    // In a party, one who is not of it is invited (:1450-1480, sent as handleMenuItemClicked sends it, :13620-13627).
    if (scene.party && !partyMember(p.name, scene.party)) {
        add("Invite to party", actor, PRIORITY.PLAYER_PARTY_INVITE, {kind: "player_party_invite", index: p.index});
    }
    // Report abuse opens the client's own report window, which the page has not.
    add("Report abuse", actor, PRIORITY.REPORT_ABUSE, null);
}

/** :7974-8087. */
function npcEntries(n: MenuNpc, scene: MenuScene, defs: MenuDefs, targeting: Targeting | null, add: AddEntry): void {
    const def = defs.npc(n.id);
    if (!def) return;
    const name = "@yel@" + def.name;
    let level = "";
    let delta = 0;
    if (def.attackable) {
        const npcLevel = Math.trunc((def.strength + def.attack + def.defense + def.hits) / 4);
        const b = scene.base;
        const playerLevel = Math.trunc(((b[3] ?? 0) + (b[2] ?? 0) + (b[1] ?? 0) + (b[0] ?? 0) + 27) / 4);
        delta = playerLevel - npcLevel;
        const colour = delta === -1 && n.id === SPECIAL_NPC ? "@whi@" : levelColour(delta, "@yel@");
        level = ` ${colour}(level-${npcLevel})`;
    }
    if (targeting?.kind === "spell") {
        if (targeting.type === 2) {
            add(verb(targeting), name, PRIORITY.NPC_CAST_SPELL, {
                kind: "cast_npc",
                spell: targeting.spell,
                index: n.index,
            });
        }
        return;
    }
    if (targeting?.kind === "item") {
        add(verb(targeting), name, PRIORITY.NPC_USE_ITEM, {kind: "use_on_npc", slot: targeting.index, index: n.index});
        return;
    }
    if (def.attackable) {
        const attack = {kind: "npc_attack", index: n.index} as const;
        const byLevel = delta >= 0 ? PRIORITY.NPC_ATTACK1 : PRIORITY.NPC_ATTACK2;
        if (n.id === SPECIAL_NPC) {
            const wild = wildernessDepth(scene.self.x, scene.self.z) > 0;
            const priority = delta >= -1 && wild ? PRIORITY.NPC_ATTACK1 : byLevel;
            add("Attack", "@whi@" + def.name + level, priority, attack);
        } else {
            add("Attack", name + level, byLevel, attack);
        }
    }
    add("Talk-to", name, PRIORITY.NPC_TALK_TO, {kind: "npc_talk", index: n.index});
    if (def.command1 !== "") add(def.command1, name, PRIORITY.NPC_COMMAND1, {kind: "npc_command1", index: n.index});
    if (def.command2 != null) add(def.command2, name, PRIORITY.NPC_COMMAND2, {kind: "npc_command2", index: n.index});
    add("Examine", name, PRIORITY.NPC_EXAMINE, {kind: "examine", of: "npc", id: n.id});
}

/**
 * Menu.sort (orsc/graphics/gui/Menu.java:399) by ArrayUtil.quickSort (orsc/util/ArrayUtil.java:63-97): by priority,
 * lowest first, entries of one priority in the order that quick sort leaves them, which is the client's.
 */
export function sortMenu<E extends {priority: number}>(entries: readonly E[]): E[] {
    const items = [...entries];
    const priority = items.map((e) => e.priority);
    quickSort(items, priority, 0, priority.length - 1);
    return items;
}

function quickSort(items: unknown[], priority: number[], left: number, right: number): void {
    if (right <= left) return;
    const mid = Math.trunc((right + left) / 2);
    let pivot = left;
    const midPriority = priority[mid];
    priority[mid] = priority[right];
    priority[right] = midPriority;
    const midItem = items[mid];
    items[mid] = items[right];
    items[right] = midItem;
    const odd = midPriority === 0x7fffffff ? 0 : 1;
    for (let i = left; i < right; i++) {
        if ((i & odd) + midPriority > priority[i]) {
            const p = priority[i];
            priority[i] = priority[pivot];
            priority[pivot] = p;
            const e = items[i];
            items[i] = items[pivot];
            items[pivot++] = e;
        }
    }
    priority[right] = priority[pivot];
    priority[pivot] = midPriority;
    items[right] = items[pivot];
    items[pivot] = midItem;
    quickSort(items, priority, left, pivot - 1);
    quickSort(items, priority, pivot + 1, right);
}

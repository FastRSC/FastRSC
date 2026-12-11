// The play controller (docs/2026-11-24-world-map.md §7.8): everything the stock GUI and the world's menus name goes
// through it while the page plays a character. What the client sends, it sends through the granted control: a walk
// first where the client walks (walkToActionSource and its kin), then the action's packet; what the client keeps to
// itself (the item or spell chosen, examine lines, its tabs) it does here. Line numbers are Client_Base
// orsc/mudclient.java's at 273e630b6 unless a comment names another file.
import type {GuiEffect} from "../stock/screen.ts";
import {type Command, type GuiModel, hasRunes, INVENTORY_SLOTS, type Targeting} from "../stock/model.ts";
import {INVENTORY_TAB, MAGIC_TAB} from "../stock/gui.ts";
import type {WalkTarget} from "./types.ts";
import {wildernessDepth} from "./worldMenu.ts";

/** What the character's client holds of the world, its own view: tiles absolute. */
export interface PlayView {
    self: {x: number; z: number};
    /** Whether the client's lists hold the player or NPC of this server index (getServerPlayer, getServerNPC). */
    holds(npc: boolean, index: number): boolean;
    /** The scenery whose anchor is the tile: its id and direction. */
    sceneryAt(x: number, z: number): {id: number; dir: number} | null;
    /** The boundary on the tile's side `dir`. */
    boundaryAt(x: number, z: number, dir: number): {id: number} | null;
}

/** The client's definitions the controller reads. */
export interface PlayDefs {
    spell(
        id: number,
    ): {name: string; level: number; type: number; runes: readonly (readonly [number, number])[]} | null;
    /** A scenery's footprint as the client's GameObjectDef gives it. */
    objectSize(id: number): {w: number; h: number};
    npcDescription(id: number): string;
    objectDescription(id: number): string;
    doorDescription(id: number): string;
    /** A ground item's description (GROUND_ITEM_EXAMINE, mudclient.java:13219-13223). */
    itemDescription(id: number): string;
    /** An item's name, EntityHandler.getItemDef(id).getName(). */
    itemName(id: number): string;
}

export interface PlayDeps {
    /** Whether the world granted the control: nothing is sent, and nothing done, before. */
    granted(): boolean;
    /** Sends a command's packets through the control. */
    send(c: Command): void;
    /** The client's walk to a target from where the character stands, or null where it finds no path. */
    walk(target: WalkTarget): Command | null;
    /** The minimap's walk to a tile (walkToArea), or null where it finds no path. */
    minimapWalk(x: number, z: number): Command | null;
    view(): PlayView | null;
    /** What the client holds for its panels: the inventory, stats, flags, equipment. */
    model(): GuiModel | null;
    defs: PlayDefs;
    /** A line the client shows itself in its chat box (showMessage), with MessageType's id: 0 GAME. */
    message(text: string, type: number): void;
    /** Told when the item or spell chosen changes. */
    changed(): void;
}

/** MessageType ids (orsc/enumerations/MessageType.java). */
const GAME = 0;

/** The spells a cast opens the inventory for (inventorySpellList, :231). */
const INVENTORY_SPELLS = [3, 10, 13, 21, 24, 28, 30, 42];
/** Curse and enfeeble, which runecraft casts on talismans outside the wilderness (:18873-18877). */
const TALISMAN_SPELLS = [9, 44];
/** The cast after which the client leaves the inventory open (:13332). */
const KEEPS_INVENTORY = 16;

const UNEQUIP_FIRST = "Please unequip your item and try again.";

export class PlayController {
    private chosen: Targeting | null = null;
    private driver: {user: (c: Command) => void} | null = null;
    private readonly deps: PlayDeps;

    constructor(deps: PlayDeps) {
        this.deps = deps;
    }

    /** The item or spell chosen, which the menus offer the targets of. */
    get targeting(): Targeting | null {
        return this.chosen;
    }

    /** Lets the choice and the driver go: control ended, or another character played. */
    reset(): void {
        this.choose(null);
        this.stopDriver();
    }

    /**
     * Hands the walking to a driver outside the GUI (the map's "Walk to"): it sends its walks and crossings through the
     * returned function while the control is granted and it is the driver. `user` hears each command of the player's
     * that sends, before it goes, as a walk of the client's own ends when the player clicks anything that sends
     * (docs/2026-11-24-world-map.md §7.8, Walk to): the driver decides whether that ends it. A new driver replaces the
     * last.
     */
    drive(user: (c: Command) => void): (c: Command) => boolean {
        const driver = {user};
        this.driver = driver;
        return (c) => {
            if (this.driver !== driver || !this.deps.granted()) return false;
            this.deps.send(c);
            return true;
        };
    }

    /** Lets the driver go: nothing it sends goes after. */
    stopDriver(): void {
        this.driver = null;
    }

    /** A command of the player's: the driver hears it first. */
    private send(c: Command): void {
        this.driver?.user(c);
        this.deps.send(c);
    }

    private choose(t: Targeting | null): void {
        if (t === this.chosen) return;
        this.chosen = t;
        this.deps.changed();
    }

    /** A command a GUI element or a world menu entry named: what the client does with it, and to its own GUI. */
    command(c: Command): GuiEffect | undefined {
        if (!this.deps.granted()) return;
        const d = this.deps;
        switch (c.kind) {
            case "inv_use": {
                const slot = d.model()?.inventory[c.slot];
                if (!slot) return;
                this.choose({kind: "item", index: c.slot, id: slot.id, name: d.defs.itemName(slot.id)});
                return {tab: 0};
            }
            case "equipment_use": {
                const worn = d.model()?.equipment.get(c.slot);
                if (!worn) return;
                this.choose({
                    kind: "item",
                    index: INVENTORY_SLOTS + c.slot,
                    id: worn.id,
                    name: d.defs.itemName(worn.id),
                });
                return {tab: 0};
            }
            case "cast_spell":
                return this.pickSpell(c.spell);
            case "cancel_target":
                this.choose(null);
                return;
            case "examine": {
                const text =
                    c.of === "npc"
                        ? d.defs.npcDescription(c.id)
                        : c.of === "object"
                          ? d.defs.objectDescription(c.id)
                          : c.of === "boundary"
                            ? d.defs.doorDescription(c.id)
                            : d.defs.itemDescription(c.id);
                d.message(text, GAME);
                return;
            }
            case "inv_examine":
                // The GUI says it (gui.ts).
                return;
            case "walk_here": {
                // A walk sent shows the yellow cross (:13668-13675).
                return this.walkTo({kind: "tile", x: c.x, z: c.z}) ? {cross: "yellow"} : undefined;
            }
            case "walk_minimap": {
                const walk = d.minimapWalk(c.x, c.z);
                if (!walk) return;
                this.send(walk);
                return {cross: "red"};
            }
            // :13412-13443; the GUI says "Dropping" (gui.ts).
            case "inv_drop":
            case "inv_drop_all":
                this.send(c);
                this.choose(null);
                return {tab: 0};
            case "cast_item": {
                // :13328-13338.
                this.send(c);
                this.choose(null);
                return c.spell === KEEPS_INVENTORY ? undefined : {tab: MAGIC_TAB};
            }
            case "use_on_item": {
                if (this.wornTab(c.slot) || this.wornTab(c.target)) {
                    d.message(UNEQUIP_FIRST, GAME);
                    return;
                }
                this.send(c);
                this.choose(null);
                return;
            }
            case "cast_self":
                this.send(c);
                this.choose(null);
                return;
            // Sent without a walk (:13608-13633).
            case "player_trade":
            case "player_duel":
            case "player_follow":
                this.send(c);
                return;
            case "npc_talk":
            case "npc_command1":
            case "npc_command2":
            case "npc_attack":
            case "cast_npc":
            case "use_on_npc": {
                if (c.kind === "use_on_npc" && this.wornTab(c.slot)) {
                    this.unequipFirst();
                    return;
                }
                if (d.view()?.holds(true, c.index) !== true) return;
                return this.act({kind: "mob", npc: true, index: c.index}, c);
            }
            case "player_attack":
            case "cast_player":
            case "use_on_player": {
                if (c.kind === "use_on_player" && this.wornTab(c.slot)) {
                    this.unequipFirst();
                    return;
                }
                if (d.view()?.holds(false, c.index) !== true) return;
                return this.act({kind: "mob", npc: false, index: c.index}, c);
            }
            case "ground_take":
            case "cast_ground":
            case "use_on_ground":
                if (c.kind === "use_on_ground" && this.wornTab(c.slot)) {
                    this.unequipFirst();
                    return;
                }
                return this.act({kind: "item", x: c.x, z: c.z}, c);
            case "object_command1":
            case "object_command2":
            case "cast_object":
            case "use_on_object": {
                const o = d.view()?.sceneryAt(c.x, c.z);
                if (!o) return;
                const {w, h} = d.defs.objectSize(o.id);
                return this.act({kind: "object", x: c.x, z: c.z, w, h, dir: o.dir, id: o.id}, c);
            }
            case "boundary_command1":
            case "boundary_command2":
            case "cast_boundary":
            case "use_on_boundary": {
                const b = d.view()?.boundaryAt(c.x, c.z, c.dir);
                return this.act({kind: "boundary", x: c.x, z: c.z, dir: c.dir, id: b?.id ?? -1}, c);
            }
            // walkToActionSource with its entity walk (:13657-13666).
            case "cast_land":
                return this.act({kind: "tile", x: c.x, z: c.z, entity: true}, c);
            // The client's own, not the player's: no walk ends for it.
            case "heartbeat":
                d.send(c);
                return;
            default:
                this.send(c);
                return;
        }
    }

    /** The walk to `target`, then the action, and the choice it used let go; the red cross where a walk went. */
    private act(target: WalkTarget, c: Command): GuiEffect | undefined {
        const walked = this.walkTo(target);
        this.send(c);
        if (c.kind.startsWith("cast_") || c.kind.startsWith("use_on_")) this.choose(null);
        return walked ? {cross: "red"} : undefined;
    }

    private walkTo(target: WalkTarget): boolean {
        const walk = this.deps.walk(target);
        if (!walk) return false;
        this.send(walk);
        return true;
    }

    /** A worn item's index on a world with the equipment tab, which the client will not use on this (:13193-13198). */
    private wornTab(index: number): boolean {
        return index > INVENTORY_SLOTS && this.deps.model()?.flags.equipmentTab === true;
    }

    private unequipFirst(): void {
        this.deps.message(UNEQUIP_FIRST, GAME);
    }

    /** The magic tab's click on a spell (:9069-9101): the level, then each rune, else the spell chosen. */
    private pickSpell(id: number): GuiEffect | undefined {
        const d = this.deps;
        const m = d.model();
        const spell = d.defs.spell(id);
        if (!m || !spell) return;
        if ((m.stats?.current[6] ?? 0) < spell.level) {
            d.message("Your magic ability is not high enough for this spell", GAME);
            return;
        }
        for (const [rune, count] of spell.runes) {
            if (!hasRunes(m, rune, count)) {
                d.message("You don't have all the reagents you need for this spell", GAME);
                return;
            }
        }
        this.choose({kind: "spell", spell: id, name: spell.name, type: spell.type});
        const self = d.view()?.self;
        const inWild = self != null && wildernessDepth(self.x, self.z) > 0;
        const inventory =
            INVENTORY_SPELLS.includes(id) || (m.flags.runecraft && TALISMAN_SPELLS.includes(id) && !inWild);
        return inventory ? {tab: INVENTORY_TAB} : undefined;
    }
}

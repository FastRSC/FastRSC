package fastrsc.content.runtime;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.player.ScriptContext.EntityType;
import fastrsc.content.api.model.struct.EquipRequest;
import fastrsc.content.api.model.struct.UnequipRequest;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.plugins.triggers.AttackNpcTrigger;
import fastrsc.content.api.plugins.triggers.AttackPlayerTrigger;
import fastrsc.content.api.plugins.triggers.CatGrowthTrigger;
import fastrsc.content.api.plugins.triggers.WineFermentTrigger;
import fastrsc.content.api.plugins.triggers.CommandTrigger;
import fastrsc.content.api.plugins.triggers.DropObjTrigger;
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.TakeObjTrigger;
import fastrsc.content.api.plugins.triggers.SpellInvTrigger;
import fastrsc.content.api.plugins.triggers.SpellPlayerTrigger;
import fastrsc.content.api.plugins.triggers.SpellNpcTrigger;
import fastrsc.content.api.plugins.triggers.SpellLocTrigger;
import fastrsc.content.api.external.SpellDef;
import fastrsc.content.api.plugins.triggers.EscapeNpcTrigger;
import fastrsc.content.api.plugins.triggers.PlayerRangeNpcTrigger;
import fastrsc.content.api.plugins.triggers.PlayerRangePlayerTrigger;
import fastrsc.content.api.constants.Spells;
import fastrsc.content.api.plugins.triggers.UseBoundTrigger;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseObjTrigger;
import fastrsc.content.api.plugins.triggers.UsePlayerTrigger;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.OpNpcTrigger;
import fastrsc.content.api.plugins.triggers.RemoveObjTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.TimedEventTrigger;
import fastrsc.content.api.plugins.triggers.WearObjTrigger;
import fastrsc.server.action.Triggers.Trigger;
import fastrsc.server.model.WorldObject;
import fastrsc.server.player.Items;

/**
 * Each trigger the registry can run: the engine's data made into upstream's arguments, the player
 * first, and the trigger interface's block and on methods called with them. The entity is the
 * trigger's {@code Action} default (states/Action.java:5-46), which the script context takes from the
 * second argument.
 */
enum Dispatch {

    /** CommandHandler.java:126-130: the command, lower-cased, and its arguments. */
    COMMAND(Trigger.COMMAND, "CommandTrigger", EntityType.NONE) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, data[0], data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((CommandTrigger) plugin).blockCommand((Player) a[0], (String) a[1], (String[]) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((CommandTrigger) plugin).onCommand(script, (Player) a[0], (String) a[1], (String[]) a[2]);
        }
    },

    /** ItemEquip.java:30-80: the request, and its inventory slot. */
    WEAR_OBJ(Trigger.WEAR_OBJ, "WearObjTrigger", EntityType.INVENTORY_ITEM) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            EquipRequest r = new EquipRequest();
            r.player = player;
            r.sound = true;
            r.item = Item.of(world, (fastrsc.server.model.player.Item) data[2]);
            r.requestType = data[3] == Items.Source.BANK ? EquipRequest.RequestType.FROM_BANK : EquipRequest.RequestType.FROM_INVENTORY;
            r.inventorySlot = (Integer) data[0];
            r.bankSlot = (Integer) data[1];
            return new Object[] {player, r.inventorySlot, r};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((WearObjTrigger) plugin).blockWearObj((Player) a[0], (Integer) a[1], (EquipRequest) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((WearObjTrigger) plugin).onWearObj(script, (Player) a[0], (Integer) a[1], (EquipRequest) a[2]);
        }
    },

    /** ItemUnequip.java:31-89: the request, and its inventory slot. */
    REMOVE_OBJ(Trigger.REMOVE_OBJ, "RemoveObjTrigger", EntityType.INVENTORY_ITEM) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            UnequipRequest r = new UnequipRequest();
            r.player = player;
            r.sound = true;
            r.item = Item.of(world, (fastrsc.server.model.player.Item) data[2]);
            r.requestType = switch ((Items.Source) data[3]) {
                case INVENTORY -> UnequipRequest.RequestType.FROM_INVENTORY;
                case EQUIPMENT -> UnequipRequest.RequestType.FROM_EQUIPMENT;
                case BANK -> UnequipRequest.RequestType.FROM_BANK;
            };
            r.inventorySlot = (Integer) data[0];
            int slot = (Integer) data[1];
            r.equipmentSlot = slot < 0 ? null : fastrsc.content.api.model.container.Equipment.EquipmentSlot.get(slot);
            return new Object[] {player, r.inventorySlot, r};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((RemoveObjTrigger) plugin).blockRemoveObj((Player) a[0], (Integer) a[1], (UnequipRequest) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((RemoveObjTrigger) plugin).onRemoveObj(script, (Player) a[0], (Integer) a[1], (UnequipRequest) a[2]);
        }
    },

    /** NpcTalkTo.java:71: the NPC, with no walk-to action (IPluginHandler.java:15-17). */
    TALK_NPC(Trigger.TALK_NPC, "TalkNpcTrigger", EntityType.NPC) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.npc((fastrsc.server.model.Npc) data[0])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((TalkNpcTrigger) plugin).blockTalkNpc((Player) a[0], (Npc) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((TalkNpcTrigger) plugin).onTalkNpc(script, (Player) a[0], (Npc) a[1]);
        }
    },

    /**
     * NpcCommand.java:53: the NPC and its command, lower-cased. {@code OpNpc} is the action {@code trade}
     * (states/Action.java:42), whose entity is none: the NPC is not the script's interaction.
     */
    OP_NPC(Trigger.OP_NPC, "OpNpcTrigger", EntityType.NONE) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.npc((fastrsc.server.model.Npc) data[0]), data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((OpNpcTrigger) plugin).blockOpNpc((Player) a[0], (Npc) a[1], (String) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((OpNpcTrigger) plugin).onOpNpc(script, (Player) a[0], (Npc) a[1], (String) a[2]);
        }
    },

    /** GameObjectAction.java:74-79: the scenery and its command, lower-cased. */
    OP_LOC(Trigger.OP_LOC, "OpLocTrigger", EntityType.LOCATION) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.gameObject((WorldObject) data[0]), data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((OpLocTrigger) plugin).blockOpLoc((Player) a[0], (GameObject) a[1], (String) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((OpLocTrigger) plugin).onOpLoc(script, (Player) a[0], (GameObject) a[1], (String) a[2]);
        }
    },

    /** GameObjectWallAction.java:69-74: the boundary and the click, 0 or 1. */
    OP_BOUND(Trigger.OP_BOUND, "OpBoundTrigger", EntityType.BOUNDARY) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.gameObject((WorldObject) data[0]), data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((OpBoundTrigger) plugin).blockOpBound((Player) a[0], (GameObject) a[1], (Integer) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((OpBoundTrigger) plugin).onOpBound(script, (Player) a[0], (GameObject) a[1], (Integer) a[2]);
        }
    },

    /** ItemUseOnPlayer.java:62: the other player and the inventory item. */
    USE_PLAYER(Trigger.USE_PLAYER, "UsePlayerTrigger", EntityType.PLAYER) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.player((fastrsc.server.model.player.Player) data[0]),
                Item.of(world, (fastrsc.server.model.player.Item) data[1])};
        }

        @Override
        fastrsc.server.model.player.Item[] carried(Object[] data) {
            return new fastrsc.server.model.player.Item[] {(fastrsc.server.model.player.Item) data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((UsePlayerTrigger) plugin).blockUsePlayer((Player) a[0], (Player) a[1], (Item) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((UsePlayerTrigger) plugin).onUsePlayer(script, (Player) a[0], (Player) a[1], (Item) a[2]);
        }
    },

    /** ItemUseOnObject.java:51-52, :72-74: the scenery and the item. */
    USE_LOC(Trigger.USE_LOC, "UseLocTrigger", EntityType.LOCATION) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.gameObject((WorldObject) data[0]), Item.of(world, (fastrsc.server.model.player.Item) data[1])};
        }

        @Override
        fastrsc.server.model.player.Item[] carried(Object[] data) {
            return new fastrsc.server.model.player.Item[] {(fastrsc.server.model.player.Item) data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((UseLocTrigger) plugin).blockUseLoc((Player) a[0], (GameObject) a[1], (Item) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((UseLocTrigger) plugin).onUseLoc(script, (Player) a[0], (GameObject) a[1], (Item) a[2]);
        }
    },

    /** ItemUseOnObject.java:36-39: the boundary and the item. */
    USE_BOUND(Trigger.USE_BOUND, "UseBoundTrigger", EntityType.BOUNDARY) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.gameObject((WorldObject) data[0]), Item.of(world, (fastrsc.server.model.player.Item) data[1])};
        }

        @Override
        fastrsc.server.model.player.Item[] carried(Object[] data) {
            return new fastrsc.server.model.player.Item[] {(fastrsc.server.model.player.Item) data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((UseBoundTrigger) plugin).blockUseBound((Player) a[0], (GameObject) a[1], (Item) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((UseBoundTrigger) plugin).onUseBound(script, (Player) a[0], (GameObject) a[1], (Item) a[2]);
        }
    },

    /** ItemUseOnGroundItem.java:80: the ground item and the inventory item. */
    USE_OBJ(Trigger.USE_OBJ, "UseObjTrigger", EntityType.GROUND_ITEM) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.groundItem((fastrsc.server.model.GroundItem) data[0]),
                Item.of(world, (fastrsc.server.model.player.Item) data[1])};
        }

        @Override
        fastrsc.server.model.player.Item[] carried(Object[] data) {
            return new fastrsc.server.model.player.Item[] {(fastrsc.server.model.player.Item) data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((UseObjTrigger) plugin).blockUseObj((Player) a[0], (GroundItem) a[1], (Item) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((UseObjTrigger) plugin).onUseObj(script, (Player) a[0], (GroundItem) a[1], (Item) a[2]);
        }
    },

    /** ItemUseOnItem.java:62: the first item's inventory slot, then the two items, with no walk-to action. */
    USE_INV(Trigger.USE_INV, "UseInvTrigger", EntityType.INVENTORY_ITEM) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, data[0], Item.of(world, (fastrsc.server.model.player.Item) data[1]),
                Item.of(world, (fastrsc.server.model.player.Item) data[2])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        fastrsc.server.model.player.Item[] carried(Object[] data) {
            return new fastrsc.server.model.player.Item[] {(fastrsc.server.model.player.Item) data[1], (fastrsc.server.model.player.Item) data[2]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((UseInvTrigger) plugin).blockUseInv((Player) a[0], (Integer) a[1], (Item) a[2], (Item) a[3]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((UseInvTrigger) plugin).onUseInv(script, (Player) a[0], (Integer) a[1], (Item) a[2], (Item) a[3]);
        }
    },

    /** ItemUseOnNpc.java:77-80: the NPC and the item. */
    USE_NPC(Trigger.USE_NPC, "UseNpcTrigger", EntityType.NPC) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.npc((fastrsc.server.model.Npc) data[0]), Item.of(world, (fastrsc.server.model.player.Item) data[1])};
        }

        @Override
        fastrsc.server.model.player.Item[] carried(Object[] data) {
            return new fastrsc.server.model.player.Item[] {(fastrsc.server.model.player.Item) data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((UseNpcTrigger) plugin).blockUseNpc((Player) a[0], (Npc) a[1], (Item) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((UseNpcTrigger) plugin).onUseNpc(script, (Player) a[0], (Npc) a[1], (Item) a[2]);
        }
    },

    /**
     * ItemActionHandler.java:93: the slot (a worn item's id for a worn one), the item and its command, with no walk-to
     * action. An option asked for several names a copy at that amount, an item content made (ItemActionHandler.java:61),
     * which a removal finds by its id.
     */
    OP_INV(Trigger.OP_INV, "OpInvTrigger", EntityType.INVENTORY_ITEM) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            fastrsc.server.model.player.Item item = (fastrsc.server.model.player.Item) data[1];
            Item view = ScriptEvent.carries(player.engine(), item) ? Item.of(world, item) : new Item(item.id, item.amount, item.noted);
            return new Object[] {player, data[0], view, data[2]};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        fastrsc.server.model.player.Item[] carried(Object[] data) {
            return new fastrsc.server.model.player.Item[] {(fastrsc.server.model.player.Item) data[1]};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((OpInvTrigger) plugin).blockOpInv((Player) a[0], (Integer) a[1], (Item) a[2], (String) a[3]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((OpInvTrigger) plugin).onOpInv(script, (Player) a[0], (Integer) a[1], (Item) a[2], (String) a[3]);
        }
    },

    /** Mob.java:1236: the slot (-1 for a worn item), the item at the amount dropped, and whether from the inventory, with no walk-to action. */
    DROP_OBJ(Trigger.DROP_OBJ, "DropObjTrigger", EntityType.INVENTORY_ITEM) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, data[0], Item.of(world, (fastrsc.server.model.player.Item) data[1]), data[2]};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((DropObjTrigger) plugin).blockDropObj((Player) a[0], (Integer) a[1], (Item) a[2], (Boolean) a[3]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((DropObjTrigger) plugin).onDropObj(script, (Player) a[0], (Integer) a[1], (Item) a[2], (Boolean) a[3]);
        }
    },

    /** GroundItemTake.java:101: the ground item. */
    TAKE_OBJ(Trigger.TAKE_OBJ, "TakeObjTrigger", EntityType.GROUND_ITEM) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.groundItem((fastrsc.server.model.GroundItem) data[0])};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((TakeObjTrigger) plugin).blockTakeObj((Player) a[0], (GroundItem) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((TakeObjTrigger) plugin).onTakeObj(script, (Player) a[0], (GroundItem) a[1]);
        }
    },

    /** AttackHandler.java:126: the NPC. */
    ATTACK_NPC(Trigger.ATTACK_NPC, "AttackNpcTrigger", EntityType.NPC) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.npc((fastrsc.server.model.Npc) data[0])};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((AttackNpcTrigger) plugin).blockAttackNpc((Player) a[0], (Npc) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((AttackNpcTrigger) plugin).onAttackNpc(script, (Player) a[0], (Npc) a[1]);
        }
    },

    /** AttackHandler.java:128: the other player. */
    ATTACK_PLAYER(Trigger.ATTACK_PLAYER, "AttackPlayerTrigger", EntityType.PLAYER) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.player((fastrsc.server.model.player.Player) data[0])};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((AttackPlayerTrigger) plugin).blockAttackPlayer((Player) a[0], (Player) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((AttackPlayerTrigger) plugin).onAttackPlayer(script, (Player) a[0], (Player) a[1]);
        }
    },

    /** Npc.java:322: the NPC killed, its owner the player credited, with no walk-to action. */
    KILL_NPC(Trigger.KILL_NPC, "KillNpcTrigger", EntityType.NPC) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.npc((fastrsc.server.model.Npc) data[0])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((KillNpcTrigger) plugin).blockKillNpc((Player) a[0], (Npc) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((KillNpcTrigger) plugin).onKillNpc(script, (Player) a[0], (Npc) a[1]);
        }
    },

    /** SpellHandler.java:362, :512: the inventory slot, the item's id and the spell, with no walk-to action. */
    SPELL_INV(Trigger.SPELL_INV, "SpellInvTrigger", EntityType.INVENTORY_ITEM) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, data[0], data[1], Spells.valueOf((String) data[2])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((SpellInvTrigger) plugin).blockSpellInv((Player) a[0], (Integer) a[1], (Integer) a[2], (Spells) a[3]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((SpellInvTrigger) plugin).onSpellInv(script, (Player) a[0], (Integer) a[1], (Integer) a[2], (Spells) a[3]);
        }
    },

    /** SpellHandler.java:529-530: the object in view and the spell's definition, with no walk-to action. */
    SPELL_LOC(Trigger.SPELL_LOC, "SpellLocTrigger", EntityType.LOCATION) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.gameObject((WorldObject) data[0]),
                    world.getServer().getEntityHandler().spellDef((fastrsc.world.defs.SpellDef) data[1])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((SpellLocTrigger) plugin).blockSpellLoc((Player) a[0], (GameObject) a[1], (SpellDef) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((SpellLocTrigger) plugin).onSpellLoc(script, (Player) a[0], (GameObject) a[1], (SpellDef) a[2]);
        }
    },

    /** SpellHandler.java:573-574: the target and the spell, with no walk-to action. */
    SPELL_PLAYER(Trigger.SPELL_PLAYER, "SpellPlayerTrigger", EntityType.PLAYER) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.player((fastrsc.server.model.player.Player) data[0]), Spells.valueOf((String) data[1])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((SpellPlayerTrigger) plugin).blockSpellPlayer((Player) a[0], (Player) a[1], (Spells) a[2]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((SpellPlayerTrigger) plugin).onSpellPlayer(script, (Player) a[0], (Player) a[1], (Spells) a[2]);
        }
    },

    /** SpellHandler.java:620-621: the NPC, with no walk-to action. */
    SPELL_NPC(Trigger.SPELL_NPC, "SpellNpcTrigger", EntityType.NPC) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.npc((fastrsc.server.model.Npc) data[0])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((SpellNpcTrigger) plugin).blockSpellNpc((Player) a[0], (Npc) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((SpellNpcTrigger) plugin).onSpellNpc(script, (Player) a[0], (Npc) a[1]);
        }
    },

    /** WalkRequest.java:84: the NPC fled from, with no walk-to action. */
    ESCAPE_NPC(Trigger.ESCAPE_NPC, "EscapeNpcTrigger", EntityType.NPC) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.npc((fastrsc.server.model.Npc) data[0])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((EscapeNpcTrigger) plugin).blockEscapeNpc((Player) a[0], (Npc) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((EscapeNpcTrigger) plugin).onEscapeNpc(script, (Player) a[0], (Npc) a[1]);
        }
    },

    /** RangeEvent.java:125, ThrowingEvent.java:121: the NPC shot at, with no walk-to action. */
    PLAYER_RANGE_NPC(Trigger.PLAYER_RANGE_NPC, "PlayerRangeNpcTrigger", EntityType.NPC) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.npc((fastrsc.server.model.Npc) data[0])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((PlayerRangeNpcTrigger) plugin).blockPlayerRangeNpc((Player) a[0], (Npc) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((PlayerRangeNpcTrigger) plugin).onPlayerRangeNpc(script, (Player) a[0], (Npc) a[1]);
        }
    },

    /** RangeEvent.java:120, ThrowingEvent.java:126: the player shot at, with no walk-to action. */
    PLAYER_RANGE_PLAYER(Trigger.PLAYER_RANGE_PLAYER, "PlayerRangePlayerTrigger", EntityType.PLAYER) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player, world.player((fastrsc.server.model.player.Player) data[0])};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((PlayerRangePlayerTrigger) plugin).blockPlayerRangePlayer((Player) a[0], (Player) a[1]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((PlayerRangePlayerTrigger) plugin).onPlayerRangePlayer(script, (Player) a[0], (Player) a[1]);
        }
    },

    /** GameStateUpdater.java:111-114: the player alone. */
    TIMED_EVENT(Trigger.TIMED_EVENT, "TimedEventTrigger", EntityType.NONE) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player};
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((TimedEventTrigger) plugin).blockTimedEvent((Player) a[0]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((TimedEventTrigger) plugin).onTimedEvent(script, (Player) a[0]);
        }
    },

    /** Player.java:1955: the player alone, with no walk-to action (IPluginHandler.java:15-17). */
    CAT_GROWTH(Trigger.CAT_GROWTH, "CatGrowthTrigger", EntityType.NONE) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((CatGrowthTrigger) plugin).blockCatGrowth((Player) a[0]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((CatGrowthTrigger) plugin).onCatGrowth(script, (Player) a[0]);
        }
    },

    /** Player.java:1977: the player alone, with no walk-to action (IPluginHandler.java:15-17). */
    WINE_FERMENT(Trigger.WINE_FERMENT, "WineFermentTrigger", EntityType.NONE) {
        @Override
        Object[] args(World world, Player player, Object[] data) {
            return new Object[] {player};
        }

        @Override
        boolean passesWalkTo() {
            return false;
        }

        @Override
        boolean block(Object plugin, Object[] a) {
            return ((WineFermentTrigger) plugin).blockWineFerment((Player) a[0]);
        }

        @Override
        void on(Object plugin, Script script, Object[] a) {
            ((WineFermentTrigger) plugin).onWineFerment(script, (Player) a[0]);
        }
    };

    final Trigger handles;
    /** The trigger interface's simple name, as the plugin census lists it. */
    final String trigger;
    /** {@code <Trigger name>}: the event name's suffix after {@code .on}. */
    final String name;
    final EntityType entity;

    Dispatch(Trigger handles, String trigger, EntityType entity) {
        this.handles = handles;
        this.trigger = trigger;
        this.name = trigger.substring(0, trigger.length() - "Trigger".length());
        this.entity = entity;
    }

    abstract Object[] args(World world, Player player, Object[] data);

    /**
     * Whether the handler hands its walk-to action over, which a plugin then never starts without
     * (PluginTickEvent.java:27-35).
     */
    boolean passesWalkTo() {
        return true;
    }

    private static final fastrsc.server.model.player.Item[] NONE = {};

    /**
     * The player's own items the trigger names, the inventory's or the equipment's objects, which each of its plugins
     * finds still carried at its first run or never starts ({@link ScriptEvent}); none for a trigger that names no
     * container's item. A drop names a copy at the amount dropped, which its own handler looks up again.
     */
    fastrsc.server.model.player.Item[] carried(Object[] data) {
        return NONE;
    }

    abstract boolean block(Object plugin, Object[] args);

    abstract void on(Object plugin, Script script, Object[] args);
}

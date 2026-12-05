package fastrsc.server.action;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;

/**
 * The plugin seam of the interactions: {@code PluginHandler.handlePlugin(trigger, player, data,
 * walkToAction)} (PluginHandler.java:185-230), true when a plugin blocked the default handler. The
 * core handlers decide everything up to this call and after it; the content port supplies what runs
 * inside it. Until then every trigger here needs content: it is logged, nothing runs, and the
 * handler goes on as if a plugin had blocked it.
 */
public interface Triggers {

    /**
     * The triggers the walk-to handlers, combat and the packet handlers hand over. The data is upstream's
     * after the player: {@code COMMAND} the command, lower-cased, and its arguments (CommandHandler.java:
     * 126-130); {@code WEAR_OBJ} and {@code REMOVE_OBJ} the inventory slot, the bank slot (or the
     * equipment slot), the item and where it comes from or goes to, the request's fields
     * (ItemEquip.java:80, ItemUnequip.java:89); {@code TIMED_EVENT} none (GameStateUpdater.java:111-114);
     * {@code PLAYER_RANGE_NPC} and {@code PLAYER_RANGE_PLAYER} the target (RangeEvent.java:120-129);
     * {@code TAKE_OBJ} the ground item (GroundItemTake.java:101); {@code SPELL_NPC} the NPC (SpellHandler.java:620-621);
     * {@code OP_INV} the inventory slot (the worn item's id for a worn one), the item and the command
     * (ItemActionHandler.java:93); {@code DROP_OBJ} the inventory slot (-1 for a worn item), the item at
     * the amount dropped and whether it comes from the inventory (Mob.java:236); {@code SPELL_INV} the
     * inventory slot, the item's id and the spell's {@code Spells} name (SpellHandler.java:511-512);
     * {@code SPELL_PLAYER} the target and the spell's {@code Spells} name (SpellHandler.java:573-574);
     * {@code SPELL_LOC} the object and the spell's definition (SpellHandler.java:529-530);
     * {@code USE_PLAYER} the target and the item (ItemUseOnPlayer.java:62); {@code USE_LOC} and
     * {@code USE_BOUND} the object and the item (ItemUseOnObject.java:36-39, :51-52, :72-74); {@code USE_NPC}
     * the NPC and the item (ItemUseOnNpc.java:77-80); {@code USE_OBJ} the ground item and the inventory item
     * (ItemUseOnGroundItem.java:80); {@code USE_INV} the first item's slot and the two items
     * (ItemUseOnItem.java:62); {@code CAT_GROWTH} none (Player.java:1950-1958); {@code WINE_FERMENT} none (Player.java:1974-1979).
     */
    enum Trigger {
        TALK_NPC, OP_NPC, OP_LOC, OP_BOUND, USE_LOC, USE_BOUND, USE_NPC, USE_PLAYER, TAKE_OBJ, ATTACK_NPC, ATTACK_PLAYER,
        KILL_NPC, ESCAPE_NPC, COMMAND, WEAR_OBJ, REMOVE_OBJ, TIMED_EVENT, PLAYER_RANGE_NPC, PLAYER_RANGE_PLAYER, SPELL_NPC,
        OP_INV, DROP_OBJ, SPELL_INV, SPELL_PLAYER, SPELL_LOC, USE_OBJ, USE_INV, CAT_GROWTH, WINE_FERMENT
    }

    boolean handle(Trigger trigger, Player player, Object... data);

    /** No content: every trigger logged as needing it, and taken as blocked. */
    static Triggers none(GameWorld world) {
        return (trigger, player, data) -> {
            world.log(trigger + " for " + player.username + " needs content");
            return true;
        };
    }
}

package fastrsc.server.player;

import fastrsc.server.action.Actions;
import fastrsc.server.action.Triggers;
import fastrsc.server.action.Triggers.Trigger;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;

/**
 * An inventory item used on another ({@code ItemUseOnItem}, 91 ITEM_USE_ITEM), which hands {@code UseInv}
 * to the plugin seam at once, with no walk-to action.
 */
final class ItemUse {

    /** {@code Inventory.MAX_SIZE}. */
    private static final int INVENTORY_MAX = 30;
    /** {@code Player.MEMBER_MESSAGE} (Player.java:110). */
    private static final String MEMBER_MESSAGE = "This feature is only available for members only";

    private final GameWorld world;
    private final Actions actions;
    private final Items items;
    private Triggers triggers;

    ItemUse(GameWorld world, Actions actions, Items items) {
        this.world = world;
        this.actions = actions;
        this.items = items;
        this.triggers = Triggers.none(world);
    }

    void triggers(Triggers t) {
        this.triggers = t;
    }

    /** {@code Inventory.get(index)} (Inventory.java:562-569): null outside the list. */
    private static Item slot(Player p, int index) {
        return index < 0 || index >= p.inventory.size() ? null : p.inventory.get(index);
    }

    /** {@code ItemUseOnItem.process} (handlers/ItemUseOnItem.java:14-63). */
    void onItem(Player p, int index1, int index2) {
        if (p.inCombat()) {
            Items.message(p, "You can't do that whilst you are fighting");
            return;
        }
        // In a duel past the confirm screen nothing else is done (ItemUseOnItem.java:19-21).
        if (p.duel.dueling()) {
            return;
        }
        if (p.busy) {
            actions.resetPath(p);
            return;
        }
        actions.resetAll(p);
        Item item1 = slot(p, index1);
        Item item2 = slot(p, index2);
        if (item1 == null || item2 == null) {
            world.log("player " + p.username + " suspicious for use item on item has null item1 or item2");
            return;
        }
        if (index1 == index2) {
            Items.message(p, "Nothing interesting happens");
            return;
        }
        if (item1.noted || item2.noted) {
            Items.message(p, "Nothing interesting happens");
            return;
        }
        if (world.config.custom().wantEquipmentTab() && (index1 > INVENTORY_MAX || index2 > INVENTORY_MAX)) {
            Items.message(p, "Please unequip your item and try again.");
            return;
        }
        if ((items.def(item1.id).isMembersOnly() || items.def(item2.id).isMembersOnly()) && !world.config.game().memberWorld()) {
            // Player.sendMemberErrorMessage (Player.java:2766-2768).
            Items.message(p, MEMBER_MESSAGE);
            return;
        }
        triggers.handle(Trigger.USE_INV, p, index1, item1, item2);
    }
}

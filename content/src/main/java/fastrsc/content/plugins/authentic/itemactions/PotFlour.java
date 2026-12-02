package fastrsc.content.plugins.authentic.itemactions;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.content.EnchantedCrowns;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TakeObjTrigger;
import fastrsc.content.api.plugins.triggers.UseObjTrigger;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.content.runtime.Script;

public class PotFlour implements UseObjTrigger, TakeObjTrigger {

	@Override
	public boolean blockUseObj(Player player, GroundItem item, Item myItem) {
		return item.getID() == ItemId.FLOUR.id() && myItem.getCatalogId() == ItemId.POT.id();
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem item) {
		return item.getID() == ItemId.FLOUR.id();
	}

	@Override
	public void onUseObj(Script script, Player player, GroundItem item, Item myItem) {
		if (myItem.getCatalogId() == ItemId.POT.id()) {
			if (player.getCarriedItems().remove(myItem) < 0)
				return;
			takeFlour(script, player, item);
			return;
		}
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem item) {
		if (item.getID() == ItemId.FLOUR.id()) {
			if (player.getCarriedItems().hasCatalogID(ItemId.POT.id())) {
				if (player.getCarriedItems().remove(new Item(ItemId.POT.id())) == -1) return;
				takeFlour(script, player, item);
			} else {
				player.message("I can't pick it up!");
				player.message("I need a pot to hold it in");
			}
		}
	}

	private void takeFlour(Script script, Player player, GroundItem item) {
		if (item.getLocation().fromHopper()
			&& EnchantedCrowns.shouldActivate(player, ItemId.CROWN_OF_DEW)) {
			int doughOpt = player.getCache().hasKey("dough_conf") ? player.getCache().getInt("dough_conf") : DataConversions.random(script, 0, 3);
			player.playerServerMessage(MessageType.QUEST, "Your crown shines and the flour humidifies");
			player.playerServerMessage(MessageType.QUEST, "into some usable dough");
			player.getWorld().unregisterItem(item);
			int doughId;
			switch (doughOpt) {
				case 0:
				default:
					doughId = ItemId.BREAD_DOUGH.id();
					break;
				case 1:
					doughId = ItemId.PASTRY_DOUGH.id();
					break;
				case 2:
					doughId = ItemId.PIZZA_BASE.id();
					break;
				case 3:
					doughId = ItemId.UNCOOKED_PITTA_BREAD.id();
					break;
			}
			var _ = player.getCarriedItems().getInventory().add(new Item(doughId));
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.POT.id()));
			EnchantedCrowns.useCharge(player, ItemId.CROWN_OF_DEW);
		} else {
			player.message("You put the flour in the pot");
			player.getWorld().unregisterItem(item);
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.POT_OF_FLOUR.id()));
		}
	}

}

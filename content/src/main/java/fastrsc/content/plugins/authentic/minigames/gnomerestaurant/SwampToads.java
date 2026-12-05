package fastrsc.content.plugins.authentic.minigames.gnomerestaurant;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.TakeObjTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.runtime.Script;

public class SwampToads implements TakeObjTrigger, OpInvTrigger {

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.SWAMP_TOAD.id();
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() == ItemId.SWAMP_TOAD.id()) {
			mes(script, "you pull the legs off the toad");
			delay(script, 3);
			player.message("poor toad..at least they'll grow back");
			// The toad may be gone by the end of the pull, a deliberate deviation (design §2, U179).
			if (player.getCarriedItems().remove(new Item(item.getCatalogId())) == -1) return;
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.TOAD_LEGS.id()));
		}
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem i) {
		return i.getID() == ItemId.SWAMP_TOAD.id();
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem i) {
		if (i.getID() == ItemId.SWAMP_TOAD.id()) {
			player.message("you pick up the swamp toad");
			if (DataConversions.random(script, 0, 10) >= 3) {
				mes(script, "but it jumps out of your hands..");
				delay(script, 3);
				player.message("..slippery little blighters");
			} else {
				i.remove();
				give(player, ItemId.SWAMP_TOAD.id(), 1);
				player.message("you just manage to hold onto it");
			}
		}
	}
}

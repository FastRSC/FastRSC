package fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.DropObjTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LegendsQuestOnDrop implements DropObjTrigger {

	@Override
	public boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory) {
		return inArray(item.getCatalogId(), ItemId.A_CHUNK_OF_CRYSTAL.id(), ItemId.A_LUMP_OF_CRYSTAL.id(), ItemId.A_HUNK_OF_CRYSTAL.id(),
				ItemId.A_RED_CRYSTAL.id(), ItemId.A_GLOWING_RED_CRYSTAL.id(), ItemId.BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
				ItemId.BLESSED_GOLDEN_BOWL_WITH_PLAIN_WATER.id(), ItemId.GOLDEN_BOWL_WITH_PURE_WATER.id(), ItemId.GOLDEN_BOWL_WITH_PLAIN_WATER.id());
	}

	@Override
	public void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory) {
		if (item.getCatalogId() == ItemId.BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id()
			|| item.getCatalogId() == ItemId.BLESSED_GOLDEN_BOWL_WITH_PLAIN_WATER.id()) {
			// The bowl may be gone before the drop runs, a deliberate deviation (design §2, U179).
			if (player.getCarriedItems().remove(new Item(item.getCatalogId())) == -1) return;
			player.message("You drop the bowl on the floor and the water spills out everywhere.");
			addobject(player.getWorld(), ItemId.BLESSED_GOLDEN_BOWL.id(), 1, player.getX(), player.getY());
		}
		else if (item.getCatalogId() == ItemId.GOLDEN_BOWL_WITH_PURE_WATER.id()
				|| item.getCatalogId() == ItemId.GOLDEN_BOWL_WITH_PLAIN_WATER.id()) {
				// The bowl may be gone before the drop runs, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(item.getCatalogId())) == -1) return;
				player.message("You drop the bowl on the floor and the water spills out everywhere.");
				addobject(player.getWorld(), ItemId.GOLDEN_BOWL.id(), 1, player.getX(), player.getY());
			}
		else if (inArray(item.getCatalogId(), ItemId.A_CHUNK_OF_CRYSTAL.id(), ItemId.A_LUMP_OF_CRYSTAL.id(), ItemId.A_HUNK_OF_CRYSTAL.id(),
				ItemId.A_RED_CRYSTAL.id(), ItemId.A_GLOWING_RED_CRYSTAL.id())) {
			var _ = player.getCarriedItems().remove(new Item(item.getCatalogId()));
		}
	}
}

package fastrsc.content.plugins.authentic.minigames.gnomerestaurant;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class GnomeSlice implements UseInvTrigger {

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.ORANGE.id()))
			return true;
		else if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.LIME.id()))
			return true;
		else if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.PINEAPPLE.id()) ||
				compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.FRESH_PINEAPPLE.id()))
			return true;
		else if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.LEMON.id()))
			return true;
		else if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.GRAPEFRUIT.id()))
			return true;

		return false;
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.ORANGE.id())) {
			player.message("you can slice or dice the orange");
			int menu = multi(script, player,
				"slice orange",
				"dice orange");
			if (menu == 0) {
				player.message("you slice the orange");
				// The orange may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.ORANGE.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.ORANGE_SLICES.id()));
			} else if (menu == 1) {
				player.message("you cut the orange into chunks");
				// The orange may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.ORANGE.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.DICED_ORANGE.id()));
			}
		}
		else if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.LIME.id())) {
			player.message("you can slice or dice the lime");
			int menu = multi(script, player,
				"slice lime",
				"dice lime");
			if (menu == 0) {
				player.message("you slice the lime");
				// The lime may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.LIME.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.LIME_SLICES.id()));
			} else if (menu == 1) {
				player.message("you cut the lime into chunks");
				// The lime may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.LIME.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.LIME_CHUNKS.id()));
			}
		}
		else if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.PINEAPPLE.id()) ||
				compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.FRESH_PINEAPPLE.id())) {
			int pineappleId;
			if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.PINEAPPLE.id())) {
				pineappleId = ItemId.PINEAPPLE.id();
			} else {
				pineappleId = ItemId.FRESH_PINEAPPLE.id();
			}
			player.message("you can slice or dice the pineapple");
			int menu = multi(script, player,
				"slice pineapple",
				"dice pineapple");
			if (menu == 0) {
				player.message("you slice the pineapple into rings");
				// The pineapple may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(pineappleId)) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.PINEAPPLE_RING.id()));
				give(player, ItemId.PINEAPPLE_RING.id(), 3);
			} else if (menu == 1) {
				player.message("you cut the pineapple into chunks");
				// The pineapple may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(pineappleId)) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.PINEAPPLE_CHUNKS.id()));
			}
		}
		else if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.LEMON.id())) {
			player.message("you can slice or dice the lemon");
			int menu = multi(script, player,
				"slice lemon",
				"dice lemon");
			if (menu == 0) {
				player.message("you slice the lemon");
				// The lemon may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.LEMON.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.LEMON_SLICES.id()));
			} else if (menu == 1) {
				player.message("you cut the lemon into chunks");
				// The lemon may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.LEMON.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.DICED_LEMON.id()));
			}
		}
		else if (compareItemsIds(item1, item2, ItemId.KNIFE.id(), ItemId.GRAPEFRUIT.id())) {
			player.message("you can slice or dice the grapefruit");
			int menu = multi(script, player,
				"slice grapefruit",
				"dice grapefruit");
			if (menu == 0) {
				player.message("you slice the grapefruit");
				// The grapefruit may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.GRAPEFRUIT.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.GRAPEFRUIT_SLICES.id()));
			} else if (menu == 1) {
				player.message("you cut the grapefruit into chunks");
				// The grapefruit may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.GRAPEFRUIT.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.DICED_GRAPEFRUIT.id()));
			}
		}
	}
}

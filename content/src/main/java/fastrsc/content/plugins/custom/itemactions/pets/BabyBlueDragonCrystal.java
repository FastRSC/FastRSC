package fastrsc.content.plugins.custom.itemactions.pets;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;

import static fastrsc.content.api.plugins.Functions.config;
import fastrsc.content.runtime.Script;

public class BabyBlueDragonCrystal implements OpInvTrigger {
//public class BabyBlueDragonCrystal implements OpInvTrigger, PlayerLoginTrigger {

	protected Player petOwnerA;

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return command.equalsIgnoreCase("inspect");
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		//if (getConfig().DEBUG)
		System.out.println("Pet item clicked");
		int id = item.getCatalogId();

		if (id == ItemId.A_RED_CRYSTAL.id())
			if (config(script).WANT_PETS)
				handleBabyBlueDragon(script, player, item, command);
			else
				player.message("Nothing interesting happens");
	}

	private void handleBabyBlueDragon(Script script, Player player, Item item, String command) {
		if (config(script).DEBUG)
		System.out.println("Pet spawn attempt");
		if (config(script).WANT_PETS){
			if (player.getCarriedItems().hasCatalogID(ItemId.A_RED_CRYSTAL.id())) {
				if (command.equalsIgnoreCase("inspect")) {
					if (player.getCarriedItems().hasCatalogID(ItemId.A_GLOWING_RED_CRYSTAL.id())) {

						player.message("You may only summon one pet at a time!");
						return;
					}
				}
			}
		}
	}

	public boolean blockPlayerLogin(Player player) {
		return true;
	}

	/*@Override
	public void onPlayerLogin(Player player) {
		if (player.getCarriedItems().hasCatalogID(ItemId.A_GLOWING_RED_CRYSTAL.id())) {
			if (player.getCarriedItems().remove(new Item(ItemId.A_GLOWING_RED_CRYSTAL.id())) != -1) {
				player.getCarriedItems().remove(new Item(ItemId.A_GLOWING_RED_CRYSTAL.id()));
				player.getCarriedItems().getInventory().add(new Item(ItemId.A_RED_CRYSTAL.id()));
			}
		}
	}*/
}

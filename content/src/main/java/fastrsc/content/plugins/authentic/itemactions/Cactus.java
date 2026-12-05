package fastrsc.content.plugins.authentic.itemactions;


import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.event.SingleEvent;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rsc.Formulae;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Cactus implements UseLocTrigger {

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == 35 && item.getCatalogId() == ItemId.KNIFE.id();
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject object, final Item item) {
		if (item.getCatalogId() != ItemId.KNIFE.id()) {
			player.message("Nothing interesting happens");
			return;
		}
		player.message("You use your woodcutting skill to extract some water from the cactus.");
		int[] skins = {ItemId.WATER_SKIN_MOSTLY_FULL.id(), ItemId.WATER_SKIN_MOSTLY_EMPTY.id(),
				ItemId.WATER_SKIN_MOUTHFUL_LEFT.id(), ItemId.EMPTY_WATER_SKIN.id()};
		thinkbubble(script, item);
		delay(script, 2);
		for (int s : skins) {
			Item toRemove = new Item(s, 1);
			if (player.getCarriedItems().remove(toRemove) > -1) {
				boolean fail = Formulae.cutCacti(script);
				if (fail) {
					player.message("You make a mistake and fail to fill your waterskin.");
					player.incExp(Skill.WOODCUTTING.id(), 4, true);
					var _ = player.getCarriedItems().getInventory().add(new Item(s, 1));
					return;
				}

				player.message("You collect some precious water in your waterskin.");

				// Add new skin to inventory
				int newSkin = ItemId.EMPTY_WATER_SKIN.id();
				if (s == ItemId.WATER_SKIN_MOSTLY_FULL.id()) newSkin = ItemId.FULL_WATER_SKIN.id();
				else newSkin = s - 1; // More full is one less id number
				var _ = player.getCarriedItems().getInventory().add(new Item(newSkin, 1));

				// Add dried cacti
				Point loc = object.getLocation();
				final GameObject cacti = new GameObject(player.getWorld(), loc, 1028, 0, 0);
				player.getWorld().registerGameObject(cacti);

				// Remove healthy cacti
				player.getWorld().unregisterGameObject(object);
				player.incExp(Skill.WOODCUTTING.id(), 100, true); // Woodcutting XP

				// Swap cacti back after 30 seconds.
				player.getWorld().getServer().getGameEventHandler().add(
					new SingleEvent(player.getWorld(), null, config(script).GAME_TICK * 50, "Cactus Respawn") {

						@Override
						public void action() {
							if (cacti != null) {
								player.getWorld().registerGameObject(new GameObject(player.getWorld(), loc, 35, 0, 0));
								player.getWorld().unregisterGameObject(cacti);
							}
						}
					}
				);
			} else continue; // None of this skin in the inventory, try next.

			return; // Completed action
		}
		player.message("You need to have a non-full waterskin to contain the fluid.");
	}
}

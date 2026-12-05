package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LadyOfTheWaves implements OpLocTrigger {

	private static final int SHIP_LADY_OF_THE_WAVES_FRONT = 780;
	private static final int SHIP_LADY_OF_THE_WAVES_BACK = 781;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == SHIP_LADY_OF_THE_WAVES_FRONT || obj.getID() == SHIP_LADY_OF_THE_WAVES_BACK;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == SHIP_LADY_OF_THE_WAVES_FRONT || obj.getID() == SHIP_LADY_OF_THE_WAVES_BACK) {
			player.message("This ship looks like it might take you somewhere.");
			player.message("The captain shouts down,");
			player.message("@yel@Captain: Where would you like to go?");
			int menu = multi(script, player,
				"Khazard Port",
				"Port Sarim",
				"No where thanks!");
			if (menu == 0) {
				sail(script, player, menu);
			} else if (menu == 1) {
				sail(script, player, menu);
			} else if (menu == 2) {
				say(script, player, null, "No where thanks!");
				player.message("@yel@Captain: Ok, come back if you change your mind.");
			}
		}
	}

	private void sail(Script script, Player player, int option) {
		if (player.getCarriedItems().hasCatalogID(ItemId.SHIP_TICKET.id(), Optional.of(false))) {
			var _ = player.getCarriedItems().remove(new Item(ItemId.SHIP_TICKET.id()));
			mes(script, "@yel@Captain: Thanks for the ticket, let's set sail!");
			delay(script, 2);
			mes(script, "You board the ship and it sails off.");
			delay(script, 2);
			if (option == 0) {
				player.teleport(545, 703);
				player.message("Before you know it, you're in Khazard Port.");
			} else if (option == 1) {
				player.teleport(269, 640);
				player.message("Before you know it, you're in Port Sarim.");
			}
		} else {
			mes(script, "The captain shakes his head.");
			delay(script, 2);
			mes(script, "@yel@Captain: Sorry Bwana, but you need a ticket!");
			delay(script, 2);
			mes(script, "@yel@Captain: You can get one in Shilo Village ");
			delay(script, 2);
			mes(script, "@yel@Captain: Just above the fishing shop. ");
			delay(script, 2);
		}
	}
}

package fastrsc.content.plugins.authentic.npcs.shilo;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class CartDriver implements TalkNpcTrigger, OpLocTrigger {

	public static final int TRAVEL_CART_SHILO = 768;
	public static final int TRAVEL_CART_BRIMHAVEN = 769;

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.CART_DRIVER_SHILO.id() || n.getID() == NpcId.CART_DRIVER_BRIMHAVEN.id();
	}

	private void cartRideShilo(Script script, Player player, Npc n) {
		npcsay(script, player, n, "I am offering a cart ride to Brimhaven if you're interested!",
			"It will cost 500 Gold");
		int menu = multi(script, player, n, false, //do not send over
			"Yes, that sounds great!",
			"No thanks.");
		if (menu == 0) {
			say(script, player, n, "Yes please, I'd like to go to Brimhaven!");
			if (ifheld(player, ItemId.COINS.id(), 500)) {
				npcsay(script, player, n, "Great!",
					"Just hop into the cart then and we'll go!");
				// The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
				if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 500)) == -1) return;
				mes(script, "You Hop into the cart and the driver urges the horses on.");
				delay(script, 2);
				player.teleport(468, 662);
				mes(script, "You take a taxing journey through the jungle to Brimhaven.");
				delay(script, 2);
				mes(script, "You feel fatigued from the journey, but at least");
				delay(script, 2);
				mes(script, "you didn't have to walk all that distance.");
				delay(script, 2);
			} else {
				npcsay(script, player, n, "Sorry, but it looks as if you don't have enough money.",
					"Come back and see me when you have enough for the ride.");
			}
		} else if (menu == 1) {
			say(script, player, n, "No thanks.");
			npcsay(script, player, n, "Ok Bwana, let me know if you change your mind.");
		}
	}

	private void cartRideBrimhaven(Script script, Player player, Npc n) {
		// only if player has completed Shilo Village
		if (player.getQuestStage(Quests.SHILO_VILLAGE) == -1) {
			npcsay(script, player, n, "I am offering a cart ride to Shilo Village if you're interested!",
				"It will cost 500 Gold");
			int menu = multi(script, player, n, false, //do not send over
				"Yes, that sounds great!",
				"No thanks.");
			if (menu == 0) {
				say(script, player, n, "Yes please, I'd like to go to Shilo Village!");
				if (ifheld(player, ItemId.COINS.id(), 500)) {
					npcsay(script, player, n, "Great!",
						"Just hop into the cart then and we'll go!");
					// The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 500)) == -1) return;
					mes(script, "You Hop into the cart and the driver urges the horses on.");
					delay(script, 2);
					player.teleport(417, 855);
					mes(script, "You take a taxing journey through the jungle to Shilo Village.");
					delay(script, 2);
					mes(script, "You feel fatigued from the journey, but at least");
					delay(script, 2);
					mes(script, "you didn't have to walk all that distance.");
					delay(script, 2);
				} else {
					npcsay(script, player, n, "Sorry, but it looks as if you don't have enough money.",
						"Come back and see me when you have enough for the ride.");
				}
			} else if (menu == 1) {
				say(script, player, n, "No thanks.");
				npcsay(script, player, n, "Ok Bwana, let me know if you change your mind.");
			}
		} else {
			npcsay(script, player, n, "We used to run cart trips down to Shilo Village in south Karamja",
				"Since the troubles we had",
				"we've had to stop them though",
				"too many people got killed");
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.CART_DRIVER_SHILO.id()) {
			say(script, player, n, "Hello!");
			npcsay(script, player, n, "Hello Bwana!");
			cartRideShilo(script, player, n);
		} else if (n.getID() == NpcId.CART_DRIVER_BRIMHAVEN.id()) {
			say(script, player, n, "Hello!");
			npcsay(script, player, n, "Hello Bwana!");
			cartRideBrimhaven(script, player, n);
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == TRAVEL_CART_SHILO || obj.getID() == TRAVEL_CART_BRIMHAVEN;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == TRAVEL_CART_SHILO) {
			if (command.equalsIgnoreCase("Board")) {
				player.message("This looks like a sturdy travelling cart.");
				Npc driver = ifnearvisnpc(script, player, NpcId.CART_DRIVER_SHILO.id(), 10);
				if (driver != null) {
					driver.teleport(player.getX(), player.getY());
					delay(script); // 1 tick.
					npcWalkFromPlayer(player, driver);
					player.message("A nearby man walks over to you.");
					cartRideShilo(script, player, driver);
				} else {
					player.message("The cart driver is currently busy.");
				}
			} else if (command.equalsIgnoreCase("Look")) {
				player.message("A sturdy travelling cart built for long trips through jungle areas.");
			}
		} else if (obj.getID() == TRAVEL_CART_BRIMHAVEN) {
			if (command.equalsIgnoreCase("Board")) {
				player.message("This looks like a sturdy travelling cart.");
				Npc driver = ifnearvisnpc(script, player, NpcId.CART_DRIVER_BRIMHAVEN.id(), 10);
				if (driver != null) {
					driver.teleport(player.getX(), player.getY());
					delay(script); // 1 tick.
					npcWalkFromPlayer(player, driver);
					player.message("A nearby man walks over to you.");
					cartRideBrimhaven(script, player, driver);
				} else {
					player.message("The cart driver is currently busy.");
				}
			} else if (command.equalsIgnoreCase("Look")) {
				player.message("A sturdy travelling cart built for long trips through jungle areas.");
			}
		}
	}
}

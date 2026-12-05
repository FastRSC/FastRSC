package fastrsc.content.plugins.authentic.npcs.shilo;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Kaleb implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.KALEB.id()) {
			say(script, player, n, "Hello.");
			npcsay(script, player, n, "Hello Bwana,",
				"What can I do for you today?");
			int menu = multi(script, player, n, false, //do not send over
				"Can you tell me a bit about this place?",
				"Buy some wine : 1 Gold.",
				"Buy some Beer: 2 Gold.",
				"Buy a nights rest: 35 Gold",
				"Buy a pack of 5 Dorm tickets: 175 Gold");
			if (menu == 0) {
				say(script, player, n, "Can you tell me a bit about this place?");
				npcsay(script, player, n, "Of course Bwana, you look like a traveler!");
				say(script, player, n, "Yes I am actually!");
				npcsay(script, player, n, "Well, I am a traveller myself, and I have set up this hostel",
					"for adventurers and travellers who are weary from their journey",
					"There is a dormitory upstairs if you are tired, it costs 35 gold",
					"pieces which covers the costs of laundry and cleaning.");
			} else if (menu == 1) {
				npcsay(script, player, n, player.getText("KalebVeryGood"));
				if (ifheld(player, ItemId.COINS.id(), 1)) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id()));
					give(player, ItemId.WINE.id(), 1);
					player.message("You purchase a jug of wine.");
				} else {
					npcsay(script, player, n, "Sorry Bwana, you don't have enough money.");
				}
			} else if (menu == 2) {
				npcsay(script, player, n, player.getText("KalebVeryGood"));
				if (ifheld(player, ItemId.COINS.id(), 2)) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2));
					give(player, ItemId.BEER.id(), 1);
					player.message("You purchase a frothy glass of beer.");
				} else {
					npcsay(script, player, n, "Sorry Bwana, you don't have enough money.");
				}
			} else if (menu == 3) {
				npcsay(script, player, n, player.getText("KalebVeryGood"));
				if (ifheld(player, ItemId.COINS.id(), 35)) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 35));
					give(player, ItemId.PARAMAYA_REST_TICKET.id(), 1);
					player.message("You purchase a ticket to access the dormitory.");
				} else {
					npcsay(script, player, n, "Sorry Bwana, you don't have enough money.");
				}
			} else if (menu == 4) {
				// The pack is the fifth option, answered 4, where upstream tests 5 (Kaleb.java:61), a deliberate deviation (design §2, U183).
				npcsay(script, player, n, player.getText("KalebVeryGood"));
				if (ifheld(player, ItemId.COINS.id(), 175)) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 175));
					give(player, ItemId.PARAMAYA_REST_TICKET.id(), 5);
					player.message("You purchase 5 tickets to access the dormitory.");
				} else {
					npcsay(script, player, n, "Sorry Bwana, you don't have enough money.");
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.KALEB.id();
	}

}

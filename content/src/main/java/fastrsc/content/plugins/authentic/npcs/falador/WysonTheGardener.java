package fastrsc.content.plugins.authentic.npcs.falador;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class WysonTheGardener implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.WYSON_THE_GARDENER.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		int option = 0;
		int op = 0;
		if (player.getQuestStage(Quests.GOBLIN_DIPLOMACY) == -1) {
			npcsay(script, player, n, "Hey i have heard you are looking for woad leaves");
			op = multi(script, player, n, "Well yes I am. Can you get some?",
				"Who told you that?");
			if (op == 1) {
				npcsay(script, player, n, "I can't remember now. Someone who visits this park",
					"I happen to have some woad leaves lying around",
					"Would you like to buy some?");
				int op2 = multi(script, player, n, "Oh yes please", "No thanks not right now");
				if (op2 == 1) return;
			}
		} else {
			npcsay(script, player, n, "I am the gardener round here",
				"Do you have any gardening that needs doing?");
			option = multi(script, player, n, "I'm looking for woad leaves", "Not right now thanks");
		}
		if (option == 0) {
			// from "Well yes I am. Can you get some?"
			if (player.getQuestStage(Quests.GOBLIN_DIPLOMACY) == -1 && op == 0) {
				npcsay(script, player, n, "Yes I have some somewhere");
				say(script, player, n, "Can I buy one please?");
				say(script, player, n, "Can I buy one please?");
			}
			// from "I'm looking for woad leaves"
			else if (player.getQuestStage(Quests.GOBLIN_DIPLOMACY) > 0) {
				npcsay(script, player, n, "Well luckily for you I may have some around here somewhere");
				say(script, player, n, "Can I buy one please?");
			}
			npcsay(script, player, n, "How much are you willing to pay?");
			int sub_option = multi(script, player, n, "How about 5 coins?", "How about 10 coins?",
				"How about 15 coins?", "How about 20 coins?");
			if (sub_option == 0) {
				npcsay(script, player, n, "No No thats far too little. Woad leaves are hard to get you know",
					"I used to have plenty but someone kept stealing them off me");
			} else if (sub_option == 1) {
				npcsay(script, player, n, "No No thats far to little. Woad leaves are hard to get you know",
					"I used to have plenty but someone kept stealing them off me");
			} else if (sub_option == 2) {
				npcsay(script, player, n, "Mmmm Ok that sounds fair.");
				if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 15)) != -1) {
					give(player, ItemId.WOAD_LEAF.id(), 1);
					player.message("You give wyson 15 coins");
					player.message("Wyson the gardener gives you some woad leaves");
				} else
					say(script, player, n, "I dont have enough coins to buy the leaves. I'll come back later");
			} else if (sub_option == 3) {
				npcsay(script, player, n, "Ok that's more than fair.");
				if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 20)) != -1) {
					player.message("You give wyson 20 coins");
					player.message("Wyson the gardener gives you some woad leaves");
					give(player, ItemId.WOAD_LEAF.id(), 2);
					npcsay(script, player, n, "Here have some more you're a generous person");
					player.message("Wyson the gardener gives you some more leaves");
				} else
					say(script, player, n, "I dont have enough coins to buy the leaves. I'll come back later");
			}
		}
	}

}

package fastrsc.content.plugins.authentic.npcs.alkharid;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class SilkTrader implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SILK_TRADER.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		final String[] options;
		npcsay(script, player, n, "Do you want to buy any fine silks?");
		if (player.getQuestStage(Quests.FAMILY_CREST) <= 2 || player.getQuestStage(Quests.FAMILY_CREST) >= 5) {
			options = new String[]{
				"How much are they?",
				"No. Silk doesn't suit me"
			};
		} else {
			options = new String[]{
				"How much are they?",
				"No. Silk doesn't suit me",
				"I'm in search of a man named adam fitzharmon"
			};
		}
		int option1 = multi(script, player, n, options);
		if (option1 == 0) {
			npcsay(script, player, n, "3 Coins");

			boolean canHaggle = true;
			if (player.getConfig().INFLUENCE_INSTEAD_QP && player.getSkills().getLevel(Skill.INFLUENCE.id()) < 5) {
				canHaggle = false;
			}
			ArrayList<String> silkOptions = new ArrayList<>();
			silkOptions.add("No. That's too much for me");
			silkOptions.add("OK, that sounds good");
			String[] finalSilkOptions = new String[silkOptions.size()];

			int option2 = multi(script, player, n, false, //do not send over
				silkOptions.toArray(finalSilkOptions));

			if (option2 == 0) {
				say(script, player, n, "No. That's too much for me");
				if (!canHaggle) {
					npcsay(script, player, n, "That's as low as I go",
						"I'm not selling it for any less",
						"You'll probably go and sell it in Varrock for a profit anyway"
					);
				} else {
					npcsay(script, player, n, "Two coins and that's as low as I'll go",
						"I'm not selling it for any less",
						"You'll probably go and sell it in Varrock for a profit anyway"
					);

					int option3 = multi(script, player, n, "Two coins sounds good",
						"No, really. I don't want it"
					);
					if (option3 == 0) {
						player.message("You buy some silk for 2 coins");
						if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2)) > -1) {
							give(player, ItemId.SILK.id(), 1);
						} else {
							say(script, player, n, "Oh dear. I don't have enough money");
						}
					} else if (option3 == 1) {
						npcsay(script, player, n, "OK, but that's the best price you're going to get");
					}
				}

			} else if (option2 == 1) {
				say(script, player, n, "Ok, that sounds good");
				if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 3)) > -1) {
					give(player, ItemId.SILK.id(), 1);
					player.message("You buy some silk for 3 coins");
				} else {
					say(script, player, n, "Oh dear. I don't have enough money");
				}
			}
		} else if (option1 == 2) {
			npcsay(script, player, n, "I haven't seen him",
					"I'm sure if he's been to Al Kharid recently",
					"Someone around here will have seen him though");
		}
	}
}

package fastrsc.content.plugins.authentic.npcs.varrock;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class HeadChef implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Hello welcome to the chef's guild",
			"Only accomplished chefs and cooks are allowed in here",
			"Feel free to use any of our facilities");
		if (config(script).WANT_CUSTOM_QUESTS
		&& getMaxLevel(player, Skill.COOKING.id()) >= 99) {
			npcsay(script, player, n, "Also for your skill level",
				"i can offer you cape",
				"to show all your skill of cooking",
				"the cost is 99,000 coins");
			int choice2 = multi(script, player, n, true, "I'll buy one", "Not at the moment");
			if (choice2 == 0) {
				if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 99000) {
					if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 99000)) > -1) {
						give(player, ItemId.COOKING_CAPE.id(), 1);
						npcsay(script, player, n, "if you wear this cape while cooking",
							"you'll be able to cook much faster");
					}
				} else {
					npcsay(script, player, n, "come back with the money anytime");
				}
			}
		}

	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.HEAD_CHEF.id();
	}

}

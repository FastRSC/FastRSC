package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class RobinBanks implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		if (getMaxLevel(player, Skill.THIEVING.id()) >= 99) {
			if (config(script).WANT_CUSTOM_QUESTS) {
				npcsay(script, player, n, "think you've mastered thieving?",
					"you know nothing",
					"but i never avoid a chance to get more coin",
					"hand over 99,000 and you can have this cape");
				int choice2 = multi(script, player, n, true, "I'll buy one", "Not at the moment");
				if (choice2 == 0) {
					if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 99000) {
						if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 99000)) > -1) {
							give(player, ItemId.THIEVING_CAPE.id(), 1);
							npcsay(script, player, n, "wearing this cape makes you more nimble",
								"your victims won't feel your attempts as often",
								"now get lost");
						}
					}  else {
						npcsay(script, player, n, "i won't sell it for less",
							"you call yourself a thief?");
					}
				} else {
					npcsay(script, player, n, "if you know what's good for you",
						"you'll remove yourself from this place");
				}
			}
		} else {
			npcsay(script, player, n, "if you know what's good for you",
				"you'll remove yourself from this place");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.ROBIN_BANKS.id();
	}
}

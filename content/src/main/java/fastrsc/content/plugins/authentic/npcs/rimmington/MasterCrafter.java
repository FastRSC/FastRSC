package fastrsc.content.plugins.authentic.npcs.rimmington;


import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class MasterCrafter implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.MASTER_CRAFTER.id()) {
			npcsay(script, player, n, "Hello welcome to the Crafter's guild",
				"Accomplished crafters from all over the land come here",
				"All to use our top notch workshops");
			if (config(script).WANT_CUSTOM_SPRITES
				&& getMaxLevel(player, Skill.CRAFTING.id()) >= 99) {

				if (multi(script, player, n, "That's a nice cape you've got on there",
					"Thank you. Have a nice day") == 0) {

					npcsay(script, player, n, "Ah yes",
						"This cape is only granted to those who have mastered Crafting",
						"I see that you too are a master craftworker",
						"Would you like to buy a Crafting cape for 99,000 coins?");
					if (multi(script, player, n, "Yes please", "No thank you") == 0) {
						if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 99000) {
							mes(script, "The Master Crafter takes your coins");
							delay(script, 3);
							if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 99000)) > -1) {
								mes(script, "And hands you a Crafting cape");
								delay(script, 3);
								give(player, ItemId.CRAFTING_CAPE.id(), 1);
								npcsay(script, player, n, "There you are",
									"This cape will allow you to teleport to this guild as much as you like",
									"You can also wear this cape instead of an apron to gain entry");
							}
						} else {
							npcsay(script, player, n, "Sorry, you don't have enough coins");
						}
					}
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.MASTER_CRAFTER.id();
	}
}

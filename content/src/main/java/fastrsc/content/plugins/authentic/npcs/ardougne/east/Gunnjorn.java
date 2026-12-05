package fastrsc.content.plugins.authentic.npcs.ardougne.east;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.misc.FishingCape;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.delay;
import static fastrsc.content.api.plugins.Functions.mes;
import static fastrsc.content.api.plugins.RuneScript.*;
import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class Gunnjorn implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.GUNNJORN.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() != NpcId.GUNNJORN.id()) return;

		npcsay(script, "Haha welcome to my obstacle course",
				"Have fun, but remember this isn't a child's playground",
				"People have died here", "The best way to train",
				"Is to go round the course in a clockwise direction");

		// Skillcape
		if (config(script).WANT_CUSTOM_SPRITES) {
			if (multi(script, "Do barbarians often wear capes?", "Thank you") == 0) {
				npcsay(script, "Not usually", "But this cape is worn by only the most agile warriors");
				if (player.getSkills().getMaxStat(Skill.AGILITY.id()) >= 99) {
					npcsay(script, "You definitely look like someone who's worthy of this cape",
						"I can sell you one for 99,000 gold",
						"This cape will give you superhuman balance",
						"And also allow you to travel to the Yanille agility dungeon",
						"Do you want one?");
					if (multi(script, "Yes", "No thankyou") == 0) {
						if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 99000) {
							mes(script, "Gunnjorn takes your coins");
							delay(script, 3);
							if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 99000)) > -1) {
								mes(script, "And hands you an Agility cape");
								delay(script, 3);
								give(player, ItemId.AGILITY_CAPE.id(), 1);
								npcsay(script, "Wear it with pride");
							}
						} else {
							npcsay(script, "You don't have enough coins on you!");
						}
					}
				} else {
					npcsay(script, "You'd better get back to running the course if you ever want one");
				}
			}
		}
	}
}

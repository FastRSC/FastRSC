package fastrsc.content.plugins.authentic.npcs.yanille;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class WizardFrumscone implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.WIZARD_FRUMSCONE.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.WIZARD_FRUMSCONE.id()) {
			npcsay(script, player, n, "Do you like my magic zombies",
				"Feel free to kill them",
				"Theres plenty more where these came from");
			if (config(script).WANT_CUSTOM_SPRITES
				&& getMaxLevel(player, Skill.MAGIC.id()) >= 99) {
				if (multi(script, player, n, "Does your cape have any magical properties?",
					"I was going to kill them with or without your permission") == 0) {

					npcsay(script, player, n, "Yes it does",
						"Only masters of magic can harness its power",
						"It seems that you are ready for such power",
						"It will only cost you 99,000 coins.");
					if (multi(script, player, n, "I am ready", "I am not ready") == 0) {
						if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 99000) {
							mes(script, "Wizard Frumscone takes your coins");
							delay(script, 3);
							if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 99000)) > -1) {
								mes(script, "And hands you a Magic cape");
								delay(script, 3);
								give(player, ItemId.MAGIC_CAPE.id(), 1);
								npcsay(script, player, n, "You have now been bestowed with great power",
									"This cape will allow you to cast some spells without using runes");
							}
						} else {
							npcsay(script, player, n, "You do not have enough coins to unlock your full power");
						}
					}
				}
			}
		}
	}
}

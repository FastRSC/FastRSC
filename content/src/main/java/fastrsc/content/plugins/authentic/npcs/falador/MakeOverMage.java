package fastrsc.content.plugins.authentic.npcs.falador;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.plugins.custom.quests.free.PeelingTheOnion;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class MakeOverMage implements TalkNpcTrigger {
	@Override
	public void onTalkNpc(Script script, Player player, final Npc npc) {
		if (config(script).PRIDE_MONTH && !(player.getCarriedItems().hasCatalogID(ItemId.CAPE_OF_INCLUSION.id())
			|| player.getBank().hasItemId(ItemId.CAPE_OF_INCLUSION.id()))) {
			say(script, player, npc, "What is that cape you're wearing?");
			npcsay(script, player, npc, "Oh this?", "It's a cape of inclusion",
				"It's meant to show that the people of runescape",
				"support acceptance and inclusion",
				"And a small symbol to show that we can all get along");
			if (multi(script, player, npc, "Can I have one?", "Ok") == 0) {
				npcsay(script, player, npc, "Sure! Wear it with pride, and spread the message of love everywhere");
				give(player, ItemId.CAPE_OF_INCLUSION.id(), 1);
				mes(script, "The make over mage hands you your very own cape of inclusion");
				player.getCache().store("pride_cape", player.getWorld().wallTime());
				delay(script, 3);
				return;
			}
		}
		if (config(script).WANT_CUSTOM_QUESTS && player.getQuestStage(Quests.PEELING_THE_ONION) >= PeelingTheOnion.STATE_SEDRIDOR_SUGGESTED_YOU_VISIT_MAKE_OVER_MAGE) {
			PeelingTheOnion.makeOverMageDialogue(script, player, npc);
			return;
		}
		if (player.getCache().hasKey("ogre_makeover_voucher")) {
			PeelingTheOnion.freeMakeover(script, player, npc);
			return;
		}

		makeOverMageAuthenticDialogue(script, player, npc);
	}

	public static void makeOverMageAuthenticDialogue(Script script, Player player, Npc npc) {
		npcsay(script, player, npc, "Are you happy with your looks?",
			"If not I can change them for the cheap cheap price",
			"Of 3000 coins");
		int opt = multi(script, player, npc, "I'm happy with how I look thank you",
			"Yes change my looks please");
		if (opt == 1) {
			if (!ifheld(player, ItemId.COINS.id(), 3000)) {
				say(script, player, npc, "I'll just go and get the cash");
			} else {
				if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 3000)) == -1) return;
				ActionSender.sendAppearanceScreen(player);
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.MAKE_OVER_MAGE.id();
	}

}

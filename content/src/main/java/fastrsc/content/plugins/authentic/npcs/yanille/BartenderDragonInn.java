package fastrsc.content.plugins.authentic.npcs.yanille;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class BartenderDragonInn implements
	TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		if (n.getID() == NpcId.BARTENDER_YANILLE.id()) {
			npcsay(script, player, n, "What can I get you?");
			say(script, player, n, "What's on the menu?");
			npcsay(script, player, n, "Dragon bitter and Greenmans ale");
			int option = multi(script, player, n, "I'll give it a miss I think",
				"I'll try the dragon bitter",
				"Can I have some greenmans ale?");

			if (option == 0) {
				npcsay(script, player, n, "Come back when you're a little thirstier");
			}

			else if (option == 1) {
				npcsay(script, player, n, "Ok, that'll be two coins");
				if (ifheld(player, ItemId.COINS.id(), 2)) {
					player.message("You buy a pint of dragon bitter");
					give(player, ItemId.DRAGON_BITTER.id(), 1);
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2));
				} else {
					say(script, player, n, "Oh dear. I don't seem to have enough money");
				}
			}

			else if (option == 2) {
				npcsay(script, player, n, "Ok, that'll be ten coins");
				if (ifheld(player, ItemId.COINS.id(), 10)) {
					player.message("You buy a pint of ale");
					give(player, ItemId.GREENMANS_ALE.id(), 1);
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 10));
				} else {
					say(script, player, n, "Oh dear. I don't seem to have enough money");
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BARTENDER_YANILLE.id();
	}

}

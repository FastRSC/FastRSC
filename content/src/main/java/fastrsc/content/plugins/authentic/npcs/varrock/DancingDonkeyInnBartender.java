package fastrsc.content.plugins.authentic.npcs.varrock;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class DancingDonkeyInnBartender implements TalkNpcTrigger {

	public static int BARTENDER = NpcId.BARTENDER_EAST_VARROCK.id();

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == BARTENDER;
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == BARTENDER) {
			say(script, player, n, "hello");
			npcsay(script, player, n, "good day to you, brave adventurer",
				"can i get you a refreshing beer");
			int menu = multi(script, player, n,
				"yes please",
				"no thanks",
				"how much?");
			if (menu == 0) {
				buyBeer(script, player, n);
			} else if (menu == 1) {
				npcsay(script, player, n, "let me know if you change your mind");
			} else if (menu == 2) {
				npcsay(script, player, n, "two gold pieces a pint",
					"so, what do you say?");
				int subMenu = multi(script, player, n,
					"yes please",
					"no thanks");
				if (subMenu == 0) {
					buyBeer(script, player, n);
				} else if (subMenu == 1) {
					npcsay(script, player, n, "let me know if you change your mind");
				}
			}
		}
	}

	private void buyBeer(Script script, Player player, Npc n) {
		npcsay(script, player, n, "ok then, that's two gold coins please");
		if (ifheld(player, ItemId.COINS.id(), 2)) {
			player.message("you give two coins to the barman");
			var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2));
			player.message("he gives you a cold beer");
			give(player, ItemId.BEER.id(), 1);
			npcsay(script, player, n, "cheers");
			say(script, player, n, "cheers");
		} else {
			player.message("you don't have enough gold");
		}
	}
}

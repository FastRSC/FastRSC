package fastrsc.content.plugins.authentic.npcs.ardougne.east;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.time.Instant;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class SilkMerchant implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (player.getCache().hasKey("silkStolen") && ((player.getWorld().wallTime() / 1000) < player.getCache().getLong("silkStolen") + 1200)) {
			npcsay(script, player, n, "Do you really think I'm going to buy something",
				"That you have just stolen from me",
				"guards guards");

			Npc attacker = ifnearvisnpc(script, player, NpcId.GUARD_ARDOUGNE.id(), 5); // Guard

			if (attacker != null)
				attacker.setChasing(player);

		} else if (player.getCarriedItems().hasCatalogID(ItemId.SILK.id(), Optional.of(false))) {
			say(script, player, n, "Hello I have some fine silk from Al Kharid to sell to you");
			npcsay(script, player, n, "Ah I may be intersted in that",
				"What sort of price were you looking at per piece of silk?");
			int menu = multi(script, player, n, "20 coins", "80 coins", "120 coins", "200 coins");
			if (menu == 0) {
				npcsay(script, player, n, "Ok that suits me");
				if (player.getCarriedItems().remove(new Item(ItemId.SILK.id())) != -1) {
					give(player, ItemId.COINS.id(), 20);
				}
			} else if (menu == 1) {
				npcsay(script, player, n, "80 coins that's a bit steep", "How about 40 coins");
				int reply2 = multi(script, player, n, "Ok 40 sounds good", "50 and that's my final price", "No that is not enough");
				if (reply2 == 0) {
					if (player.getCarriedItems().remove(new Item(ItemId.SILK.id())) != -1) {
						give(player, ItemId.COINS.id(), 40);
					}
				} else if (reply2 == 1) {
					npcsay(script, player, n, "Done");
					if (player.getCarriedItems().remove(new Item(ItemId.SILK.id())) != -1) {
						give(player, ItemId.COINS.id(), 50);
					}
				}
			} else if (menu == 2) {
				npcsay(script, player, n, "You'll never get that much for it",
					"I'll be generous and give you 50 for it");
				int reply = multi(script, player, n, false, "Ok I guess 50 will do", "I'll give it to you for 60", "No that is not enough");
				if (reply == 0) {
					say(script, player, n, "Ok I guess 50 will do");
					if (player.getCarriedItems().remove(new Item(ItemId.SILK.id())) != -1) {
						give(player, ItemId.COINS.id(), 50);
					}
				} else if (reply == 1) {
					say(script, player, n, "I'll give it you for 60");
					npcsay(script, player, n, "You drive a hard bargain", "but I guess that will have to do");
					if (player.getCarriedItems().remove(new Item(ItemId.SILK.id())) != -1) {
						give(player, ItemId.COINS.id(), 60);
					}
				} else if (reply == 2) {
					say(script, player, n, "No that is not enough");
				}
			} else if (menu == 3) {
				npcsay(script, player, n, "Don't be ridiculous that is far to much",
					"You insult me with that price");
			}
		} else {
			npcsay(script, player, n, "I buy silk",
				"If you get any silk to sell bring it here");
		}
	}

	// WHEN STEALING AND CAUGHT BY A MERCHANT ("Hey thats mine");
	// Delay player busy (3000); after stealing and Npc shout out to you.

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SILK_MERCHANT.id();
	}
}

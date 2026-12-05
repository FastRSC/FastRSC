package fastrsc.content.plugins.authentic.npcs.shilo;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class Serevel implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.SEREVEL.id()) {
			say(script, player, n, "Hello");
			npcsay(script, player, n, "Hello Bwana.",
				"Are you interested in buying a ticket for the 'Lady of the Waves'?",
				"It's a ship that can take you to either Port Sarim or Khazard Port",
				"The ship lies west of Shilo Village and south of Cairn Island.",
				"The tickets cost 100 Gold Pieces.",
				"Would you like to purchase a ticket Bwana?");
			int menu = multi(script, player, n,
				"Yes, that sounds great!",
				"No thanks.");
			if (menu == 0) {
				if (ifheld(player, ItemId.COINS.id(), 100)) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 100));
					npcsay(script, player, n, "Great, nice doing business with you.");
					give(player, ItemId.SHIP_TICKET.id(), 1);
				} else {
					npcsay(script, player, n, "Sorry Bwana, you don't have enough money.",
						"Come back when you have 100 Gold Pieces.");
				}
			} else if (menu == 1) {
				npcsay(script, player, n, "Fair enough Bwana, let me know if you change your mind.");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SEREVEL.id();
	}

}

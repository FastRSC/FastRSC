package fastrsc.content.plugins.authentic.npcs.khazard;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class Docky implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.DOCKY.id()) {
			say(script, player, n, "hello there");
			npcsay(script, player, n, "ah hoy there, wanting",
				"to travel on the beatiful",
				"lady valentine are we");
			int menu = multi(script, player, n, "not really, just looking around", "where are you travelling to");
			if (menu == 0) {
				npcsay(script, player, n, "o.k land lover");
			} else if (menu == 1) {
				npcsay(script, player, n, "we sail direct to Birmhaven port",
					"it really is a speedy crossing",
					"so would you like to come",
					"it cost's 30 gold coin's");
				int travel = multi(script, player, n, false, //do not send over
					"no thankyou", "ok");
				if (travel == 0) {
					say(script, player, n, "no thankyou");
				} else if (travel == 1) {
					say(script, player, n, "Ok");
					if (ifheld(player, ItemId.COINS.id(), 30)) {
						mes(script, "You pay 30 gold");
						delay(script, 3);
						// The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
						if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 30)) == -1) return;
						mes(script, "You board the ship");
						delay(script, 5);
						player.teleport(467, 647);
						delay(script, 3);
						player.message("The ship arrives at Port Birmhaven");
					} else {
						say(script, player, n, "Oh dear I don't seem to have enough money");
					}
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.DOCKY.id();
	}
}

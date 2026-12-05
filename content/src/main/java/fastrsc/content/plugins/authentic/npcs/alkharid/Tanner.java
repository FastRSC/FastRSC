package fastrsc.content.plugins.authentic.npcs.alkharid;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Tanner implements TalkNpcTrigger {
	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		npcsay(script, player, n, "Greetings friend I'm a manufacturer of leather");
		int option = multi(script, player, n, false, //do not send over
			"Can I buy some leather then?",
			"Here's some cow hides, can I buy some leather now?",
			"Leather is rather weak stuff");

		switch (option) {
			case 0:
				say(script, player, n, "Can I buy some leather then?");
				npcsay(script, player, n, "I make leather from cow hides", "Bring me some of them and a gold coin per hide");
				break;
			case 1:
				say(script, player, n, "Here's some cow hides, Can I buy some leather");
				npcsay(script, player, n, "Ok");
				while (true) {
					delay(script);
					if (player.getCarriedItems().getInventory().countId(ItemId.COW_HIDE.id()) < 1) {
						say(script, player, n, "I don't have any cow hides left now");
						break;
					} else if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) < 1) {
						//message possibly non kosher
						say(script, player, n, "I don't have any coins left now");
						break;
					} else if (player.getCarriedItems().remove(new Item(ItemId.COW_HIDE.id())) > -1 && player.getCarriedItems().remove(new Item(ItemId.COINS.id())) > -1) {
						player.message("You swap a cow hide for a piece of leather");
						give(player, ItemId.LEATHER.id(), 1);
					} else {
						break;
					}
				}
				break;
			case 2:
				say(script, player, n, "Leather is rather weak stuff");
				npcsay(script, player, n, "Well yes if all you're concerned with how much it will protect you in a fight");
				break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.TANNER.id();
	}

}

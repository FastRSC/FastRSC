package fastrsc.content.plugins.authentic.npcs.ardougne.east;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class BartenderFlyingHorseInn implements TalkNpcTrigger {

	public final int BARTENDER = NpcId.BARTENDER_ARDOUGNE.id();

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == BARTENDER;
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == BARTENDER) {
			npcsay(script, player, n, "Would you like to buy a drink?");
			say(script, player, n, "What do you serve?");
			npcsay(script, player, n, "Beer");
			int menu = multi(script, player, n,
				"I'll have a beer then",
				"I'll not have anything then");
			if (menu == 0) {
				npcsay(script, player, n, "Ok, that'll be two coins");
				if (ifheld(player, ItemId.COINS.id(), 2)) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 2));
					give(player, ItemId.BEER.id(), 1);
					player.message("You buy a pint of beer");
				} else {
					say(script, player, n, "Oh dear. I don't seem to have enough money");
				}
			}
		}
	}
}

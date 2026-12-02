package fastrsc.content.plugins.authentic.npcs.khazard;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public final class KhazardBartender implements
	TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.KHAZARD_BARTENDER.id()) {
			say(script, player, n, "Hello");
			npcsay(script, player, n,
				"Hello, what can i get you? we have all sorts of brew");
			int bar = multi(script, player, n, "I'll have a beer please",
				"I'd like a khali brew please", "Got any news?");
			if (bar == 0) {
				npcsay(script, player, n, "There you go, that's one gold coin");
				// The beer is not given without the coin, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.COINS.id(), 1)) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BEER.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id()));
			} else if (bar == 1) {
				npcsay(script, player, n, "There you go", "No charge");
				give(player, ItemId.KHALI_BREW.id(), 1);
			} else if (bar == 2) {
				npcsay(script, player, n,
					"Well have you seen the famous khazard fight arena?",
					"I've seen some grand battles in my time..",
					"Ogres, goblins, even dragons, they all come to fight",
					"The poor slaves of general khazard");
			}
		}

	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.KHAZARD_BARTENDER.id();
	}
}

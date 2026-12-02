package fastrsc.content.plugins.authentic.npcs.lostcity;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class FairyLunderwin implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.FAIRY_LUNDERWIN.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.FAIRY_LUNDERWIN.id()) {
			npcsay(script, player, n, "I am buying cabbage, we have no such thing where I come from",
				"I pay hansomly for this wounderous object",
				"Would 100 gold coins per cabbage be a fair price?");
			if (player.getCarriedItems().hasCatalogID(ItemId.CABBAGE.id(), Optional.of(false))
				|| player.getCarriedItems().hasCatalogID(ItemId.SPECIAL_DEFENSE_CABBAGE.id(), Optional.of(false))) {
				int menu = multi(script, player, n, false, //do not send over
					"Yes, I will sell you all my cabbages",
					"No, I will keep my cabbbages");
				if (menu == 0) {
					say(script, player, n, "Yes, I will sell you all my cabbages");
					while (player.getCarriedItems().hasCatalogID(ItemId.CABBAGE.id(), Optional.of(false))
						|| player.getCarriedItems().hasCatalogID(ItemId.SPECIAL_DEFENSE_CABBAGE.id(), Optional.of(false))) {
						mes(script, "You sell a cabbage");
						delay(script);
						if (player.getCarriedItems().hasCatalogID(ItemId.CABBAGE.id(), Optional.of(false))) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.CABBAGE.id(), 1));
						} else if (player.getCarriedItems().hasCatalogID(ItemId.SPECIAL_DEFENSE_CABBAGE.id(), Optional.of(false))) {
							var _ = player.getCarriedItems().remove(new Item(ItemId.SPECIAL_DEFENSE_CABBAGE.id(), 1));
						}
						give(player, ItemId.COINS.id(), 100);
					}
					npcsay(script, player, n, "Good doing buisness with you");
				} else if (menu == 1) {
					say(script, player, n, "No, I will keep my cabbages");
				}
			} else {
				say(script, player, n, "Alas I have no cabbages either");
			}
		}
	}
}

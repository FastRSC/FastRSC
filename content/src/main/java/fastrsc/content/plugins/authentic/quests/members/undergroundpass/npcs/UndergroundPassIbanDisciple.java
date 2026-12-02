package fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class UndergroundPassIbanDisciple implements TalkNpcTrigger, KillNpcTrigger {

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return n.getID() == NpcId.IBAN_DISCIPLE.id();
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.IBAN_DISCIPLE.id()) {
			if (player.getQuestStage(Quests.UNDERGROUND_PASS) == -1) {
				mes(script, "you search the diciples remains");
				delay(script, 3);
				if (!player.getCarriedItems().hasCatalogID(ItemId.STAFF_OF_IBAN.id(), Optional.empty())
					&& !player.getCarriedItems().hasCatalogID(ItemId.STAFF_OF_IBAN_BROKEN.id(), Optional.empty())) {
					player.message("and find a staff of iban");
					give(player, ItemId.STAFF_OF_IBAN_BROKEN.id(), 1);
				} else {
					player.message("but find nothing");
				}
			} else {
				addobject(ItemId.ROBE_OF_ZAMORAK_TOP.id(), 1, player.getX(), player.getY(), player);
				addobject(ItemId.ROBE_OF_ZAMORAK_BOTTOM.id(), 1, player.getX(), player.getY(), player);
			}
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		say(script, player, n, "hi");
		if (!player.getCarriedItems().getEquipment().hasEquipped(ItemId.ROBE_OF_ZAMORAK_TOP.id())
			|| !player.getCarriedItems().getEquipment().hasEquipped(ItemId.ROBE_OF_ZAMORAK_BOTTOM.id())) {
			npcsay(script, player, n, "an imposter....die scum");
			n.startCombat(player);
		} else {
			int selected = DataConversions.getRandom(script).nextInt(4);

			if (selected == 0) {
				// nothing
			} else if (selected == 1) {
				npcsay(script, player, n, "hail the great one, my lord iban", "i die for you again and again");
				say(script, player, n, "is that possible?");
				npcsay(script, player, n, "under iban anything is possible", "death is only the beginning");
			} else if (selected == 2) {
				npcsay(script, player, n, "som molica aniul demonte");
				say(script, player, n, "pardon");
				npcsay(script, player, n, "som molica aniul demonte");
			} else if (selected == 3) {
				npcsay(script, player, n, "iban is our father, our guide", "soon he will rule all life");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n)  {
		return n.getID() == NpcId.IBAN_DISCIPLE.id();
	}
}

package fastrsc.content.plugins.authentic.quests.members.undergroundpass.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.KillNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class UndergroundPassKalrag implements KillNpcTrigger {

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return n.getID() == NpcId.KALRAG.id();
	}

	@Override
	public void onKillNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.KALRAG.id()) {
			mes(script, "kalrag slumps to the floor");
			delay(script, 3);
			mes(script, "poison flows from the corpse over the soil");
			delay(script, 3);
			if (!player.getCache().hasKey("poison_on_doll") && player.getQuestStage(Quests.UNDERGROUND_PASS) == 6) {
				if (player.getCarriedItems().hasCatalogID(ItemId.A_DOLL_OF_IBAN.id(), Optional.of(false))) {
					mes(script, "you smear the doll of iban in the poisoned blood");
					delay(script, 3);
					player.message("it smells horrific");
					player.getCache().store("poison_on_doll", true);
				} else {
					mes(script, "it quikly seeps away into the earth");
					delay(script, 3);
					player.message("you dare not collect any without ibans doll");
				}
			}
		}
	}
}

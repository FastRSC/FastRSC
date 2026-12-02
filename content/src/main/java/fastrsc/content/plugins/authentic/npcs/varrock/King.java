package fastrsc.content.plugins.authentic.npcs.varrock;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import static fastrsc.content.plugins.authentic.quests.free.ShieldOfArrav.isBlackArmGang;
import fastrsc.content.runtime.Script;

public class King implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.KING.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (player.getCarriedItems().hasCatalogID(ItemId.CERTIFICATE.id(), Optional.of(false))) {
			say(script, player, n, "Your majesty", "I have come to claim the reward",
				"For the return of the shield of Arrav");
			if (player.getQuestStage(Quests.SHIELD_OF_ARRAV) == 5) {
				mes(script, "You show the certificate to the king");
				delay(script, 3);
				npcsay(script, player, n, "My goodness",
					"This is the claim for a reward put out by my father",
					"I never thought I'd see anyone claim this reward",
					"I see you are claiming half the reward",
					"So that would come to 600 gold coins");
				mes(script, "You hand over a certificate");
				delay(script, 3);
				mes(script, "The king gives you 600 coins");
				delay(script, 3);
				// The certificate may be gone by the end of the wait, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.CERTIFICATE.id())) == -1) return;
				player.sendQuestComplete(script, Quests.SHIELD_OF_ARRAV);
				if (isBlackArmGang(player))
					player.updateQuestStage(Quests.SHIELD_OF_ARRAV, -2);
				return;
			} else if (player.getQuestStage(Quests.SHIELD_OF_ARRAV) >= 0) {
				npcsay(script, player, n, "The name on this certificate isn't yours!",
					"I can't give you the reward",
					"Unless you do the quest yourself");
			} else {
				npcsay(script, player, n, "You have already claimed the reward",
					"You can't claim it twice");
				mes(script, "Why don't you give this certificate");
				delay(script, 3);
				mes(script, "To whoever helped you get the shield");
				delay(script, 3);
			}
			return;
		} else if (player.getCarriedItems().hasCatalogID(ItemId.BROKEN_SHIELD_ARRAV_1.id(), Optional.of(false))
			&& player.getCarriedItems().hasCatalogID(ItemId.BROKEN_SHIELD_ARRAV_2.id(), Optional.of(false))) {
			say(script, player, n, "Your majesty",
				"I have recovered the shield of Arrav",
				"I would like to claim the reward");
			npcsay(script, player, n, "The shield of Arrav, eh?",
				"Yes, I do recall my father putting a reward out for that",
				"Very well",
				"Go get the authenticity of the shield verified",
				"By the curator at the museum",
				"And I will grant you your reward");
			return;
		}
		say(script, player, n, "Greetings, your majesty");
		npcsay(script, player, n, "Do you have anything of import to say?");
		say(script, player, n, "Not really");
		npcsay(script, player, n, "You will have to excuse me then", "I am very busy",
			"I have a kingdom to run");
	}
}

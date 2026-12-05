package fastrsc.content.plugins.authentic.npcs.taverly;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Lady implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, player.getText("LadyGoodDayToYou"));

		ArrayList<String> options = new ArrayList<>();

		options.add("Who are you?");
		options.add("Good day");
		if ((player.getQuestStage(Quests.MERLINS_CRYSTAL) >= 3 || player.getQuestStage(Quests.MERLINS_CRYSTAL) == -1)
			&& !player.getCarriedItems().hasCatalogID(ItemId.EXCALIBUR.id(), Optional.empty())) {

			options.add("I seek the sword Excalibur");
		}

		String finalOptions[] = new String[options.size()];
		int option = multi(script, player, n, options.toArray(finalOptions));
		if (option == 0) {
			npcsay(script, player, n, "I am the lady of the lake");
		} else if (option == 2) {
			npcsay(script, player,
				n,
				"Aye, I have that artifact in my possesion",
				"Tis very valuable and not an artifact to be given away lightly",
				"I would want to give it away only to one who is worthy and good");
			say(script, player, n, "And how am I meant to prove that");
			npcsay(script, player, n, "I will set a test for you",
				"First I need you to travel to Port Sarim",
				"Then go to the upstairs room of the jeweller's shop there");
			say(script, player, n, "Ok that seems easy enough");
			player.getCache().store("lady_test", true);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.LADY_LAKE.id();
	}

}

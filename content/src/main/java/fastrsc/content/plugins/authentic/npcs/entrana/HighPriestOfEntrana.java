package fastrsc.content.plugins.authentic.npcs.entrana;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class HighPriestOfEntrana implements TalkNpcTrigger {

	private static void entranaPriestDialogue(Script script, Player player, Npc n, int cID) {
		if (cID == -1) {
			npcsay(script, player, n, "Many greetings welcome to our fair island");
			if (player.getQuestStage(Quests.THE_HOLY_GRAIL) >= 2) {
				say(script, player, n, "Hello, I am in search of the holy grail");
				npcsay(script, player, n, "The object of which you speak did once pass through holy entrana",
					"I know not where it is now",
					"Nor do I really care");
				n = ifnearvisnpc(script, player, NpcId.CRONE.id(), 20);
				if (n != null) {
					npcsay(script, player, n, "Wait!",
						"Did you say the grail?",
						"You are a grail knight yes?",
						"Well you'd better hurry, a fisher king is in pain");
					say(script, player, n, "Well I would but I don't know where I am going");
					npcsay(script, player, n, "Go to where the six heads face",
						"blow the whistle and away you go");
					if (player.getQuestStage(Quests.THE_HOLY_GRAIL) == 2) {
						player.updateQuestStage(Quests.THE_HOLY_GRAIL, 3);
					}
					int menu = multi(script, player, n,
						"What are the six heads?",
						"What's a fisher king?",
						"Ok I will go searching",
						"What do you mean by the whistle?");
					if (menu == 0) {
						entranaPriestDialogue(script, player, n, EntranaPriest.sixHeads);
					} else if (menu == 1) {
						entranaPriestDialogue(script, player, n, EntranaPriest.fisherKing);
					} else if (menu == 3) {
						entranaPriestDialogue(script, player, n, EntranaPriest.whistle);
					}
				}
				return;
			} else {
				npcsay(script, player, n, "enjoy your stay hear",
					"May it be spiritually uplifting");
			}
		}
		switch (cID) {
			case EntranaPriest.fisherKing:
				npcsay(script, player, n, "The fisher king is the owner and slave of the grail");
				say(script, player, n, "What are the four heads?");
				//authentic from replay ended dialogue
				break;
			case EntranaPriest.sixHeads:
				npcsay(script, player, n, "The six  stone heads have appeared just recently in the world",
					"They all face the point of realm crossing",
					"Find where two of the heads face",
					"And you should be able to pinpoint where it is");
				int m = multi(script, player, n, false, //do not send over
					"What's a fisher king?",
					"Ok I will go searching",
					"What do you mean by the whistle?",
					"the point of realm crossing?");
				if (m == 0) {
					say(script, player, n, "What's a fisher king?");
					entranaPriestDialogue(script, player, n, EntranaPriest.fisherKing);
				} else if (m == 1) {
					say(script, player, n, "Ok I will go searching");
				} else if (m == 2) {
					say(script, player, n, "What do you mean by the whistle?");
					entranaPriestDialogue(script, player, n, EntranaPriest.whistle);
				} else if (m == 3) {
					say(script, player, n, "The point of realm crossing");
					npcsay(script, player, n, "The realm of the fisher king is not quite of this reality",
						"It is of a reality very close to ours though",
						"Where it's easiest to cross that is a point of realm crossing");
				}
				break;
			case EntranaPriest.whistle:
				npcsay(script, player, n, "You don't know about the whistles yet?",
					"the whistles are easy",
					"You will need one to get to and from the fisher king's realm",
					"they reside in a haunted manor house in Misthalin",
					"though you may not perceive them unless you carry something",
					"From the realm of the fisher king");
				int m1 = multi(script, player, n, false, //do not send over
					"What are the four heads?",
					"What's a fisher king?",
					"Ok I will go searching");
				if (m1 == 0) {
					say(script, player, n, "What are the six heads?");
					entranaPriestDialogue(script, player, n, EntranaPriest.sixHeads);
				} else if (m1 == 1) {
					say(script, player, n, "What's a fisher king?");
					entranaPriestDialogue(script, player, n, EntranaPriest.fisherKing);
				} else if (m1 == 2) {
					say(script, player, n, "Ok I will go searching");
				}
				break;
		}
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		if (n.getID() == NpcId.HIGH_PRIEST_OF_ENTRANA.id()) {
			entranaPriestDialogue(script, player, n, -1);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.HIGH_PRIEST_OF_ENTRANA.id();
	}

	class EntranaPriest {
		public static final int fisherKing = 0;
		public static final int sixHeads = 1;
		public static final int whistle = 2;
	}

}

package fastrsc.content.plugins.authentic.npcs.lumbridge;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Priest implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {// that could work
		if (player.getQuestStage(Quests.THE_RESTLESS_GHOST) == 1) {
			npcsay(script, player, n, "Have you got rid of the ghost yet?");
			say(script, player, n, "I can't find father Urhney at the moment");
			npcsay(script, player,
				n,
				"Well to get to the swamp he is in",
				"you need to go round the back of the castle",
				"The swamp is on the otherside of the fence to the south",
				"You'll have to go through the wood to the west to get round the fence",
				"Then you'll have to go right into the eastern depths of the swamp");
			return;
		}
		if (player.getQuestStage(Quests.THE_RESTLESS_GHOST) >= 2) {
			npcsay(script, player, n, "Have you got rid of the ghost yet?");
			if (player.getQuestStage(Quests.THE_RESTLESS_GHOST) == 2) {
				say(script, player, n, "I had a talk with father Urhney",
					"He has given me this funny amulet to talk to the ghost with");
				npcsay(script, player, n, "I always wondered what that amulet was",
					"Well I hope it's useful. Tell me if you get rid of the ghost");
			} else if (player.getQuestStage(Quests.THE_RESTLESS_GHOST) == 3
				&& !player.getCarriedItems().hasCatalogID(ItemId.QUEST_SKULL.id(), Optional.of(false))) {
				say(
				script, 	player,
					n,
					"I've found out that the ghost's corpse has lost its skull",
					"If I can find the skull the ghost will go");
				npcsay(script, player, n, "That would explain it",
					"Well I haven't seen any skulls");
				say(script, player, n, "Yes I think a warlock has stolen it");
				npcsay(script, player, n, "I hate warlocks", "Ah well good luck");
			} else if (player.getQuestStage(Quests.THE_RESTLESS_GHOST) == 3
				&& player.getCarriedItems().hasCatalogID(ItemId.QUEST_SKULL.id(), Optional.of(false))) {
				say(script, player, n, "I've finally found the ghost's skull");
				npcsay(script, player, n,
					"Great. Put it in the ghost's coffin and see what happens!");
			}
			return;
		}
		npcsay(script, player, n, "Welcome to the church of holy Saradomin");

		ArrayList<String> options = new ArrayList<>();
		options.add("Who's Saradomin?");
		options.add("Nice place you've got here");
		if (player.getQuestStage(Quests.THE_RESTLESS_GHOST) <= 0) {
			options.add("I'm looking for a quest");
		}
		String[] finalOptions = new String[options.size()];
		int option = multi(script, player, n, options.toArray(finalOptions));

		if (option == 0) {
			npcsay(script, player,
				n,
				"Surely you have heard of the God, Saradomin?",
				"He who creates the forces of goodness and purity in this world?",
				"I cannot believe your ignorance!",
				"This is the God with more followers than any other!",
				"At least in these parts!",
				"He who along with his brothers Guthix and Zamorak created this world");
			option = multi(script, player, n,
				"Oh that Saradomin",
				"Oh sorry I'm not from this world"
			);

			if (option == 0) {
				npcsay(script, player, n, "There is only one Saradomin");
			}
			else if (option == 1) {
				npcsay(script, player, n, "That's strange",
					"I thought things not from this world were all slime and tenticles");
				option = multi(script, player, n,
					"You don't understand. This is a computer game",
					"I am - do you like my disguise?"
				);
				if (option == 0) {
					npcsay(script, player, n,
						"I beg your pardon?");
					say(script, player, n, "Never mind");
				}
				else if (option == 1) {
					npcsay(script, player, n,
						"Aargh begone foul creature from another dimension");
					say(script, player, n,
						"Ok, Ok, It was a joke");
				}
			}
		}

		else if (option == 1) {
			npcsay(script, player, n, "It is, isn't it?", "It was built 230 years ago");
		}

		else if (option == 2 && player.getQuestStage(Quests.THE_RESTLESS_GHOST) <= 0) {
			if (player.getQuestStage(Quests.THE_RESTLESS_GHOST) == 0) {
				npcsay(script, player, n,
					"That's lucky, I need someone to do a quest for me");
				say(script, player, n, "Ok I'll help");
				npcsay(script, player,
					n,
					"Ok the problem is, there is a ghost in the church graveyard",
					"I would like you to get rid of it",
					"If you need any help",
					"My friend father Urhney is an expert on ghosts",
					"I believe he is currently living as a hermit",
					"He has a little shack somewhere in the swamps south of here",
					"I'm sure if you told him that I sent you he'd be willing to help",
					"My name is father Aereck by the way",
					"Be careful going through the swamps",
					"I have heard they can be quite dangerous");
				player.updateQuestStage(Quests.THE_RESTLESS_GHOST, 1);
			} else {
				npcsay(script, player, n, "Sorry I only had the one quest");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.PRIEST.id();
	}
}

package fastrsc.content.plugins.authentic.npcs.dwarvenmine;

import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class Thordur implements TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		say(script, player, n, "Hello");
		npcsay(script, player, n, "Hello adventurer",
				"What brings you to this place?");
		int opts = multi(script, player, n, "I just wanted to come by and say Hi",
				"Who are you?", "Do you like it here?");
		if (opts == 0) {
			thordurDialogue(script, player, n, WANTED_SAY_HI);
		}
		else if (opts == 1) {
			thordurDialogue(script, player, n, WHO_ARE_YOU);
		}
		else if (opts == 2) {
			thordurDialogue(script, player, n, LIKE_IT_HERE);
		}
	}

	private void thordurDialogue(Script script, Player player, Npc n, int cID) {
		switch (cID) {
		case WANTED_SAY_HI:
			npcsay(script, player, n, "Well hello there");
			break;
		case WHO_ARE_YOU:
			npcsay(script, player, n, "I am Thordur though names don't mean much");
			int opts = multi(script, player, n, "So what do you do",
					"Do you like it here?",
					"Nice to meet you");
			if (opts == 0) {
				thordurDialogue(script, player, n, WHAT_DO_YOU_DO);
			} else if (opts == 1) {
				thordurDialogue(script, player, n, LIKE_IT_HERE);
			} else if (opts == 2) {
				thordurDialogue(script, player, n, NICE_TO_MEET_YOU);
			}
			break;
		case LIKE_IT_HERE:
			npcsay(script, player, n, "Yes, its nice and quiet",
					"I get visitors once in a while",
					"this place is home to me");
			int opts1 = multi(script, player, n, "Visitors? what do you do?",
					"Nice to meet you");
			if (opts1 == 0) {
				thordurDialogue(script, player, n, WHAT_DO_YOU_DO);
			} else if (opts1 == 1) {
				thordurDialogue(script, player, n, NICE_TO_MEET_YOU);
			}
			break;
		case WHAT_DO_YOU_DO:
			npcsay(script, player, n, "I run a tourist attraction called the Black Hole");
			int opts2 = multi(script, player, n, "Oooh fancy, tell me more",
					"You mean like the prison where bad players are sent?",
					"Sounds good, how can I visit it?");
			if (opts2 == 0) {
				npcsay(script, player, n, "Well back in the day players tried",
						"to play unfairly and get advantage over other",
						"players, so moderators would trap them in the void space,",
						"often refered as the Black Hole");
				thordurDialogue(script, player, n, PRISON_BAD_PLAYERS);
			} else if (opts2 == 1) {
				thordurDialogue(script, player, n, PRISON_BAD_PLAYERS);
			} else if (opts2 == 2) {
				thordurDialogue(script, player, n, CAN_I_VISIT);
			}
			break;
		case NICE_TO_MEET_YOU:
			npcsay(script, player, n, "Nice to meet you too");
			break;
		case PRISON_BAD_PLAYERS:
			npcsay(script, player, n, "The prison used to be an old style of prisoning players",
					"who abused the rules",
					"Nowadays they use other methods",
					"My place allows players experience the void, allowing them",
					"to make it back here");
			int opts3 = multi(script, player, n, "I see, so can I visit the Black Hole",
					"I have to go");
			if (opts3 == 0) {
				thordurDialogue(script, player, n, CAN_I_VISIT);
			} else if (opts3 == 1) {
				thordurDialogue(script, player, n, HAVE_TO_GO);
			}
			break;
		case CAN_I_VISIT:
			npcsay(script, player, n, "You will need a special disk that allows you to get there",
					"and when you want to come back just spin it");
			int opts4 = multi(script, player, n, "So about this disk, can I buy it?",
					"I'll be right back");
			if (opts4 == 0) {
				thordurDialogue(script, player, n, CAN_I_BUY_IT);
			} else if (opts4 == 1) {
				thordurDialogue(script, player, n, BE_RIGHT_BACK);
			}
			break;
		case HAVE_TO_GO:
			npcsay(script, player, n, "Ok, have a nice day");
			break;
		case CAN_I_BUY_IT:
			npcsay(script, player, n, "I sell the disks for 10 coins",
					"Would you like to buy one?");
			int opts5 = multi(script, player, n, "Yes please",
					"No thankyou");
			if (opts5 == 0) {
				if (!ifheld(player, ItemId.COINS.id(), 10)) {
					say(script, player, n,
						"Oh dear I don't actually seem to have enough money");
				} else {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 10));
					give(player, ItemId.DISK_OF_RETURNING.id(), 1);
					player.message("Thordur hands you a special disk");
					delay(script, 2);
					say(script, player, n, "Thank you");
					npcsay(script, player, n, "If you ever happen to lose the disk whilst being in the Black Hole,",
							"the magical pool on the other side will allow you",
							"to safely return here");
				}
			} else if (opts5 == 1) {
				// NOTHING
			}
			break;
		case BE_RIGHT_BACK:
			npcsay(script, player, n, "Ok");
			break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.THORDUR.id();
	}

	static final int WANTED_SAY_HI = 0;
	static final int WHO_ARE_YOU = 1;
	static final int LIKE_IT_HERE = 2;
	static final int WHAT_DO_YOU_DO = 3;
	static final int NICE_TO_MEET_YOU = 4;
	static final int PRISON_BAD_PLAYERS = 5;
	static final int CAN_I_VISIT = 6;
	static final int HAVE_TO_GO = 7;
	static final int CAN_I_BUY_IT = 8;
	static final int BE_RIGHT_BACK = 9;

}

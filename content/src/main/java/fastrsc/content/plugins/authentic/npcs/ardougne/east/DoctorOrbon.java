package fastrsc.content.plugins.authentic.npcs.ardougne.east;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.RuneScript.*;
import static fastrsc.content.api.plugins.Functions.config;
import fastrsc.content.runtime.Script;

public class DoctorOrbon implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.DOCTOR_ORBON.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (npc.getID() != NpcId.DOCTOR_ORBON.id()) return;

		if (player.getQuestStage(Quests.SHEEP_HERDER) == -1) {
			npcsay(script, "well hello again",
				"i was so relieved when i heard you disposed of the plagued sheep",
				"Now the town is safe");
			if (config(script).WANT_CUSTOM_SPRITES && multi(script, "can you tell me about your cape?", "i'm happy to help") == 0) {
				hitsCape(script, player, npc);
			}
			return;
		}
		if (player.getQuestStage(Quests.SHEEP_HERDER) == 2) {
			say(script, "hello again");
			npcsay(script, "have you managed to get rid of those sheep?");
			say(script, "not yet");
			npcsay(script, "you must hurry",
				"they could have the whole town infected in days");
			if (!player.getCarriedItems().hasCatalogID(ItemId.PROTECTIVE_TROUSERS.id(), Optional.empty())
				|| !player.getCarriedItems().hasCatalogID(ItemId.PROTECTIVE_JACKET.id(), Optional.empty())) {
				npcsay(
				script, 	"I see you don't have your protective clothing with you",
					"Would you like to buy some more?",
					"Same price as before");
				int moreMenu = multi(script, false, //do not send over
					"No i don't need any more",
					"Ok i'll take it");
				if (moreMenu == 0) {
					// NOTHING
					say(script, "No I don't need any more");
				} else if (moreMenu == 1) {
					say(script, "ok i'll take it");
					if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 100)) != -1) {
						mes(script, "you give doctor orbon 100 coins");
						delay(script, 3);
						mes(script, "doctor orbon gives you a protective suit");
						delay(script, 3);
						give(script, ItemId.PROTECTIVE_TROUSERS.id(), 1);
						give(script, ItemId.PROTECTIVE_JACKET.id(), 1);
						npcsay(script, "these will keep you safe from the plague");
					} else {
						say(script, "oops, I don't have enough money");
						npcsay(script, "that's ok, but don't go near those sheep",
							"if you can find the money i'll be waiting here");
					}
				}
			}
			return;
		}
		if (player.getQuestStage(Quests.SHEEP_HERDER) == 1) {
			say(script, "hi doctor",
				"I need to aquire some protective clothing",
				"so i can recapture some escaped sheep who have the plague");
			npcsay(
			script, 	"I'm afraid i only have one suit",
				"Which i made to keep myself safe from infected patients",
				"I could sell it to you",
				"then i could make myself another",
				"hmmm..i'll need at least 100 gold coins");
			int menu = multi(script, false, //do not send over
				"Sorry doc, that's too much",
				"Ok i'll take it");
			if (menu == 0) {
				// NOTHING
				say(script, "sorry doc, that's too much");
			} else if (menu == 1) {
				say(script, "ok i'll take it");
				if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 100)) != -1) {
					mes(script, "you give doctor orbon 100 coins");
					delay(script, 3);
					mes(script, "doctor orbon gives you a protective suit");
					delay(script, 3);
					give(script, ItemId.PROTECTIVE_TROUSERS.id(), 1);
					give(script, ItemId.PROTECTIVE_JACKET.id(), 1);
					npcsay(script, "these will keep you safe from the plague");
					player.updateQuestStage(Quests.SHEEP_HERDER, 2);
				} else {
					say(script, "oops, I don't have enough money");
					npcsay(script, "that's ok, but don't go near those sheep",
						"if you can find the money i'll be waiting here");
				}
			}
			return;
		}
		say(script, "hello");
		npcsay(script, "how do you feel?", "no heavy flu or the shivers?");
		say(script, "no, i'm fine");
		npcsay(script, "how about nightmares?",
			"have you had any problems with really scary nightmares?");
		say(script, "no, not since i was young");
		npcsay(script, "good good", "have to be carefull nowadays",
			"the plague spreads faster than a common cold");

		// Set up dialog choices
		ArrayList<String> options = new ArrayList<String>();
		options.add("The plague? tell me more");
		options.add("Ok i'll be careful");
		if (config(script).WANT_CUSTOM_SPRITES) {
			options.add("can you tell me about your cape?");
		}

		int m = multi(script, false, //do not send over
			options.toArray(new String[0]));
		if (m == 0) {
			say(script, "the plague? tell me more");
			npcsay(script, "the virus came from the west and is deadly");
			say(script, "what are the symtoms?");
			npcsay(
			script, 	"watch out for abnormal nightmares and strong flu symtoms",
				"when you find a thick black liquid dripping from your nose and eyes",
				"then no one can save you");
		} else if (m == 1) {
			say(script, "ok I'll be careful");
			npcsay(script, "you do that traveller");
		} else if (config(script).WANT_CUSTOM_SPRITES && m == 2) {
			say(script, "can you tell me about your cape?");
			hitsCape(script, player, npc);
		}
	}

	private void hitsCape(Script script, final Player player, final Npc npc) {
		npcsay(script, "certainly",
			"this cape is worn by those who have reached 99 hits",
			"being a doctor, i have of course done so");
		if (player.getSkills().getMaxStat(Skill.HITS.id()) >= 99) {
			npcsay(script, "it looks like you have also achieved 99 hits",
				"are you a doctor too? which medical school did you go to?");
			say(script, "i didn't go to medical school",
				"i got 99 hits by killing things");
			npcsay(script, "oh...",
				"i see...",
				"well, however you met the requirements is of no concern to me",
				"would you like to buy a hits cape for 99,000 coins?");
			if (multi(script, "yes please", "no thankyou") == 0) {
				if (ifheld(script, ItemId.COINS.id(), 99000)) {
					remove(script, ItemId.COINS.id(), 99000);
					mes(script, "You hand your coins to Doctor Orbon");
					delay(script, 3);
					mes(script, "He hands you a Hits cape");
					give(script, ItemId.HITS_CAPE.id(), 1);
					delay(script, 3);
					npcsay(script, "this cape will help you take more nourishment from the food you eat");
					say(script, "great! this will help me kill things better!");
					mes(script, "Doctor Orburn looks distressed");
				} else {
					say(script, "oh wait",
						"i don't have enough coins on me");
					npcsay(script, "that's ok, i'll be here",
					"have fun killing things");
				}
			} else {
				npcsay(script, "alright well, if you change your mind i'll be here",
					"have fun killing things");
			}
		} else {
			npcsay(script, "maybe one day you will be able to wear such a cape");
		}
	}
}

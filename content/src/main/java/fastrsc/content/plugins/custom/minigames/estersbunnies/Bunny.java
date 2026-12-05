package fastrsc.content.plugins.custom.minigames.estersbunnies;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;
import java.util.HashMap;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class Bunny implements TalkNpcTrigger {

	HashMap<BunnyEnum, Integer> bunnyMap = new HashMap<BunnyEnum, Integer>(){{
		put(BunnyEnum.MUSA_POINT, ItemId.RABBITS_FOOT_ONE.id());
		put(BunnyEnum.LUMBRIDGE, ItemId.RABBITS_FOOT_TWO.id());
		put(BunnyEnum.AL_KHARID, ItemId.RABBITS_FOOT_THREE.id());
		put(BunnyEnum.DRAYNOR_MANOR, ItemId.RABBITS_FOOT_FOUR.id());
		put(BunnyEnum.ICE_MOUNTAIN, ItemId.RABBITS_FOOT_FIVE.id());
	}};

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc npc) {
		if (blockTalkNpc(player, npc)) {
			nodefault(script);

			npcsay(script, "Hello there human");

			if (!Functions.config(script).ESTERS_BUNNIES_EVENT) {
				eventOver(script);
				return;
			}

			// Just return if the quest is over
			if (player.getCache().getInt("esters_bunnies") == -1) return;

			// Figure out which bunny we're talking to.
			final BunnyEnum bunny = getWhichBunny(npc);

			ArrayList<String> options = new ArrayList<String>();

			final String youCanTalk = "You can talk?";
			final String whyDidYouRun = "Why did you run away?";
			final String whyDidYouLeaveRiddles = "Why did you leave riddles that lead to your location?";
			final String iNeedFoot = "I need one of your feet, please";
			final String comeWithMe = "You need to come with me back to Ester";

			options.add(youCanTalk);
			options.add(whyDidYouRun);
			options.add(whyDidYouLeaveRiddles);
			// TODO Fix this condition for next year. Bunnies should not give the comeWithMe option if the player already has the foot.
			if (player.getCache().getInt("esters_bunnies") > 1
				&& !ifheld(script, bunnyMap.get(bunny), 1)) {
				options.add(iNeedFoot);
			} else {
				options.add(comeWithMe);
			}

			final int option = multi(script, options.toArray(new String[0]));
			if (option == -1) return;

			if (youCanTalk.equals(options.get(option))) {
				npcsay(script, "Yes of course I can",
					"Didn't Ester tell you we were magical bunnies?",
					"Actually, it would be just like her to forget something like that");
			} else if (whyDidYouRun.equals(options.get(option))) {
				npcsay(script, "Since you're here, I assume that you talked to Ester",
					"She doesn't really provide stimulating conversation",
					"So I came out here to contemplate the universe");
			} else if (whyDidYouLeaveRiddles.equals(options.get(option))) {
				npcsay(script, "We knew that Ester wouldn't be able to solve them",
					"And her husband hasn't been out of the house in years",
					"We figured that anyone who could solve the riddles",
					"Would actually be worth talking to");
			} else if (iNeedFoot.equals(options.get(option))) {
				npcsay(script, "Sure, here you go");
				giveFoot(script, player, bunny);
				say(script, "Thank you");
			} else if (comeWithMe.equals(options.get(option))) {
				npcsay(script, "No, I will not come back with you",
					"I like it too much here.");
				final int choice = multi(
				script, 	"I'm bringing your foot back to Ester one way or another",
					"She needs your lucky foot for her enchantment",
					"Please?");
				if (choice == 0 || choice == 1) {
					npcsay(script, "Oh wait",
						"All you need is my foot?",
						"Here, take it");
					giveFoot(script, player, bunny);
					say(script, "Are you okay!?");
					npcsay(script, "Sure, I'm magic",
						"Didn't hurt at all!",
						"I would still ask that you please try not to lose it");
					say(script, "If you say so...", "Thanks");
				} else if (choice == 2) {
					npcsay(script, "No thankyou");
				}
			}
		}
	}

	void giveFoot(Script script, final Player player, final BunnyEnum bunny) {
		mes(script, "The bunny grabs its foot...");
		delay(script, 3);
		mes(script, "And pulls it right off its body!");
		delay(script, 3);

		give(script, bunnyMap.get(bunny), 1);
		// Change the quest stage if the player has all the feet
		if (ifheld(script, ItemId.RABBITS_FOOT_ONE.id(), 1)
			&& ifheld(script, ItemId.RABBITS_FOOT_TWO.id(), 1)
			&& ifheld(script, ItemId.RABBITS_FOOT_THREE.id(), 1)
			&& ifheld(script, ItemId.RABBITS_FOOT_FOUR.id(), 1)
			&& ifheld(script, ItemId.RABBITS_FOOT_FIVE.id(), 1)) {

			player.getCache().set("esters_bunnies", 3);
		} else {
			// Change the stage to 2 so that we know we at least got 1 foot
			player.getCache().set("esters_bunnies", 2);
		}

		mes(script, "The bunny hands you its foot");
		delay(script, 3);
	}

	BunnyEnum getWhichBunny(final Npc npc) {
		if (npc.getX() >= 278 && npc.getX() <= 298
			&& npc.getY() >= 688 && npc.getY() <= 708) {
			return BunnyEnum.MUSA_POINT;
		}

		if (npc.getX() >= 149 && npc.getX() <= 169
			&& npc.getY() >= 647 && npc.getY() <= 667) {
			return BunnyEnum.LUMBRIDGE;
		}

		if (npc.getX() >= 59 && npc.getX() <= 79
			&& npc.getY() >= 611 && npc.getY() <= 631) {
			return BunnyEnum.AL_KHARID;
		}

		if (npc.getX() >= 222 && npc.getX() <= 231
			&& npc.getY() >= 535 && npc.getY() <= 546) {
			return BunnyEnum.DRAYNOR_MANOR;
		}

		if (npc.getX() >= 282 && npc.getX() <= 302
			&& npc.getY() >= 462 && npc.getY() <= 482) {
			return BunnyEnum.ICE_MOUNTAIN;
		}
		return null;
	}

	public void eventOver(Script script) {
		say(script, "Hello", "Why have you come back to Ester's house?");
		npcsay(script, "We have finished contemplating the universe",
			"We decided to come back so that we can be together",
			"Now we can discuss the multiverse");
		if (multi(script, "What are the answers to the universe then?", "Sounds interesting, have fun") == 0) {
			npcsay(script, "the answer to life the universe and everything",
				"Is forty...");
			delay(script, 3);
			npcsay(script, "seven");
			delay(script, 3);
			say(script, "What?");
			mes(script, "The bunny will say no more");
		}
	}

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return npc.getID() == NpcId.BUNNY.id()
			&& player.getCache().hasKey("esters_bunnies");
	}

	private enum BunnyEnum {
		MUSA_POINT,
		LUMBRIDGE,
		AL_KHARID,
		DRAYNOR_MANOR,
		ICE_MOUNTAIN
	}
}

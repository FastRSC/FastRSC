package fastrsc.content.plugins.authentic.npcs.grandtree;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Gnomes implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return inArray(n.getID(), NpcId.GNOME_LOCAL_RED.id(), NpcId.GNOME_LOCAL_PURPLE.id(), NpcId.GNOME_CHILD_GREEN_PURPLE.id(),
				NpcId.GNOME_CHILD_PURPLE_PINK.id(), NpcId.GNOME_CHILD_PINK_GREEN.id(), NpcId.GNOME_CHILD_CREAM_PURPLE.id());
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.GNOME_LOCAL_RED.id()) {
			say(script, player, n, "hello");
			int chatRandom = DataConversions.getRandom(script).nextInt(4);
			switch (chatRandom) {
				case 0:
					npcsay(script, player, n, "can't stop sorry, busy, busy, busy");
					player.message("the gnome is too busy to talk");
					break;
				case 1:
					npcsay(script, player, n, "hello traveller",
						"are you enjoying your stay?");
					say(script, player, n, "it's a nice place");
					npcsay(script, player, n, "yes, we try to keep it that way");
					break;
				case 2:
					npcsay(script, player, n, "i don't think i can take much more");
					say(script, player, n, "what's wrong?");
					npcsay(script, player, n, "it's just the wife, she won't stop moaning");
					say(script, player, n, "maybe you should give her less to moan about");
					npcsay(script, player, n, "she'll always find something");
					break;
				case 3:
					npcsay(script, player, n, "how's life treating you");
					say(script, player, n, "not bad, not bad at all");
					npcsay(script, player, n, "it's good to see a human with a positive attitude");
					break;
			}
		}
		else if (n.getID() == NpcId.GNOME_LOCAL_PURPLE.id()) {
			say(script, player, n, "hello");
			int chatRandom = DataConversions.getRandom(script).nextInt(5);
			switch (chatRandom) {
				case 0:
					npcsay(script, player, n, "hello traveller",
						"are you eating properly?, you look tired");
					say(script, player, n, "i think so");
					npcsay(script, player, n, "here get this worm down you",
						"it'll do you the world of good");
					player.message("the gnome gives you a worm");
					give(player, ItemId.KING_WORM.id(), 1);
					say(script, player, n, "thanks!");
					break;
				case 1:
					say(script, player, n, "how are you?");
					npcsay(script, player, n, "not bad, a little worn out");
					say(script, player, n, "maybe you should have a lie down");
					npcsay(script, player, n, "with three kids to feed i've no time for naps");
					say(script, player, n, "sounds like hard work");
					npcsay(script, player, n, "it is but they're worth it");
					break;
				case 2:
					npcsay(script, player, n, "Some people grumble because roses have thorns",
						"I'm thankful that thorns have roses");
					say(script, player, n, "good attitude");
					break;
				// case 3 nothing but hello.
				case 4:
					npcsay(script, player, n, "well good day to you kind sir",
						"are you new to these parts?");
					say(script, player, n, "kind of");
					npcsay(script, player, n, "well if your looking for a good night out",
						"blurberrys cocktail bar's great");
					break;
			}
		}
		else if (n.getID() == NpcId.GNOME_CHILD_GREEN_PURPLE.id() || n.getID() == NpcId.GNOME_CHILD_CREAM_PURPLE.id()) {
			say(script, player, n, "hi there");
			int chatRandom = DataConversions.getRandom(script).nextInt(6);
			switch (chatRandom) {
				case 0:
					npcsay(script, player, n, "hello, why aren't you green?");
					say(script, player, n, "i don't know");
					npcsay(script, player, n, "maybe you should eat more vegtables");
					break;
				case 1:
					npcsay(script, player, n, "she loves me");
					say(script, player, n, "really");
					npcsay(script, player, n, "she does i tell you",
						"she really loves me");
					break;
				// case 2 nothing by hi there.
				case 3:
					player.message("the gnome appears to be singing");
					npcsay(script, player, n, "oh baby, oh my sweet");
					say(script, player, n, "are you talking to me?");
					npcsay(script, player, n, "no, i'm just singing",
						"i'm gonna sweep you of your feet");
					break;
				case 4:
					npcsay(script, player, n, "hello, would you like a worm?");
					say(script, player, n, "erm ok");
					player.message("the gnome gives you a worm");
					give(player, ItemId.KING_WORM.id(), 1);
					say(script, player, n, "thanks");
					npcsay(script, player, n, "in the gnome village those who are needy..",
						"recieve what they need, and those who are able..",
						"... give what they can");
					break;
				case 5:
					npcsay(script, player, n, "low");
					say(script, player, n, "what?");
					npcsay(script, player, n, "when?");
					say(script, player, n, "cheeky");
					npcsay(script, player, n, "hee hee");
					break;
			}
		}
		else if (n.getID() == NpcId.GNOME_CHILD_PURPLE_PINK.id()) {
			say(script, player, n, "hello little man");
			int chatRandom = DataConversions.getRandom(script).nextInt(9);
			switch (chatRandom) {
				case 0:
					say(script, player, n, "how are you");
					npcsay(script, player, n, "a warning traveller, the new world..",
						"..will rise from the underground");
					say(script, player, n, "what do you mean underground?");
					npcsay(script, player, n, "just a warning");
					break;
				case 1:
					npcsay(script, player, n, "a little inaccuracy sometimes...",
						"..saves tons of explanation");
					say(script, player, n, "true");
					break;
				case 2:
					say(script, player, n, "you look happy");
					npcsay(script, player, n, "i'm always at peace with myself");
					say(script, player, n, "how do you manage that?");
					npcsay(script, player, n, "i know, therefore i am");
					break;
				case 3:
					npcsay(script, player, n, "hello, would you like a worm?");
					say(script, player, n, "erm ok");
					player.message("the gnome gives you a worm");
					give(player, ItemId.KING_WORM.id(), 1);
					say(script, player, n, "thanks");
					npcsay(script, player, n, "in the gnome village those who are needy..",
						"recieve what they need, and those who are able..",
						"... give what they can");
					break;
				case 4:
					npcsay(script, player, n, "some advice traveller",
						"we can walk, run, row or fly",
						"but never lose sight of the reason for the journey",
						"or miss the chance to see a rainbow on the way");
					say(script, player, n, "i like that");
					break;
				case 5:
					npcsay(script, player, n, "my mum says...",
						"A friendly look, a kindly smile",
						"one good act, and life's worthwhile!");
					say(script, player, n, "sweet");
					break;
				case 6:
					npcsay(script, player, n, "hello");
					say(script, player, n, "are you alright?");
					npcsay(script, player, n, "i just want something to happen");
					say(script, player, n, "what?");
					npcsay(script, player, n, "something, anything i don't know what");
					break;
				// case 7 hello little man
				case 8:
					mes(script, "the gnome is preying");
					delay(script, 3);
					npcsay(script, player, n, "guthix's angels fly so high as to be beyond our sight",
						"but they are always looking down upon us");
					say(script, player, n, "maybe");
					break;
			}
		}
		else if (n.getID() == NpcId.GNOME_CHILD_PINK_GREEN.id()) {
			say(script, player, n, "hello");
			int chatRandom = DataConversions.getRandom(script).nextInt(9);
			switch (chatRandom) {
				case 0:
					npcsay(script, player, n, "To be or not to be");
					say(script, player, n, "Hey I know that. Where's it from?");
					npcsay(script, player, n, "Existentialism for insects");
					break;
				case 1:
					npcsay(script, player, n, "The human mind is a tremendous thing");
					break;
				case 2:
					npcsay(script, player, n, "i have a riddle for you");
					say(script, player, n, "ok");
					npcsay(script, player, n, "I am the beginning of eternity and the end of time and space...",
						"I am the beginning of every end and the end of every place. What am i?");
					say(script, player, n, "?",
						"erm..not sure...annoying");
					npcsay(script, player, n, "i'm E, hee hee, do you get it");
					break;
				case 3:
					npcsay(script, player, n, "hardy ha ha",
						"hee hee hee");
					say(script, player, n, "are you ok?");
					npcsay(script, player, n, "i'm a little tree gnome",
						"that is me");
					say(script, player, n, "i've heard better");
					break;
				case 4:
					say(script, player, n, "hello there");
					npcsay(script, player, n, "bla bla bla");
					say(script, player, n, "what?");
					npcsay(script, player, n, "bla bla bla");
					player.message("rude little gnome");
					break;
				case 5:
					npcsay(script, player, n, "Nice weather we're having today",
						"But then it doesn't tend to rain much round here");
					break;
				// case 6 hello
				case 7:
					npcsay(script, player, n, "i have a riddle for you");
					say(script, player, n, "ok");
					npcsay(script, player, n, "A tree which is planted on Monday and doubles in size each day...",
						"...is fully grown on the following sunday",
						"On what day is it half grown?");
					say(script, player, n, "Erm..i'm not sure");
					npcsay(script, player, n, "saturday",
						"you big folk really aren't the quickest");
					break;
				case 8:
					npcsay(script, player, n, "I worship Guthix, the god of balance",
						"He really does have exceptional co-ordination");
					break;
			}
		}
	}
}

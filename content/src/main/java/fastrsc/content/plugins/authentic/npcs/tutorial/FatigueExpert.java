package fastrsc.content.plugins.authentic.npcs.tutorial;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class FatigueExpert implements TalkNpcTrigger {
	/**
	 * Tutorial island fatigue expert
	 */
	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if(player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") <= 85) {
			if (config(script).WANT_FATIGUE) {
				say(script, player, n, "Hi I'm feeling a little tired after all this learning");
				npcsay(script, player, n, "Yes when you use your skills you will slowly get fatigued",
					"If you look on your stats menu you will see a fatigue stat",
					"When your fatigue reaches 100 percent then you will be very tired",
					"You won't be able to concentrate enough to gain experience in your skills",
					"To reduce your fatigue you will need to go to sleep",
					"Click on the bed to go sleep",
					"Then follow the instructions to wake up",
					"When you have done that talk to me again");
			} else {
				mes(script, n, "You look at the Fatigue expert but he says nothing");
				delay(script, 3);
				say(script, player, n, "Hi");
				npcsay(script, player, n, "Hi");
				say(script, player, n, "...so what is fatigue?");
				npcsay(script, player, n, "I don't know");
				say(script, player, n, "But aren't you the fatigue expert?");
				npcsay(script, player, n, "I guess I am");
				say(script, player, n, "Then tell me about it!");
				npcsay(script, player, n, "I don't know what that is!",
					"Oh I know",
					"I'll tell you about sleeping instead",
					"If for some reason you ever find yourself not wanting to gain experience...",
					"...you can simply sleep in a bed to stop all experience gain",
					"You can check your skills menu to see if your experience gain is currently on or off",
					"Try toggling your experience gain off by sleeping in this bed");
			}
			player.getCache().set("tutorial", 85);
		} else if(player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 86) {
			if (config(script).WANT_FATIGUE) {
				npcsay(script, player, n, "How are you feeling now?");
				say(script, player, n, "I feel much better rested now");
				npcsay(script, player, n, "Tell you what, I'll give you this useful sleeping bag",
					"So you can rest anywhere");
				give(player, ItemId.SLEEPING_BAG.id(), 1);
				player.message("The expert hands you a sleeping bag");
				npcsay(script, player, n, "This saves you the trouble of finding a bed",
					"but you will need to sleep longer to restore your fatigue fully",
					"You can now go through the next door\"");
			} else {
				npcsay(script, player, n, "What did I tell you?",
					"Do you notice that your experience gain is now showing as disabled in the skill menu?",
					"Pretty nifty, right?",
					"Tell you what, I'll give you this useful sleeping bag",
					"So you can rest anywhere");
				give(player, ItemId.SLEEPING_BAG.id(), 1);
				mes(script, n, "The expert hands you a sleeping bag");
				delay(script, 3);
				npcsay(script, player, n, "This saves you the trouble of finding a bed",
					"You can now go through the next door\"",
					"But remember!",
					"Your experience gain is probably still off",
					"You might want to sleep again to turn it back on!");
			}
			player.getCache().set("tutorial", 90);
		} else {
			if (config(script).WANT_FATIGUE) {
				npcsay(script, player, n, "When you use your skills you will slowly get fatigued",
					"If you look on your stats menu you will see a fatigue stat",
					"When your fatigue reaches 100 percent then you will be very tired",
					"You won't be able to concentrate enough to gain experience in your skills",
					"To reduce your fatigue you can either eat some food or go to sleep",
					"Click on a bed  or sleeping bag to go sleep",
					"Then follow the instructions to wake up",
					"You can now go through the next door\"");
			} else {
				npcsay(script, player, n, "If for some reason you ever find yourself not wanting to gain experience...",
					"...you can simply sleep in a bed or sleeping bag to stop all experience gain",
					"When you want to turn your experience gain back on, just sleep again",
					"You can check your skills menu to see if your experience gain is currently on or off",
					"You can now go through the next door\"");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.FATIGUE_EXPERT.id();
	}

}

package fastrsc.content.plugins.authentic.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Man implements TalkNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		// Dialogue same between all Man, Farmer, Thief, Rogue, Alkharid Warrior
		return inArray(n.getID(), NpcId.MAN.id(), NpcId.MAN_ALKHARID.id(), NpcId.MAN_ARDOUGNE.id(),
			NpcId.FARMER.id(), NpcId.FARMER_ARDOUGNE.id(),
			NpcId.THIEF.id(), NpcId.THIEF_BLANKET.id(), NpcId.HEAD_THIEF.id(),
			NpcId.ROGUE.id(), NpcId.ALKHARID_WARRIOR.id());
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		int selected = DataConversions.getRandom(script).nextInt(20);
		boolean autoChoose = DataConversions.getRandom(script).nextBoolean();
		String[] menuOptions;

		say(script, player, n, "Hello", "How's it going?");

		if (selected == 0)
			npcsay(script, player, n, "Get out of my way", "I'm in a hurry");
		else if (selected == 1)
			player.message("The man ignores you");
		else if (selected == 2)
			npcsay(script, player, n, "Not too bad");
		else if (selected == 3)
			npcsay(script, player, n, "Very well, thank you");
		else if (selected == 4) {
			npcsay(script, player, n, "Have this flier");
			give(player, ItemId.FLIER.id(), 1);
		} else if (selected == 5)
			npcsay(script, player, n, "I'm a little worried",
				"I've heard there's lots of people going about,",
				"killing citizens at random");
		else if (selected == 6) {
			npcsay(script, player, n, "I'm fine", "How are you?");
			say(script, player, n, "Very well, thank you");
		} else if (selected == 7)
			npcsay(script, player, n, "Hello");
		else if (selected == 8) {
			npcsay(script, player, n, "Who are you?");
			say(script, player, n, "I am a bold adventurer");
			npcsay(script, player, n, "A very noble profession");
		} else if (selected == 9) {
			npcsay(script, player, n, "Not too bad",
				"I'm a little worried about the increase in Goblins these days");
			say(script, player, n, "Don't worry. I'll kill them");
		} else if (selected == 10)
			npcsay(script, player, n, "Hello", "Nice weather we've been having");
		else if (selected == 11)
			npcsay(script, player, n, "No, I don't want to buy anything");
		else if (selected == 12) {
			npcsay(script, player, n, "Do I know you?");
			say(script, player, n,
				"No, I was just wondering if you had anything interesting to say");
		} else if (selected == 13) {
			npcsay(script, player, n, "How can I help you?");
			menuOptions = new String[]{"Do you wish to trade?",
				"I'm in search of a quest",
				"I'm in search of enemies to kill"};
			int option;
			if (autoChoose) {
				option = DataConversions.getRandom(script).nextInt(menuOptions.length);
			} else {
				option = multi(script, player, n, false, menuOptions);
			}
			if (option == 0) {
				say(script, player, n, "Do you wish to trade?");
				npcsay(script, player, n, "No, I have nothing I wish to get rid of",
					"If you want to do some trading,",
					"there are plenty of shops and market stalls around though");
			}
			else if (option == 1) {
				say(script, player, n, "I'm in search of a quest");
				npcsay(script, player, n, "I'm sorry I can't help you there");
			}
			else if (option == 2) {
				say(script, player, n, "I'm in search of enemies to kill");
				npcsay(script, player, n,
					"I've heard there are many fearsome creatures under the ground");
			}
		} else if (selected == 14) {
			npcsay(script, player, n, "Are you asking for a fight?");
			n.startCombat(player);
		} else if (selected == 15)
			npcsay(script, player, n, "That is classified information");
		else if (selected == 16)
			npcsay(script, player, n, "No, I don't have any spare change");
		else if (selected == 17)
			npcsay(script, player, n, "None of your business");
		else if (selected == 18)
			npcsay(script, player, n, "I think we need a new king",
				"The one we've got isn't very good");
		else if (selected == 19)
			npcsay(script, player, n, "Yo wassup!");
	}
}

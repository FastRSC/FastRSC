package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.validatebankpin;
import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class WoodcuttingGuild implements TalkNpcTrigger {
	public static void frontGate(Script script, Player player) {
		if (ifnearvisnpc(script, NpcId.FORESTER_WOODCUTTING_GUILD.id())) {
			foresterDialogue(script, player);
		} else {
			mes(script, "The gate is locked");
			delay(script, 3);
			mes(script, "The forester should be able to help you get in");
		}
	}

	private static void foresterDialogue(Script script, Player player) {
		npcsay(script, "You need to pay a toll of 1000 gold before you can go in there");
		int option = multi(script, "Who does the money go to?",
			"Alright here you go",
			"No way");
		if (option == 0) {
			npcsay(script, "This land is owned by Mr. McGrubor",
				"The money goes to him for its upkeep");
		} else if (option == 1) {
			if (ifheld(script, ItemId.COINS.id(), 1000)) {
				mes(script, "You hand the gold to the forester");
				Item itemToRemove = new Item(ItemId.COINS.id(), 1000);
				if (player.getCarriedItems().remove(itemToRemove) == -1) return;
				delay(script, 3);
				if (player.getSkills().getLevel(Skill.WOODCUTTING.id()) >= 55) {
					mes(script, "The gate swings open and you walk through");
					player.teleport(560, 472);
				} else {
					mes(script, "The forester puts out his hand to stop you");
					delay(script, 3);
					npcsay(script, "Hold on a minute",
						"You aren't skilled enough to go in there");
					say(script, "Well what about my gold?");
					npcsay(script, "Consider it a donation");
					mes(script, "You need to have a woodcutting level of 55 to enter");
				}
			} else {
				say(script, "Oh dear I don't seem to have enough money");
				npcsay(script, "Well then you aren't going in");
			}
		}
	}

	private static void openBank(Script script, Player player) {
		if(validatebankpin(script, player, null)) {
			player.setAccessingBank(true);
			ActionSender.showBank(player);
		}
	}

	private static boolean takeFromBank(Player player) {
		if (player.getBank().countId(ItemId.COINS.id()) >= 1000) {
			var _ = player.getBank().remove(ItemId.COINS.id(), 1000, false);
			return true;
		}
		return false;
	}

	public static void mcGruborDialogue(Script script, Player player) {
		if (player.getAttribute("mcgrubor_bank", false)) {
			if (takeFromBank(player)) {
				mes(script, "You open the bank chest and Mr. McGrubor takes his fee");
				delay(script, 3);
				openBank(script, player);
			} else {
				mes(script, "You don't have enough coins in your bank!");
				player.setAttribute("mcgrubor_bank", false);
			}
			return;
		}

		npcsay(script, "If you want to use my chest it'll cost you",
			"I've gotta pay my workers to take the stuff over to the bank",
			"Plus a small convenience fee on top of course");
		int option = multi(script, false,
			"Use bank chest - 1000 gold",
			"No thanks!",
			"Take fee from bank until logout");
		if (option == 0) {
			say(script, "Alright");
			if (ifheld(script, ItemId.COINS.id(), 1000)) {
				mes(script, "You hand McGrubor the coins");
				Item itemToRemove = new Item(ItemId.COINS.id(), 1000);
				if (player.getCarriedItems().remove(itemToRemove) == -1) return;
				delay(script, 3);
				mes(script, "You open the bank chest");
				delay(script, 3);
				openBank(script, player);
			} else {
				npcsay(script, "Looks like you don't have enough coins with you",
					"Best start walking to the bank then");
			}
		} else if (option == 1) {
			say(script, "No thanks!");
		}else if (option == 2) {
			say(script, "I'm going to be here for a while",
				"You can just take the fee from my bank");
			if (takeFromBank(player)) {
				player.setAttribute("mcgrubor_bank", true);
				mes(script, "You open the bank chest and Mr. McGrubor takes his fee");
				delay(script, 3);
				openBank(script, player);
			} else {
				npcsay(script, "What are you talking about?",
					"You don't have enough gold in your bank");
			}
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (npc.getID() == NpcId.FORESTER_WOODCUTTING_GUILD.id()) {
			int option = multi(script, "Can I go in?",
				"What is this place?");
			if (option == 0) {
				foresterDialogue(script, player);
			} else if (option == 1) {
				npcsay(script, "This is McGrubor's wood",
					"For a small fee you can go in and cut the trees");
			}
		} else if (npc.getID() == NpcId.MCGRUBOR.id()) {
			int option = multi(script, "Can I use your bank chest?",
				"Your guard dogs keep attacking me");
			if (option == 0) {
				mcGruborDialogue(script, player);
			} else if (option == 1) {
				npcsay(script, "They're just doing what I trained them to do",
					"A dog isn't gonna know if you paid to be in here or not",
					"If you don't like it you can leave");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.FORESTER_WOODCUTTING_GUILD.id()
			|| npc.getID() == NpcId.MCGRUBOR.id();
	}
}

package fastrsc.content.plugins.authentic.npcs.tutorial;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class MiningInstructor implements TalkNpcTrigger {
	/**
	 * Tutorial island mining instructor
	 */

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 45) {
			say(script, player, n, "Good day to you");
			npcsay(script, player, n, "hello I'm a veteran miner!",
				"I'm here to show you how to mine",
				"If you want to quickly find out what is in a rock you can prospect it",
				"right click on this rock here",
				"And select prospect");
			player.getCache().set("tutorial", 49);
		} else if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 49) {
			say(script, player, n, "Hello again");
			npcsay(script, player, n, "You haven't prospected that rock yet",
				"Right click on it and select prospect");
		} else if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 50) {
			say(script, player, n, "There's tin ore in that rock");
			npcsay(script, player, n, "Yes, thats what's in there",
				"Ok you need to get that tin out of the rock",
				"First of all you need a pick",
				"And here we have a pick");
			mes(script, "The instructor somehow produces a large pickaxe from inside his jacket");
			delay(script, 3);
			mes(script, "The instructor gives you the pickaxe");
			delay(script, 3);
			give(player, ItemId.BRONZE_PICKAXE.id(), 1); // Add a bronze pickaxe to the players inventory
			npcsay(script, player, n, "Now hit those rocks");
			player.getCache().set("tutorial", 51);
		} else if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 51) {
			if (!player.getCarriedItems().hasCatalogID(ItemId.BRONZE_PICKAXE.id(), Optional.of(false))) {
				say(script, player, n, "I have lost my pickaxe");
				mes(script, "The instructor somehow produces a large pickaxe from inside his jacket");
				delay(script, 3);
				mes(script, "The instructor gives you the pickaxe");
				delay(script, 3);
				give(player, ItemId.BRONZE_PICKAXE.id(), 1); // Add a bronze pickaxe to the players inventory
			}
			npcsay(script, player, n, "to mine a rock just left click on it",
					"If you have a pickaxe in your inventory you might get some ore");
		} else if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") >= 52) {
			if (player.getCache().getInt("tutorial") == 52)
				npcsay(script, player, n, "very good");
			npcsay(script, player, n, "If at a later date you find a rock with copper ore",
					"You can take the copper ore and tin ore to a furnace",
					"use them on the furnace to make bronze bars",
					"which you can then either sell",
					"or use on anvils with a hammer",
					"To make weapons",
					"as your mining and smithing levels grow",
					"you will be able to mine various exciting new metals",
					"now go through the next door to speak to the bankers");
			if (player.getCache().getInt("tutorial") == 52)
				player.getCache().set("tutorial", 55);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.MINING_INSTRUCTOR.id();
	}

}

package fastrsc.content.plugins.authentic.npcs.portsarim;

import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class PortSarimSailor implements OpLocTrigger,
	TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "Do you want to go on a trip to Karamja?",
			"The trip will cost you 30 gold");
		String[] menu = new String[]{
			"I'd rather go to Crandor Isle",
			"Yes please", "No thankyou"
		};
		if (player.getQuestStage(Quests.DRAGON_SLAYER) == -1 || player.getCache().hasKey("ned_hired")) {
			menu = new String[]{ // Crandor option is not needed.
				"Yes please", "No thankyou"
			};
			int choice = multi(script, player, n, menu);
			if (choice >= 0) {
				travel(script, player, n, choice + 1);
			}
		} else {
			int choice = multi(script, player, n, menu);
			travel(script, player, n, choice);
		}
	}

	public void travel(Script script, final Player player, final Npc n, int option) {
		if (option == 0) {
			npcsay(script, player, n, "No I need to stay alive",
				"I have a wife and family to support");
		} else if (option == 1) {
			if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 30)) > -1) {
				mes(script, "You pay 30 gold");
				delay(script, 3);
				mes(script, "You board the ship");
				delay(script, 3);
				player.teleport(324, 713, false);
				delay(script, 2);
				mes(script, "The ship arrives at Karamja");
				delay(script, 3);
			} else {
				say(script, player, n, "Oh dear I don't seem to have enough money");
			}
		}
	}


	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.CAPTAIN_TOBIAS.id() || n.getID() == NpcId.SEAMAN_THRESNOR.id() || n.getID() == NpcId.SEAMAN_LORRIS.id();
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject arg0, String arg1) {
		Npc sailor = ifnearvisnpc(script, player, NpcId.CAPTAIN_TOBIAS.id(), 5);
		if (sailor != null) {
			sailor.initializeTalkScript(player);
		} else {
			player.message("I need to speak to the captain before boarding the ship.");
		}

	}

	@Override
	public boolean blockOpLoc(Player arg2, GameObject arg0, String arg1) {
		return (arg0.getID() == 155 && arg0.getLocation().equals(Point.location(265, 645)))
			|| (arg0.getID() == 156 && arg0.getLocation().equals(Point.location(265, 650)))
			|| (arg0.getID() == 157 && arg0.getLocation().equals(Point.location(265, 652)));
	}
}


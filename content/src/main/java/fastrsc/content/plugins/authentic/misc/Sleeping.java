package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.plugins.custom.minigames.micetomeetyou.Death;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.runtime.Script;

public class Sleeping implements OpLocTrigger, OpInvTrigger {

	@Override
	public void onOpLoc(Script script, Player owner, final GameObject object, String command) {
		// special bed that can teleport you; TODO: should use unique object ID
		if (owner.getConfig().DEATH_ISLAND && !owner.getConfig().MICE_TO_MEET_YOU_EVENT && object.getX() == 116 && object.getY() == 534) {
			if (Death.bedTeleport(script, owner)) {
				return;
			}
		}

		// regular beds
		if ((command.equalsIgnoreCase("rest") || command.equalsIgnoreCase("sleep")) || command.equalsIgnoreCase("lie in")) {
			ActionSender.sendEnterSleep(owner);
			if (object.getID() == 1035 || object.getID() == 1162) // Crude Bed is like Sleeping Bag.
				owner.startSleepEvent(false);
			else
				owner.startSleepEvent(true);
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return command.equals("rest") || command.equals("sleep") || command.equals("lie in");
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		// note that entering the sleeping bag doesn't require you to already not be sleeping nor does it interrupt walking
		if (item.getCatalogId() == ItemId.SLEEPING_BAG.id()) {
			ActionSender.sendEnterSleep(player);
			player.startSleepEvent(false);
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.SLEEPING_BAG.id();
	}
}

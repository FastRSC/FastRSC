package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class Pick implements OpLocTrigger {

	@Override
	public boolean blockOpLoc(final Player player, final GameObject obj,
							  final String command) {
		return command.equals("pick")
			|| /* Flax */obj.getID() == 313;
	}


	@Override
	public void onOpLoc(Script script, final Player player, final GameObject object, final String command) {
		switch (object.getID()) {
			case 72: // Wheat
				handleCropPickup(script, player, ItemId.GRAIN.id(), "You get some grain");
				break;
			case 191: // Potatos
				handleCropPickup(script, player, ItemId.POTATO.id(), "You pick a potato");
				break;
			case 313: // Flax
				handleCropPickup(script, player, ItemId.FLAX.id(), "You uproot a flax plant");
				break;
			default:
				player.message("Nothing interesting happens");
				break;
		}
	}

	private void handleCropPickup(Script script, final Player player, int objId, String pickMessage) {
		int repeat = 1;
		if (config(script).BATCH_PROGRESSION) {
			repeat = player.getCarriedItems().getInventory().getFreeSlots();
		}

		startbatch(script, repeat);
		batchCropPickup(script, player, objId, pickMessage);
	}

	private void batchCropPickup(Script script, Player player, int objId, String pickMessage) {
		player.playerServerMessage(MessageType.QUEST, pickMessage);
		give(player, objId, 1);
		player.playSound("potato");

		if (player.getCarriedItems().getInventory().full()) return;

		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			delay(script);
			batchCropPickup(script, player, objId, pickMessage);
		}
	}
}

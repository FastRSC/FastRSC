package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.event.SingleEvent;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.Functions;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.util.rsc.Formulae;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class FiremakingCape implements OpInvTrigger {
	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() != ItemId.FIREMAKING_CAPE.id() || !command.equalsIgnoreCase("Combust")) return;

		if (player.getViewArea().getGameObject(player.getLocation()) != null) {
			player.playerServerMessage(MessageType.QUEST, "You can't light a fire here");
			return;
		}

		if (Formulae.getHeight(player.getLocation()) == 3) {
			mes(script, "Without direct sunlight, your cape is unable to harness enough energy to start a fire");
			return;
		}

		Functions.thinkbubble(script, item);

		// Light fire
		mes(script, "You concentrate the power of the sun to create a fire");

		// Remove logs and add fire scenery.
		final int duration = (int) Functions.config(script).scaledGameMs(90000);
		final GameObject fire = new GameObject(player.getWorld(), player.getLocation(), 97, 0, 0);
		player.getWorld().registerGameObject(fire);
		player.getWorld().getServer().getGameEventHandler().add(
			new SingleEvent(player.getWorld(), null, duration, "Firecape Fire Removal") {
				@Override
				public void action() {
					getWorld().registerItem(new GroundItem(
						getWorld(),
						ItemId.ASHES.id(),
						fire.getX(),
						fire.getY(),
						1, (Player) null));
					getWorld().unregisterGameObject(fire);
				}
			}
		);

	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.FIREMAKING_CAPE.id();
	}
}

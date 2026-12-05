package fastrsc.content.plugins.retro.itemactions;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;

import static fastrsc.content.api.plugins.Functions.doGate;
import static fastrsc.content.api.plugins.Functions.inArray;
import fastrsc.content.runtime.Script;

public class KeyOnGate implements UseLocTrigger {
	private static final int[] VALID_KEYS = { ItemId.PHOENIX_GANG_KEY.id(), ItemId.PHOENIX_GANG_WEAPON_KEY.id() };
	private static final int POH_GATE = 93;

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return player.getConfig().HAS_PLAYER_OWNED_HOUSES && obj.getID() == POH_GATE && !item.getNoted()
			&& inArray(item.getCatalogId(), VALID_KEYS);
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (player.getConfig().HAS_PLAYER_OWNED_HOUSES && obj.getID() == POH_GATE && !item.getNoted()
			&& inArray(item.getCatalogId(), VALID_KEYS)) {
			player.message("you go through the gate");
			doGate(script, player, obj);
		}
	}
}

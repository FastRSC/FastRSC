package fastrsc.content.plugins.authentic.npcs.falador;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.AbstractShop;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class FlynnMaces extends AbstractShop {

	private final Shop shop = new Shop(false, 25000, 100, 60, 1,
		new Item(ItemId.BRONZE_MACE.id(), 5), new Item(ItemId.IRON_MACE.id(), 4), new Item(ItemId.STEEL_MACE.id(), 4),
		new Item(ItemId.MITHRIL_MACE.id(), 3), new Item(ItemId.ADAMANTITE_MACE.id(), 2));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.FLYNN.id();
	}

	@Override
	public Shop[] getShops(World world) {
		return new Shop[]{shop};
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public Shop getShop() {
		return shop;
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "Hello do you want to buy or sell any maces?");

		int opt = multi(script, player, n, false, //do not send over
			"No thanks", "Well I'll have a look anyway");
		if (opt == 0) {
			say(script, player, n, "no thanks");
		} else if (opt == 1) {
			say(script, player, n, "Well I'll have a look anyway");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		}

	}
}

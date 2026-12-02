package fastrsc.content.plugins.authentic.npcs.yanille;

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

public final class MagicStoreOwner extends AbstractShop {

	private final Shop shop = new Shop(false, 3000, 100, 75, 2,
		new Item(ItemId.FIRE_RUNE.id(), 50), new Item(ItemId.WATER_RUNE.id(), 50), new Item(ItemId.AIR_RUNE.id(), 50),
		new Item(ItemId.EARTH_RUNE.id(), 50), new Item(ItemId.MIND_RUNE.id(), 50), new Item(ItemId.BODY_RUNE.id(), 50),
		new Item(ItemId.SOUL_RUNE.id(), 30), new Item(ItemId.BATTLESTAFF.id(), 5), new Item(ItemId.STAFF_OF_AIR.id(), 2),
		new Item(ItemId.STAFF_OF_WATER.id(), 2), new Item(ItemId.STAFF_OF_EARTH.id(), 2), new Item(ItemId.STAFF_OF_FIRE.id(), 2));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		npcsay(script, player, n, "Welcome to the magic guild store",
			"would you like to buy some magic supplies?");

		int option = multi(script, player, n, "Yes please", "No thankyou");
		switch (option) {
			case 0:
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
				break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.MAGIC_STORE_OWNER.id();
	}

	@Override
	public Shop[] getShops(World world) {
		return new Shop[]{shop};
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public Shop getShop() {
		return shop;
	}
}

package fastrsc.content.plugins.authentic.npcs.catherby;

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

public class HarrysFishingShack extends AbstractShop {

	private final Shop shop = new Shop(false, 3000, 100, 70, 2, new Item(ItemId.NET.id(), 3),
		new Item(ItemId.FISHING_ROD.id(), 3), new Item(ItemId.HARPOON.id(), 2), new Item(ItemId.LOBSTER_POT.id(), 2),
		new Item(ItemId.FISHING_BAIT.id(), 200), new Item(ItemId.BIG_NET.id(), 5), new Item(ItemId.RAW_SHRIMP.id(), 0),
		new Item(ItemId.RAW_SARDINE.id(), 0), new Item(ItemId.RAW_HERRING.id(), 0), new Item(ItemId.RAW_MACKEREL.id(), 0),
		new Item(ItemId.RAW_COD.id(), 0), new Item(ItemId.RAW_ANCHOVIES.id(), 0), new Item(ItemId.RAW_TUNA.id(), 0),
		new Item(ItemId.RAW_LOBSTER.id(), 0), new Item(ItemId.RAW_BASS.id(), 0), new Item(ItemId.RAW_SWORDFISH.id(), 0),
		new Item(ItemId.RAW_SHARK.id(), 0));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.HARRY.id();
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

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "Welcome you can buy fishing equipment at my store",
			"We'll also buy fish that you catch off you");
		final int option = multi(script, player, n, false, "Let's see what you've got then", "Sorry, I'm not interested");
		if (option == 0) {
			say(script, player, n, "Let's see what you've got then");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		} else if (option == 1) {
			say(script, player, n, "Sorry,I'm not interested");
		}
	}
}

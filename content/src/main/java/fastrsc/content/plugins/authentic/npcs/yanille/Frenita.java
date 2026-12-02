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

public final class Frenita extends AbstractShop {

	private final Shop shop = new Shop(false, 3000, 100, 55, 1,
		new Item(ItemId.PIE_DISH.id(), 5), new Item(ItemId.COOKING_APPLE.id(), 2), new Item(ItemId.CAKE_TIN.id(), 2),
		new Item(ItemId.BOWL.id(), 2), new Item(ItemId.POTATO.id(), 5), new Item(ItemId.TINDERBOX.id(), 4),
		new Item(ItemId.JUG.id(), 1), new Item(ItemId.POT.id(), 8), new Item(ItemId.CHOCOLATE_BAR.id(), 2),
		new Item(ItemId.POT_OF_FLOUR.id(), 8));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		npcsay(script, player, n, "Would you like to buy some cooking equipment");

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
		return n.getID() == NpcId.FRENITA.id();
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

package fastrsc.content.plugins.authentic.npcs.grandtree;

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

public final class HudoGlenfadGroceries extends AbstractShop {

	private final Shop shop = new Shop(false, 30000, 100, 55, 1,
		new Item(ItemId.GIANNE_DOUGH.id(), 8), new Item(ItemId.EQUA_LEAVES.id(), 5), new Item(ItemId.POT_OF_FLOUR.id(), 5),
		new Item(ItemId.GNOME_SPICE.id(), 5), new Item(ItemId.ONION.id(), 5), new Item(ItemId.POTATO.id(), 3),
		new Item(ItemId.CABBAGE.id(), 3), new Item(ItemId.TOMATO.id(), 5), new Item(ItemId.CHEESE.id(), 5),
		new Item(ItemId.LIME.id(), 5), new Item(ItemId.ORANGE.id(), 5), new Item(ItemId.LEMON.id(), 5),
		new Item(ItemId.FRESH_PINEAPPLE.id(), 5), new Item(ItemId.DWELLBERRIES.id(), 3), new Item(ItemId.COCKTAIL_SHAKER.id(), 5),
		new Item(ItemId.CHOCOLATE_BAR.id(), 8), new Item(ItemId.CHOCOLATE_DUST.id(), 5), new Item(ItemId.CREAM.id(), 5),
		new Item(ItemId.MILK.id(), 5), new Item(ItemId.KNIFE.id(), 5), new Item(ItemId.GIANNE_COOK_BOOK.id(), 5));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		say(script, player, n, "hello there");
		npcsay(script, player, n, "good day ..and a beautiful one at that",
			"would you like some groceries? i have a large selection");

		int option = multi(script, player, n, "no thankyou", "i'll have a look");
		switch (option) {
			case 0:
				npcsay(script, player, n, "ahh well, all the best to you");
				break;

			case 1:
				npcsay(script, player, n, "great stuff");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
				break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.HUDO_GLENFAD.id();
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

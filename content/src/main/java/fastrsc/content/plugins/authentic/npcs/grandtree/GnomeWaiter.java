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

public final class GnomeWaiter extends AbstractShop {

	private final Shop shop = new Shop(false, 30000, 100, 25, 1,
		new Item(ItemId.GNOME_WAITER_CHEESE_AND_TOMATO_BATTA.id(), 3), new Item(ItemId.GNOME_WAITER_TOAD_BATTA.id(), 3), new Item(ItemId.GNOME_WAITER_WORM_BATTA.id(), 3),
		new Item(ItemId.GNOME_WAITER_FRUIT_BATTA.id(), 3), new Item(ItemId.GNOME_WAITER_VEG_BATTA.id(), 3), new Item(ItemId.GNOME_WAITER_CHOCOLATE_BOMB.id(), 3),
		new Item(ItemId.GNOME_WAITER_VEGBALL.id(), 3), new Item(ItemId.GNOME_WAITER_WORM_HOLE.id(), 3), new Item(ItemId.GNOME_WAITER_TANGLED_TOADS_LEGS.id(), 3),
		new Item(ItemId.GNOME_WAITER_CHOC_CRUNCHIES.id(), 4), new Item(ItemId.GNOME_WAITER_WORM_CRUNCHIES.id(), 4), new Item(ItemId.GNOME_WAITER_TOAD_CRUNCHIES.id(), 4),
		new Item(ItemId.GNOME_WAITER_SPICE_CRUNCHIES.id(), 4));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		say(script, player, n, "hello");
		npcsay(script, player, n, "good afternoon",
			"can i tempt you with our new menu?");

		int option = multi(script, player, n, "i'll take a look", "not really");
		switch (option) {
			case 0:
				npcsay(script, player, n, "i hope you like what you see");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
				break;

			case 1:
				npcsay(script, player, n, "ok then, enjoy your stay");
				break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.GNOME_WAITER.id();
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

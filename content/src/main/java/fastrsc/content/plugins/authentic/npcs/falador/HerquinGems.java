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

public final class HerquinGems extends AbstractShop {

	private Shop shop = null;

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.HERQUIN.id();
	}

	@Override
	public Shop[] getShops(World world) {
		return new Shop[]{getShop(world)};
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
		int option = multi(script, player, n, false, //do not send over
			"Do you wish to trade?", "Sorry i don't want to talk to you actually");
		if (option == 0) {
			say(script, player, n, "Do you wish to trade?");
			npcsay(script, player, n, "Why yes this a jewel shop after all");
			player.setAccessingShop(getShop(player.getWorld()));
			ActionSender.showShop(player, getShop(player.getWorld()));
		} else if (option == 1) {
			say(script, player, n, "Sorry I don't want to talk to you actually");
		}
	}

	public Shop getShop(World world) {
		if(shop == null) {
			shop = (world.getServer().getConfig().BASED_CONFIG_DATA >= 24 ?
				new Shop(false, 60000 * 10, 100, 70, 3, new Item(ItemId.UNCUT_SAPPHIRE.id(),
					1), new Item(ItemId.UNCUT_EMERALD.id(), 0), new Item(ItemId.UNCUT_RUBY.id(), 0), new Item(ItemId.UNCUT_DIAMOND.id(), 0),
					new Item(ItemId.SAPPHIRE.id(), 1), new Item(ItemId.EMERALD.id(), 0), new Item(ItemId.RUBY.id(), 0),
					new Item(ItemId.DIAMOND.id(), 0)) :
				new Shop(false, 60000 * 10, 100, 70, 3, new Item(ItemId.UNCUT_SAPPHIRE.id(),
					0), new Item(ItemId.UNCUT_EMERALD.id(), 0), new Item(ItemId.UNCUT_RUBY.id(), 0), new Item(ItemId.UNCUT_DIAMOND.id(), 0),
					new Item(ItemId.SAPPHIRE.id(), 0), new Item(ItemId.EMERALD.id(), 0), new Item(ItemId.RUBY.id(), 0),
					new Item(ItemId.DIAMOND.id(), 0)));
		}
		return shop;
	}
}

package fastrsc.content.plugins.authentic.npcs.dwarvenmine;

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

public class Drogo extends AbstractShop {

	private final Shop shop = new Shop(false, 30000, 100, 70, 2, new Item(ItemId.HAMMER.id(),
		4), new Item(ItemId.BRONZE_PICKAXE.id(), 4), new Item(ItemId.COPPER_ORE.id(), 0), new Item(ItemId.TIN_ORE.id(), 0),
		new Item(ItemId.IRON_ORE.id(), 0), new Item(ItemId.COAL.id(), 0), new Item(ItemId.BRONZE_BAR.id(), 0),
		new Item(ItemId.IRON_BAR.id(), 0), new Item(ItemId.GOLD_BAR.id(), 0));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.DROGO.id();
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
	public void onTalkNpc(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Ello");
		int m = multi(script, player, n, false, //do not send over
			"Do you want to trade?", "Hello shorty",
			"Why don't you ever restock ores and bars?");
		if (m == 0) {
			say(script, player, n, "Do you want to trade?");
			npcsay(script, player, n, "Yeah sure, I run a mining store.");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		} else if (m == 1) {
			say(script, player, n, "Hello Shorty.");
			npcsay(script, player, n, "I may be short, but at least I've got manners");
		} else if (m == 2) {
			say(script, player, n, "Why don't you ever restock ores and bars?");
			npcsay(script, player, n, "The only ores and bars I sell are those sold to me");
		}
	}
}

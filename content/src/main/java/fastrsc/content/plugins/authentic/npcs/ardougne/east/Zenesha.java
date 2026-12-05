package fastrsc.content.plugins.authentic.npcs.ardougne.east;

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

public class Zenesha extends AbstractShop {

	private final Shop shop = new Shop(false, 30000, 100, 60, 2, new Item(ItemId.BRONZE_PLATE_MAIL_TOP.id(), 3), new Item(ItemId.IRON_PLATE_MAIL_TOP.id(), 1), new Item(ItemId.STEEL_PLATE_MAIL_TOP.id(), 1), new Item(ItemId.BLACK_PLATE_MAIL_TOP.id(), 1), new Item(ItemId.MITHRIL_PLATE_MAIL_TOP.id(), 1));

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {

		npcsay(script, player, n, "hello I sell plate mail tops");
		int menu = multi(script, player, n, false, "I'm not intersted", "I may be intersted");
		if (menu == 0) {
			say(script, player, n, "I'm not interested");
		} else if (menu == 1) {
			say(script, player, n, "I may be interested");
			npcsay(script, player, n, "Look at these fine samples then");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.ZENESHA.id();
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

package fastrsc.content.plugins.authentic.npcs.brimhaven;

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

public class DavonShop extends AbstractShop {

	private final Shop shop = new Shop(false, 60000 * 2, 120, 90, 2, new Item(ItemId.UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN.id(), 0),
			new Item(ItemId.SAPPHIRE_AMULET_OF_MAGIC.id(), 1), new Item(ItemId.EMERALD_AMULET_OF_PROTECTION.id(), 0), new Item(ItemId.RUBY_AMULET_OF_STRENGTH.id(), 0), new Item(ItemId.DIAMOND_AMULET_OF_POWER.id(), 0));

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Pssst come here if you want to do some amulet trading");
		int menu = multi(script, player, n, "What are you selling?", "What do you mean pssst?", "Why don't you ever restock some types of amulets?");
		if (menu == 0) {
			player.message("Davon opens up his jacket to reveal some amulets");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		} else if (menu == 1) {
			npcsay(script, player, n, "I was clearing my throat");
		} else if (menu == 2) {
			npcsay(script, player, n, "Some of these amulets are very hard to get",
				"I have to wait until an adventurer supplies me");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.DAVON.id();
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

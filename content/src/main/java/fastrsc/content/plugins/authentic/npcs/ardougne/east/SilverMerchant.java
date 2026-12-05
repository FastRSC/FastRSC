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

import java.time.Instant;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class SilverMerchant extends AbstractShop {

	private final Shop shop = new Shop(false, 60000 * 2, 100, 70, 2, new Item(ItemId.UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN.id(),
		2), new Item(ItemId.SILVER.id(), 1), new Item(ItemId.SILVER_BAR.id(), 1));

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (player.getCache().hasKey("silverStolen") && ((player.getWorld().wallTime() / 1000) < player.getCache().getLong("silverStolen") + 1200)) {
			npcsay(script, player, n, "Do you really think I'm going to buy something",
				"That you have just stolen from me",
				"guards guards");

			Npc attacker = ifnearvisnpc(script, player, NpcId.PALADIN.id(), 5); // Paladin first
			if (attacker == null)
				attacker = ifnearvisnpc(script, player, NpcId.KNIGHT.id(), 5); // Knight second
			if (attacker == null)
				attacker = ifnearvisnpc(script, player, NpcId.GUARD_ARDOUGNE.id(), 5); // Guard third

			if (attacker != null)
				attacker.setChasing(player);
		} else {
			npcsay(script, player, n, "Silver! Silver!", "Best prices for buying and selling in all Kandarin!");
			int menu = multi(script, player, n, "Yes please", "No thankyou");
			if (menu == 0) {
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
			}
		}
	}

	// WHEN STEALING AND CAUGHT BY A MERCHANT ("Hey thats mine");
	// Delay player busy (3000); after stealing and Npc shout out to you.

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SILVER_MERCHANT.id();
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

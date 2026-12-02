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

public class SpiceMerchant extends AbstractShop {

	private final Shop shop = new Shop(false, 15000, 100, 70, 2, new Item(ItemId.SPICE.id(), 1));

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (player.getCache().hasKey("spiceStolen") && (player.getWorld().wallTime() / 1000) < player.getCache().getLong("spiceStolen") + 1200) {
			npcsay(script, player, n, "Do you really think I'm going to buy something",
				"That you have just stolen from me",
				"guards guards");

			Npc attacker = ifnearvisnpc(script, player, NpcId.HERO.id(), 5); // Hero first
			if (attacker == null)
				attacker = ifnearvisnpc(script, player, NpcId.PALADIN.id(), 5); // Paladin second
			if (attacker == null)
				attacker = ifnearvisnpc(script, player, NpcId.KNIGHT.id(), 5); // Knight third
			if (attacker == null)
				attacker = ifnearvisnpc(script, player, NpcId.GUARD_ARDOUGNE.id(), 5); // Guard fourth

			if (attacker != null)
				attacker.setChasing(player);

		} else {
			npcsay(script, player, n, "Get your exotic spices here",
				"rare very valuable spices here");
			//from wiki
			int menu = multi(script, player, n, false, "Lets have a look them then", "No thank you I'm not interested");
			if (menu == 0) {
				say(script, player, n, "Lets have a look then");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
			} else if (menu == 1) {
				say(script, player, n, "No thank you");
			}
		}
	}

	// WHEN STEALING AND CAUGHT BY A MERCHANT ("Hey thats mine");
	// Delay player busy (3000); after stealing and Npc shout out to you.

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.SPICE_MERCHANT.id();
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

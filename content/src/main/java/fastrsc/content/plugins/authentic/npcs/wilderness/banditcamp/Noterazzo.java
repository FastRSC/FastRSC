package fastrsc.content.plugins.authentic.npcs.wilderness.banditcamp;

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

public class Noterazzo extends AbstractShop {

	private final Shop shop = new Shop(true, 12400, 90, 60, 3,
		new Item(ItemId.POT.id(), 3), new Item(ItemId.JUG.id(), 2), new Item(ItemId.TINDERBOX.id(), 2),
		new Item(ItemId.CHISEL.id(), 2), new Item(ItemId.HAMMER.id(), 5), new Item(ItemId.BRONZE_PICKAXE.id(), 5),
		new Item(ItemId.BRONZE_AXE.id(), 10));

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.NOTERAZZO.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.NOTERAZZO.id()) {

			npcsay(script, player, n, "Hey wanna trade?, I'll give the best deals you can find");
			int menu = multi(script, player, n, "Yes please", "No thankyou", "How can you afford to give such good deals?");
			if (menu == 0) {
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
			} else if (menu == 1) {
				//NOTHING
			} else if (menu == 2) {
				npcsay(script, player, n, "The general stores in Asgarnia and Misthalin are heavily taxed",
					"It really makes it hard for them to run an effective buisness",
					"For some reason taxmen don't visit my store");
				player.message("Noterazzo winks at you");
			}
		}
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
}

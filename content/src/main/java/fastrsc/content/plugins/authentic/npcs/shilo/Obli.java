package fastrsc.content.plugins.authentic.npcs.shilo;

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

public class Obli extends AbstractShop {

	private final Shop shop = new Shop(true, 15000, 150, 50, 2,
		new Item(ItemId.TINDERBOX.id(), 2), new Item(ItemId.EMPTY_VIAL.id(), 20), new Item(ItemId.PESTLE_AND_MORTAR.id(), 3),
		new Item(ItemId.POT.id(), 3), new Item(ItemId.BRONZE_AXE.id(), 3), new Item(ItemId.BRONZE_PICKAXE.id(), 2),
		new Item(ItemId.IRON_AXE.id(), 5), new Item(ItemId.LEATHER_ARMOUR.id(), 12), new Item(ItemId.LEATHER_GLOVES.id(), 10),
		new Item(ItemId.BOOTS.id(), 10), new Item(ItemId.COOKEDMEAT.id(), 2), new Item(ItemId.BREAD.id(), 10),
		new Item(ItemId.BRONZE_BAR.id(), 10), new Item(ItemId.SPADE.id(), 10), new Item(ItemId.UNLIT_CANDLE.id(), 10),
		new Item(ItemId.UNLIT_TORCH.id(), 10), new Item(ItemId.CHISEL.id(), 10), new Item(ItemId.HAMMER.id(), 10),
		new Item(ItemId.PAPYRUS.id(), 50), new Item(ItemId.A_LUMP_OF_CHARCOAL.id(), 50), new Item(ItemId.SLEEPING_BAG.id(), 10),
		new Item(ItemId.MACHETTE.id(), 50));

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.OBLI.id()) {
			npcsay(script, player, n, "Welcome to Obli's General Store Bwana!",
				"Would you like to see my items?");
			int menu = multi(script, player, n,
				"Yes please!",
				"No, but thanks for the offer.");
			if (menu == 0) {
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
			} else if (menu == 1) {
				npcsay(script, player, n, "That's fine and thanks for your interest.");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.OBLI.id();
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

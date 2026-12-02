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

public final class Rometti extends AbstractShop {

	private final Shop shop = new Shop(false, 3000, 100, 55, 1,
		new Item(ItemId.GNOME_ROBE_PINK.id(), 5), new Item(ItemId.GNOME_ROBE_GREEN.id(), 5), new Item(ItemId.GNOME_ROBE_PURPLE.id(), 5),
		new Item(ItemId.GNOME_ROBE_CREAM.id(), 5), new Item(ItemId.GNOME_ROBE_BLUE.id(), 5), new Item(ItemId.GNOMESHAT_PINK.id(), 5),
		new Item(ItemId.GNOMESHAT_GREEN.id(), 5), new Item(ItemId.GNOMESHAT_PURPLE.id(), 5), new Item(ItemId.GNOMESHAT_CREAM.id(), 5),
		new Item(ItemId.GNOMESHAT_BLUE.id(), 5), new Item(ItemId.GNOME_TOP_PINK.id(), 5), new Item(ItemId.GNOME_TOP_GREEN.id(), 5),
		new Item(ItemId.GNOME_TOP_PURPLE.id(), 5), new Item(ItemId.GNOME_TOP_CREAM.id(), 5), new Item(ItemId.GNOME_TOP_BLUE.id(), 5),
		new Item(ItemId.BOOTS_PINK.id(), 5), new Item(ItemId.BOOTS_GREEN.id(), 5), new Item(ItemId.BOOTS_PURPLE.id(), 5),
		new Item(ItemId.BOOTS_CREAM.id(), 5), new Item(ItemId.BOOTS_BLUE.id(), 5));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		say(script, player, n, "hello");
		npcsay(script, player, n, "hello traveller",
			"have a look at my latest range of gnome fashion",
			"rometti is the ultimate label in gnome high society");
		say(script, player, n, "really");
		npcsay(script, player, n, "pastels are all the rage this season");
		int option = multi(script, player, n, false, //do not send over
			"i've no time for fashion", "ok then let's have a look");
		switch (option) {
			case 0:
				say(script, player, n, "i've no time for fashion");
				npcsay(script, player, n, "hmm...i did wonder");
				break;
			case 1:
				say(script, player, n, "ok then, let's have a look");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
				break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.ROMETTI.id();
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

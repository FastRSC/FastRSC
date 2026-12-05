package fastrsc.content.plugins.authentic.npcs.lostcity;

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

public final class Jakut extends AbstractShop {

	private final Shop shop = new Shop(false, 3000, 100, 60, 2,
		new Item(ItemId.DRAGON_SWORD.id(), 2));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		npcsay(script, player, n, "Dragon swords, get your Dragon swords",
			"Straight from the plane of frenaskrae");

		int option = multi(script, player, n, false, //do not send over
			"Yes please", "No thankyou, I'm just browsing the marketplace");
		switch (option) {
			case 0:
				say(script, player, n, "Yes Please");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
				break;
			case 1:
				say(script, player, n, "No thankyou, I'm just browsing the marketplace");
				break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.JAKUT.id();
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

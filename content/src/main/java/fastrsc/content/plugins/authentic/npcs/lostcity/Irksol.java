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

public final class Irksol extends AbstractShop {

	private final Shop shop = new Shop(false, 3000, 50, 30, 2,
		new Item(ItemId.RUBY_RING.id(), 5));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {
		if (n.getID() == NpcId.IRKSOL.id()) {
			npcsay(script, player, n, "selling ruby rings",
				"The best deals in all the planes of existance");
			int option = multi(script, player, n, false, //do not send over
				"I'm interested in these deals",
				"No thankyou");
			switch (option) {
				case 0:
					say(script, player, n, "I'm interested in these deals");
					npcsay(script, player, n, "Take a look at these beauties");
					player.setAccessingShop(shop);
					ActionSender.showShop(player, shop);
					break;
				case 1:
					say(script, player, n, "no thankyou");
					break;
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.IRKSOL.id();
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

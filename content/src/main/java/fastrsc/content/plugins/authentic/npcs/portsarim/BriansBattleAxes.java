package fastrsc.content.plugins.authentic.npcs.portsarim;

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

public final class BriansBattleAxes extends AbstractShop {

	private final Shop shop = new Shop(false, 15000, 100, 55, 1, new Item(ItemId.BRONZE_BATTLE_AXE.id(),
		4), new Item(ItemId.IRON_BATTLE_AXE.id(), 3), new Item(ItemId.STEEL_BATTLE_AXE.id(), 2), new Item(ItemId.BLACK_BATTLE_AXE.id(), 1),
		new Item(ItemId.MITHRIL_BATTLE_AXE.id(), 1), new Item(ItemId.ADAMANTITE_BATTLE_AXE.id(), 1));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.BRIAN.id();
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
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "ello");
		int option = multi(script, player, n, false, //do not send over
				"So are you selling something?", "ello");
		switch (option) {
			case 0:
				say(script, player, n, "So are you selling something?");
				npcsay(script, player, n, "Yep take a look at these great axes");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
				break;
			case 1:
				say(script, player, n, "Ello");
				break;
		}
	}
}

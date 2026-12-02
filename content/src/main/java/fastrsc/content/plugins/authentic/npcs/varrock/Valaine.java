package fastrsc.content.plugins.authentic.npcs.varrock;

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

public final class Valaine extends AbstractShop {

	private final Shop valsShop = new Shop(true, 60000, 130, 40, 3, new Item(
		ItemId.BLUE_CAPE.id(), 2), new Item(ItemId.LARGE_BLACK_HELMET.id(), 1), new Item(ItemId.BLACK_PLATE_MAIL_LEGS.id(), 1), new Item(ItemId.ADAMANTITE_PLATE_MAIL_BODY.id(),
		1));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.VALAINE.id();
	}

	@Override
	public Shop[] getShops(World world) {
		return new Shop[]{valsShop};
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public Shop getShop() {
		return valsShop;
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "Hello there.",
			"Want to have a look at what we're selling today?");
		int opt = multi(script, player, n, false, //do not send over
			 "Yes please", "No thank you");
		if (opt == 0) {
			say(script, player, n, "Yes please.");
			player.setAccessingShop(valsShop);
			ActionSender.showShop(player, valsShop);
		}
	}
}

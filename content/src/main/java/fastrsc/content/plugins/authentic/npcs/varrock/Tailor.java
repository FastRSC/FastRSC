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

public final class Tailor extends AbstractShop {

	private final Shop shop = new Shop(false, 30000, 130, 40, 2, new Item(ItemId.CHEFS_HAT.id(),
		0), new Item(ItemId.BLUE_WIZARDSHAT.id(), 3), new Item(ItemId.YELLOW_CAPE.id(), 1), new Item(ItemId.GREY_WOLF_FUR.id(), 3),
		new Item(ItemId.FUR.id(), 3), new Item(ItemId.NEEDLE.id(), 3), new Item(ItemId.THREAD.id(), 100),
		new Item(ItemId.LEATHER_GLOVES.id(), 10), new Item(ItemId.BOOTS.id(), 10), new Item(ItemId.PRIEST_ROBE.id(), 3),
		new Item(ItemId.PRIEST_GOWN.id(), 3), new Item(ItemId.BROWN_APRON.id(), 1), new Item(ItemId.PINK_SKIRT.id(), 5),
		new Item(ItemId.BLACK_SKIRT.id(), 3), new Item(ItemId.BLUE_SKIRT.id(), 2), new Item(ItemId.RED_CAPE.id(), 4),
		new Item(ItemId.EYE_PATCH.id(), 3));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.TAILOR.id();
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

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "Now you look like someone who goes to a lot of fancy dress parties");
		say(script, player, n, "Errr... what are you saying exactly?");
		npcsay(script, player, n, "I'm just saying that perhaps you would like to peruse my selection of garments");
		int opt = multi(script, player, n, false, //do not send over
			"I think I might just leave the perusing for now thanks",
			"OK,lets see what you've got then");
		if (opt == 0) {
			say(script, player, n, "I think I might just leave the perusing for now thanks");
		} else if (opt == 1) {
			say(script, player, n, "OK,let's see what you've got then");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		}
	}
}

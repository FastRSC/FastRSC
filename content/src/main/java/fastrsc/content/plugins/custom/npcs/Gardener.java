package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.AbstractShop;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class Gardener extends AbstractShop {

	Shop shop = new Shop(false, 3000, 130, 40, 3,
		new Item(ItemId.FRUIT_PICKER.id(), 10), new Item(ItemId.HAND_SHOVEL.id(), 5),
		new Item(ItemId.HERB_CLIPPERS.id(), 3), new Item(ItemId.WATERING_CAN.id(), 2),
		new Item(ItemId.SOIL.id(), 1));

	@Override
	public void onTalkNpc(Script script, Player player, final Npc n) {

		npcsay(script, player, n, "Can I help you at all?");

		int option = multi(script, player, n, "Yes please. What are you selling?",
			"No thanks", "Do you have any tips on getting produce?");
		switch (option) {
			case 0:
				npcsay(script, player, n, "Take a look");
				player.setAccessingShop(getShop(player.getWorld()));
				ActionSender.showShop(player, getShop(player.getWorld()));
				break;
			case 2:
				npcsay(script, player, n, "Certainly, is there anything in particular",
					"you might be wondering about?");
				int sub_option = multi(script, player, n, "Sometimes I damage the produce",
					"How can I take care for a specific harvesting spot?",
					"I don't seem to improve my harvesting skills on certain areas");
				if (sub_option == 0) {
					npcsay(script, player, n, "You can get yield from fruit trees and allotments by hand",
						"but you will get better results if you use a tool",
						"such as fruit pickers or hand shovels");
				} else if (sub_option == 1) {
					npcsay(script, player, n, "While collecting you may weaken the spot",
						"in such case you will know whether to soil or water it",
						"and in doing so you may end up with extra produce");
				} else if (sub_option == 2) {
					npcsay(script, player, n, "Some areas have magical soil and the allotment",
						"never depletes",
						"Others are drops mysterious forces have",
						"left behind in synchronized harmony",
						"and you simply pick up instead of harvest");
				}
				break;
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.GARDENER.id();
	}

	@Override
	public Shop[] getShops(World world) {
		return new Shop[]{getShop(world)};
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public Shop getShop() {
		return shop;
	}

	private Shop getShop(World world) {
		if(shop == null) {
			shop = (world.getServer().getConfig().MEMBER_WORLD) ?
				new Shop(false, 3000, 130, 40, 3,
					new Item(ItemId.FRUIT_PICKER.id(), 10), new Item(ItemId.HAND_SHOVEL.id(), 5),
					new Item(ItemId.HERB_CLIPPERS.id(), 3), new Item(ItemId.WATERING_CAN.id(), 2),
					new Item(ItemId.SOIL.id(), 1)) :
				new Shop(false, 3000, 130, 40, 3,
					new Item(ItemId.FRUIT_PICKER.id(), 10), new Item(ItemId.HAND_SHOVEL.id(), 5),
					new Item(ItemId.WATERING_CAN.id(), 2));
		}

		return shop;
	}

	@Override
	public void onOpNpc(Script script, Player player, Npc n, String command) {
		Npc gardener = player.getWorld().getNpc(n.getID(),
			player.getX() - 2, player.getX() + 2,
			player.getY() - 2, player.getY() + 2);
		if (gardener == null) return;
		if (command.equalsIgnoreCase("Trade") && config(script).RIGHT_CLICK_TRADE) {
			if (!player.getQolOptOut()) {
				Shop shop = getShop(player.getWorld());
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
			} else {
				player.playerServerMessage(MessageType.QUEST, "Right click trading is a QoL feature which you are opted out of.");
				player.playerServerMessage(MessageType.QUEST, "Consider using an original RSC client so that you don't see the option.");
			}
		}
	}

	@Override
	public boolean blockOpNpc(Player player, Npc n, String command) {
		return n.getID() == NpcId.GARDENER.id() && command.equalsIgnoreCase("Trade");
	}
}

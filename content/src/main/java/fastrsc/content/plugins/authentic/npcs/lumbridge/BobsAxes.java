package fastrsc.content.plugins.authentic.npcs.lumbridge;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.AbstractShop;
import fastrsc.content.api.plugins.Functions;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public final class BobsAxes extends AbstractShop {

	private final Shop shop = new Shop(false, 15000, 100, 60, 2, new Item(ItemId.BRONZE_PICKAXE.id(),
		5), new Item(ItemId.BRONZE_AXE.id(), 10), new Item(ItemId.IRON_AXE.id(), 5), new Item(ItemId.STEEL_AXE.id(), 3),
		new Item(ItemId.IRON_BATTLE_AXE.id(), 5), new Item(ItemId.STEEL_BATTLE_AXE.id(), 2), new Item(ItemId.MITHRIL_BATTLE_AXE.id(), 1));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return npc.getID() == NpcId.BOB.id();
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
	public void onTalkNpc(Script script, final Player player, final Npc npc) {
		npcsay(script, "Hello. How can I help you?");

		ArrayList<String> options = new ArrayList<String>();
		options.add("Give me a quest!");
		options.add("Have you anything to sell?");

		if (Functions.config(script).WANT_CUSTOM_SPRITES) {
			options.add("Give me a cape like yours!");
		}

		int option = multi(script, options.toArray(new String[0]));
		switch (option) {
			case 0:
				npcsay(script, "Get yer own!");
				break;
			case 1:
				npcsay(script, "Yes, I buy and sell axes, take your pick! (or axe)");
				player.setAccessingShop(shop);
				ActionSender.showShop(player, shop);
				break;
			case 2:
				if (!Functions.config(script).WANT_CUSTOM_SPRITES) break;
				npcsay(script, "Get yer own!");
				if (player.getSkills().getMaxStat(Skill.WOODCUTTING.id()) >= 99) {
					say(script, "I'm trying to!");
					npcsay(script, "Oh",
						"Well it'll cost ya 99,000 coins",
						"Nothing is free after all");
					if (multi(script, "Alright", "No way") == 0) {
						mes(script, "Bob holds out his hand for the coins");
						delay(script, 3);
						if (ifheld(script, ItemId.COINS.id(), 99000)) {
							remove(script, ItemId.COINS.id(), 99000);
							mes(script, "You hand Bob the coins");
							delay(script, 3);
							mes(script, "Bob hands you a woodcutting cape");
							give(script, ItemId.WOODCUTTING_CAPE.id(), 1);
							delay(script, 3);
							npcsay(script, "Oh yeah",
								"I guess I should tell ya what it does",
								"This cape'll help you woodcut better",
								"You'll be able to get more logs from trees");
						} else {
							npcsay(script, "Well?");
							say(script, "Uh, it looks like I don't actually have the money");
							npcsay(script, "What are ya tryin' to do, con me?",
								"Come back when you've got the coins");
						}
					}
				}
				break;
		}
	}
}

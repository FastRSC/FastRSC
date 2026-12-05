package fastrsc.content.plugins.authentic.npcs.varrock;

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

public final class LowesArchery extends AbstractShop {

	private final Shop shop = new Shop(false, 3000, 100, 55, 1, new Item(ItemId.BRONZE_ARROWS.id(),
		200), new Item(ItemId.CROSSBOW_BOLTS.id(), 150), new Item(ItemId.SHORTBOW.id(), 4), new Item(
		ItemId.LONGBOW.id(), 2), new Item(ItemId.CROSSBOW.id(), 2));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return !player.getConfig().WANT_OPENPK_POINTS && npc.getID() == NpcId.LOWE.id();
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
		npcsay(script, "Welcome to Lowe's Archery Store",
			"Do you want to see my wares?");

		ArrayList<String> options = new ArrayList<String>();
		options.add("Yes please");
		options.add("No, I prefer to bash things close up");

		if (Functions.config(script).WANT_CUSTOM_SPRITES) {
			options.add("I'd actually like to see what you're ware-ing!");
		}

		int option = multi(script, false, options.toArray(new String[0]));

		if (option == 0) {
			say(script, "Yes Please");
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		} else if (option == 1) {
			say(script, "No, I prefer to bash things close up");
		} else if (Functions.config(script).WANT_CUSTOM_SPRITES && option == 2) {
			say(script, "I'd actually like to see what you're ware-ing!");
			npcsay(script, "Haha good one",
				"This is my Ranged cape",
				"I've seen other skilled individuals with similar-looking capes",
				"So I thought I'd make one to show off what I'm good at!");
			if (player.getSkills().getMaxStat(Skill.RANGED.id()) >= 99) {
				npcsay(script, "Hey, it looks like you're actually pretty good at archery yourself",
					"I can make you a cape like this one if you'd like",
					"It'd only cost 99,000 coins for materials and labor",
					"You aren't just buying the cape either...",
					"...this cape actually helps improve your archery.",
					"It can help you shoot two arrows at once!");
				if (multi(script, "Wow I'd love one", "I think I'm alright, thankyou") == 0) {
					if (ifheld(script, ItemId.COINS.id(), 99000)) {
						remove(script, ItemId.COINS.id(), 99000);
						mes(script, "You exchange 99,000 coins for a Ranged cape");
						delay(script, 3);
						give(script, ItemId.RANGED_CAPE.id(), 1);
						npcsay(script, "I wish you well, adventurer!");
					} else {
						say(script, "But I don't have the money right now");
						npcsay(script, "Well, if you manage to scrape together the change I'll be here");
					}
				}
			}
		}
	}
}

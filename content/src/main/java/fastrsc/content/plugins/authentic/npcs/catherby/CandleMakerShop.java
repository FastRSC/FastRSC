package fastrsc.content.plugins.authentic.npcs.catherby;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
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

public class CandleMakerShop extends AbstractShop {

	private final Shop shop = new Shop(false, 1000, 100, 80, 2, new Item(ItemId.UNLIT_CANDLE.id(), 10));

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return npc.getID() == NpcId.CANDLEMAKER.id();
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
	public void onTalkNpc(Script script, final Player player, final Npc npc) {
		if (player.getCache().hasKey("candlemaker")) {
			npcsay(script, "Have you got any wax yet?");
			if (player.getCarriedItems().hasCatalogID(ItemId.WAX_BUCKET.id())) {
				say(script, "Yes I have some now");
				// The wax may be gone by the end of the line, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.WAX_BUCKET.id())) == -1) return;
				player.message("You exchange the wax with the candle maker for a black candle");
				give(script, ItemId.UNLIT_BLACK_CANDLE.id(), 1);
				player.getCache().remove("candlemaker");
			} else {
				//NOTHING HAPPENS
			}
			return;
		}

		ArrayList<String> options = new ArrayList<>();

		npcsay(script, "Hi would you be interested in some of my fine candles");

		String questOption = "Have you got any black candles?";
		if (player.getQuestStage(Quests.MERLINS_CRYSTAL) == 3) {
			options.add(questOption);
		}

		String optionYes = "Yes please";
		options.add(optionYes);

		options.add("No thankyou");

		String optionCape = "No but I am interested in your cape";
		if (Functions.config(script).WANT_CUSTOM_SPRITES) {
			options.add(optionCape);
		}

		String[] finalOptions = new String[options.size()];
		int option = multi(script, options.toArray(finalOptions));

		if (option == -1) return;
		if (options.get(option).equalsIgnoreCase(questOption)) {
			npcsay(script, "Black candles hmm?",
				"It's very bad luck to make black candles");
			say(script, "I can pay well for one");
			npcsay(script, "I still dunno",
				"Tell you what, I'll supply with you with a black candle",
				"If you can bring me a bucket full of wax");
			player.getCache().store("candlemaker", true);
		} else if (options.get(option).equalsIgnoreCase(optionYes)) {
			player.setAccessingShop(shop);
			ActionSender.showShop(player, shop);
		} else if (Functions.config(script).WANT_CUSTOM_SPRITES && options.get(option).equalsIgnoreCase(optionCape)) {
			npcsay(script, "This is a Firemaking cape",
				"It helps me light fires that stay burning for a very long time");
			if (player.getSkills().getMaxStat(Skill.FIREMAKING.id()) >= 99) {
				npcsay(script, "Would you like one?",
					"Only 99,000 coins");
				if (multi(script, "Yes please", "No thankyou") == 0) {
					if (ifheld(script, ItemId.COINS.id(), 99000)) {
						remove(script, ItemId.COINS.id(), 99000);
						give(script, ItemId.FIREMAKING_CAPE.id(), 1);
						mes(script, "You exchange your coins for a Firemaking cape");
						delay(script, 3);
						say(script, "Thank you!");
						npcsay(script, "You're welcome",
							"Come back if you need any candles");
					} else {
						say(script, "I'll come back later though",
							"I don't have enough coins right now");
					}
				}
			}
		}
	}
}

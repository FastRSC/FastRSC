package fastrsc.content.plugins.authentic.npcs.portsarim;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.AbstractShop;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class WydinsGrocery extends AbstractShop implements OpBoundTrigger {

	private Shop shop = null;

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return n.getID() == NpcId.WYDIN.id();
	}

	@Override
	public boolean blockOpBound(final Player player, final GameObject obj,
								final Integer click) {
		return obj.getID() == 47 && obj.getX() == 277 && obj.getY() == 658;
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

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		boolean newStore = player.getCache().hasKey("job_wydin")
			|| player.getQuestStage(Quests.PIRATES_TREASURE) >= 2
			|| player.getQuestStage(Quests.PIRATES_TREASURE) == -1;

		int option;

		if (!newStore) {
			npcsay(script, player, n, "Welcome to my foodstore",
				"Would you like to buy anything");

			option = multi(script, player, n, false, //do not send over
				"yes please", "No thankyou", "what can you recommend?");
			switch (option) {
				case 0:
					say(script, player, n, "Yes please");
					player.setAccessingShop(getShop(player.getWorld()));
					ActionSender.showShop(player, getShop(player.getWorld()));
					break;
				case 2:
					say(script, player, n, "What can you recommend?");
					npcsay(script, player, n, "We have this really exotic fruit",
						"All the way from Karamja", "It's called a banana");
					break;
			}
		} else {
			npcsay(script, player, n, "Is it nice and tidy round the back now");
			option = multi(script, player, n, false, //do not send over
				"Yes, can I work out front now?", "Yes, are you going to pay me yet?",
				"No it's a complete mess", "Can I buy something please?");
			if (option == 0) {
				say(script, player, n, "Yes, can I work out front now?");
				npcsay(script, player, n, "No I'm the one who works here");
			} else if (option == 1) {
				say(script, player, n, "Yes, are you going to pay me yet?");
				npcsay(script, player, n, "Umm no not yet");
			} else if (option == 2) {
				say(script, player, n, "No it's a complete mess");
				npcsay(script, player, n, "Ah well, It'll give you something to do won't it");
			} else if (option == 3) {
				say(script, player, n, "Can I buy something please");
				npcsay(script, player, n, "Yes Ok");
				player.setAccessingShop(getShop(player.getWorld()));
				ActionSender.showShop(player, getShop(player.getWorld()));
			}
		}

	}

	public Shop getShop(World world) {
		if(shop == null) {
			shop = (world.getServer().getConfig().BASED_CONFIG_DATA >= 28 ?
				new Shop(false, 12500, 100, 70, 1, new Item(ItemId.POT_OF_FLOUR.id(),
					3), new Item(ItemId.RAW_CHICKEN.id(), 1), new Item(ItemId.CABBAGE.id(), 3), new Item(ItemId.BANANA.id(), 3),
					new Item(ItemId.REDBERRIES.id(), 1), new Item(ItemId.BREAD.id(), 0), new Item(ItemId.CHOCOLATE_BAR.id(), 1),
					new Item(ItemId.CHEESE.id(), 3), new Item(ItemId.TOMATO.id(), 3), new Item(ItemId.POTATO.id(), 1)) :
				new Shop(false, 12500, 100, 70, 1, new Item(ItemId.POT_OF_FLOUR.id(),
					1), new Item(ItemId.RAW_CHICKEN.id(), 1), new Item(ItemId.CABBAGE.id(), 3), new Item(ItemId.BANANA.id(), 3),
					new Item(ItemId.REDBERRIES.id(), 1), new Item(ItemId.BREAD.id(), 0), new Item(ItemId.CHOCOLATE_BAR.id(), 1),
					new Item(ItemId.CHEESE.id(), 3), new Item(ItemId.TOMATO.id(), 3), new Item(ItemId.POTATO.id(), 1)));
		}
		return shop;
	}

	@Override
	public void onOpBound(Script script, final Player player, final GameObject obj, final Integer click) {
		if (obj.getID() == 47 && obj.getX() == 277 && obj.getY() == 658) {
			final Npc n = player.getWorld().getNpcById(NpcId.WYDIN.id());

			if (n != null && !player.getCache().hasKey("job_wydin")) {
				npcsay(script, player, n, "Heh you can't go in there",
					"Only employees of the grocery store can go in");

				int option = multi(script, player, n, false, //do not send over
					"Well can I get a job here?", "Sorry I didn't realise");
				if (option == 0) {
					say(script, player, n, "Can I get a job here?");
					npcsay(script, player, n, "Well you're keen I'll give you that",
						"Ok I'll give you a go",
						"Have you got your own apron?");
					if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.WHITE_APRON.id())) {
						say(script, player, n, "Yes I have one right here");
						npcsay(script, player, n,
							"Wow you are well prepared, you're hired",
							"Go through to the back and tidy up for me please");
						player.getCache().store("job_wydin", true);
					} else {
						say(script, player, n, "No");
						npcsay(script, player, n,
							"Well you can't work here unless you have an apron",
							"Health and safety regulations, you understand");
					}
				} else if (option == 1) {
					say(script, player, n, "Sorry I didn't realise");
				}
			} else {
				if (!player.getCarriedItems().getEquipment().hasEquipped(ItemId.WHITE_APRON.id())) {
					npcsay(script, player, n, "Can you put your apron on before going in there please");
				} else {
					if (player.getX() < 277) {
						doDoor(obj, player);
						player.teleport(277, 658, false);
					} else {
						doDoor(obj, player);
						player.teleport(276, 658, false);
					}
				}
			}
		}
	}
}

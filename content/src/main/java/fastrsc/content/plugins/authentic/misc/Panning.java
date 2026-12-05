package fastrsc.content.plugins.authentic.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Panning implements OpLocTrigger, UseLocTrigger, UseNpcTrigger, OpInvTrigger {

	private static int PANNING_POINT = 1058;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == PANNING_POINT;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == PANNING_POINT) {
			player.message("If I had a panning tray I could pan here");
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == PANNING_POINT;
	}

	private boolean handlePanning(Script script, GameObject obj, Item item, Player player) {
		if (!player.getCache().hasKey("unlocked_panning")) {
			return false;
		}
		thinkbubble(script, new Item(ItemId.PANNING_TRAY.id()));
		player.playSound("mix");
		player.playerServerMessage(MessageType.QUEST, "You scrape the tray along the bottom");
		mes(script, "You swirl away the excess water");
		delay(script, 3);
		thinkbubble(script, new Item(ItemId.PANNING_TRAY_FULL.id()));
		player.playerServerMessage(MessageType.QUEST, "You lift the full tray from the water");
		// The tray may be gone by the end of the swirl, a deliberate deviation (design §2, U179).
		if (player.getCarriedItems().remove(new Item(ItemId.PANNING_TRAY.id())) == -1) return false;
		var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.PANNING_TRAY_FULL.id()));
		player.incExp(Skill.MINING.id(), 20, true);
		return false;
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == PANNING_POINT) {
			if (item.getCatalogId() == ItemId.PANNING_TRAY.id()) {
				// a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 8 tiles, as the
				// recordings show; upstream's takes the last in view order within 14 (`Panning.java:61`).
				Npc guide = lowestnearvisnpc(script, player, NpcId.DIGSITE_GUIDE.id(), 8);
				if (guide != null) {
					// NOT SURE? if(p.getQuestStage(Quests.DIGSITE) < 2) {
					if (!player.getCache().hasKey("unlocked_panning")) {
						npcsay(script, player, guide, "Hey! you can't pan yet!");
						say(script, player, guide, "Why not ?");
						npcsay(script, player, guide, "We do not allow the uninvited to pan here");
						int menu = multi(script, player, guide,
							"Okay, forget it",
							"So how do I become invited then ?");
						if (menu == 0) {
							npcsay(script, player, guide, "You can of course use this place when you know what you are doing");
						} else if (menu == 1) {
							npcsay(script, player, guide, "I'm not supposed to let people pan here",
								"Unless they have permission from the authorities first",
								"Mind you I could let you have a go...",
								"If you're willing to do me a favour");
							say(script, player, guide, "What's that ?");
							npcsay(script, player, guide, "Well...to be honest...",
								"What I would really like...",
								"Is a nice cup of tea !");
							say(script, player, guide, "Tea !?");
							npcsay(script, player, guide, "Absolutely, I'm parched !",
								"If you could bring me one of those...",
								"I would be more than willing to let you pan here");
						}
					} else {
						handlePanning(script, obj, item, player);
					}
				}
			} else if (item.getCatalogId() == ItemId.PANNING_TRAY_FULL.id()) {
				player.playerServerMessage(MessageType.QUEST, "This panning tray already contains something");
			} else if (item.getCatalogId() == ItemId.PANNING_TRAY_GOLD_NUGGET.id()) {
				player.playerServerMessage(MessageType.QUEST, "This panning tray already contains gold");
			}
		}
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.DIGSITE_GUIDE.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		if (npc.getID() == NpcId.DIGSITE_GUIDE.id()) {
			if (item.getCatalogId() == ItemId.PANNING_TRAY.id()) {
				player.message("You give the panning tray to the guide");
				npcsay(script, player, npc, "Yes, this is a panning tray...");
			}
			if (item.getCatalogId() == ItemId.PANNING_TRAY_FULL.id()) {
				player.message("You give the full panning tray to the guide");
				npcsay(script, player, npc, "This is no good to me",
					"I don't deal with finds");
			}
			if (item.getCatalogId() == ItemId.PANNING_TRAY_GOLD_NUGGET.id()) {
				player.message("You give the full panning tray to the guide");
				npcsay(script, player, npc, "I am afraid I don't deal with finds",
					"That's not my job");
			}
			if (item.getCatalogId() == ItemId.CUP_OF_TEA.id()) {
				if (player.getCache().hasKey("unlocked_panning")) {
					npcsay(script, player, npc, "No thanks, I've had enough!");
				} else {
					npcsay(script, player, npc, "Ah! Lovely!",
						"You can't beat a good cuppa...",
						"You're free to pan all you want");
					say(script, player, npc, "Thanks");
					// The tea may be gone by the end of the talk, a deliberate deviation (design §2, U182).
					if (player.getCarriedItems().remove(new Item(ItemId.CUP_OF_TEA.id())) == -1) return;
					player.getCache().store("unlocked_panning", true);
				}
			}
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.PANNING_TRAY.id() || item.getCatalogId() == ItemId.PANNING_TRAY_FULL.id() || item.getCatalogId() == ItemId.PANNING_TRAY_GOLD_NUGGET.id();
	}


	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() == ItemId.PANNING_TRAY.id()) {
			player.playerServerMessage(MessageType.QUEST, "You search the contents of the tray");
			say(script, player, null, "Err, why am I searching an empty tray ?");
		} else if (item.getCatalogId() == ItemId.PANNING_TRAY_FULL.id()) {
			mes(script, "You search the contents of the tray...");
			delay(script, 3);
			int randomNumber = DataConversions.random(script, 0, 100);
			int addItem = -1;
			int addAmount = 1;
			if (randomNumber < 40) { // 40%
				addItem = -1;
			} else if (randomNumber < 50) { // 10%
				addItem = ItemId.UNCUT_OPAL.id();
			} else if (randomNumber < 60) { // 10%
				addItem = ItemId.UNCUT_JADE.id();
			} else if (randomNumber < 70) { // 10%
				addItem = ItemId.COINS.id();
				int[] randomCoins = {1, 2, 5, 10};
				addAmount = randomCoins[DataConversions.random(script, 0, (randomCoins.length - 1))];
			} else if (randomNumber < 80) { // 10%
				addItem = ItemId.ROCK_SAMPLE_ORANGE.id();
			} else if (randomNumber < 90) { // 10%
				addItem = ItemId.GOLD_NUGGETS.id();
			} else if (randomNumber < 100) { // 10%
				addItem = ItemId.UNCUT_SAPPHIRE.id();
			}
			// The full tray may be gone by the end of the search, a deliberate deviation (design §2, U179).
			if (player.getCarriedItems().remove(new Item(ItemId.PANNING_TRAY_FULL.id())) == -1) return;
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.PANNING_TRAY.id()));
			if (addItem != -1) {
				if (addItem == ItemId.COINS.id()) {
					player.playerServerMessage(MessageType.QUEST, "You find some coins within the mud");
				} else if (addItem == ItemId.ROCK_SAMPLE_ORANGE.id()) {
					player.playerServerMessage(MessageType.QUEST, "You find a rock sample covered in mud");
				} else if (addItem == ItemId.UNCUT_OPAL.id() || addItem == ItemId.UNCUT_JADE.id() || addItem == ItemId.UNCUT_SAPPHIRE.id()) {
					player.playerServerMessage(MessageType.QUEST, "You find a gem within the mud!");
				} else if (addItem == ItemId.PANNING_TRAY_GOLD_NUGGET.id()) {
					player.playerServerMessage(MessageType.QUEST, "You find some gold nuggets within the mud!");
				}
				give(player, addItem, addAmount);
			} else {
				player.playerServerMessage(MessageType.QUEST, "The tray contains only plain mud");
			}
		} else if (item.getCatalogId() == ItemId.PANNING_TRAY_GOLD_NUGGET.id()) {
			// The tray's removal is read, as a note's would fail; none can be, as the tray is not noteable (ItemDefinition.java:470),
			// a deliberate deviation (design §2, U179).
			if (player.getCarriedItems().remove(new Item(ItemId.PANNING_TRAY_GOLD_NUGGET.id())) == -1) return;
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.PANNING_TRAY.id()));
			give(player, ItemId.GOLD_NUGGETS.id(), 1);
			player.message("You take the gold form the panning tray");
			player.message("You have a handful of gold nuggets");
		}
	}
}

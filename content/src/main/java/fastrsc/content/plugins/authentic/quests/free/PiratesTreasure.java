package fastrsc.content.plugins.authentic.quests.free;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.*;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;


public class PiratesTreasure implements QuestInterface,
	TalkNpcTrigger, OpLocTrigger, UseLocTrigger {

	private static final int HECTORS_CHEST_OPEN = 186;
	private static final int HECTORS_CHEST_CLOSED = 187;

	@Override
	public int getQuestId() {
		return Quests.PIRATES_TREASURE;
	}

	@Override
	public String getQuestName() {
		return "Pirate's treasure";
	}

	@Override
	public int getQuestPoints() {
		return Quest.PIRATES_TREASURE.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, Player player) {
		// 2 Quest Points
		// 450 coins
		// Gold ring
		// Emerald
		give(player, ItemId.GOLD_RING.id(), 1);
		give(player, ItemId.EMERALD.id(), 1);
		give(player, ItemId.COINS.id(), 450);
		player.message("Well done you have completed the pirate treasure quest");
		final QuestReward reward = Quest.PIRATES_TREASURE.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
		player.updateQuestStage(this, -1);
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return item.getCatalogId() == ItemId.BANANA.id() && obj.getID() == 182
				|| item.getCatalogId() == ItemId.KARAMJA_RUM.id() && obj.getID() == 182
				|| item.getCatalogId() == ItemId.CHEST_KEY.id() && obj.getID() == HECTORS_CHEST_CLOSED
				|| item.getCatalogId() == ItemId.SPADE.id() && obj.getID() == 188;
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (item.getCatalogId() == ItemId.BANANA.id() && obj.getID() == 182 && obj.getY() == 711) {
			if (player.getCache().hasKey("bananas")) {
				if (player.getCache().getInt("bananas") >= 10) {
					player.message(
						"the crate is already full");
					return;
				}
				if (player.getCarriedItems().remove(item) > -1) {
					player.message(
						"you put a banana in the crate");

					player.getCache().set("bananas",
						player.getCache().getInt("bananas") + 1);
				}
			} else {
				player.message("I have no reason to do that");
			}
		} else if (item.getCatalogId() == ItemId.KARAMJA_RUM.id() && obj.getID() == 182
			&& player.getQuestStage(this) > 0) {
			if (player.getCache().hasKey("bananas")) {
				if (player.getCarriedItems().remove(item) > -1) {
					player.message(
						"You stash the rum in the crate");
					if (!player.getCache().hasKey("rum_in_crate")) {
						player.getCache().store("rum_in_crate", true);
					}
				}
			}
		} else if (item.getCatalogId() == ItemId.CHEST_KEY.id() && obj.getID() == HECTORS_CHEST_CLOSED) {
			player.message("You unlock the chest");
			player.getWorld().replaceGameObject(obj,
				new GameObject(obj.getWorld(), obj.getLocation(), HECTORS_CHEST_OPEN, obj.getDirection(),
					obj.getType()));
			player.getWorld().delayedSpawnObject(obj.getLoc(), (int) config(script).scaledGameMs(3000));
			mes(script, "All that is in the chest is a message");
			delay(script, 3);
			mes(script, "You take the message from the chest");
			delay(script, 3);
			mes(script, "It says dig just behind the south bench in the park");
			// The key taken with the last line, a deliberate deviation (design §2, U216); upstream takes it with the
			// first (PiratesTreasure.java:111). A key gone by then gives no stage; the stage comes with the key.
			if (player.getCarriedItems().remove(new Item(ItemId.CHEST_KEY.id())) == -1) return;
			player.updateQuestStage(this, 3);
			delay(script, 3);
		} else if (item.getCatalogId() == ItemId.SPADE.id() && obj.getID() == 188) { // It is authentic to not be able to activate spade to dig here. activate spade also produces no message.
			if (player.getQuestStage(this) != 3) {
				mes(script, "It seems a shame to dig up these nice flowers for no reason");
				delay(script, 3);
				return;
			}

			Npc wyson = ifnearvisnpc(script, player, NpcId.WYSON_THE_GARDENER.id(), 20);
			boolean dig = false;
			if (wyson != null) {
				wyson.getUpdateFlags().setChatMessage(new ChatMessage(wyson, "Hey leave off my flowers", player));
				delay(script, 2);
				wyson.setChasing(player);
				long start = player.getWorld().gameTime();
				while (!player.inCombat()) {
					if (player.getWorld().gameTime() - start > 2000) {
						dig = true;
						break;
					}
					delay(script);
				}
			} else {
				dig = true;
			}
			if (dig) {
				mes(script, "You dig a hole in the ground");
				delay(script, 3);
				mes(script, "You find a little bag of treasure");
				delay(script, 3);
				player.sendQuestComplete(script, this.getQuestId());
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.REDBEARD_FRANK.id() || n.getID() == NpcId.LUTHAS.id();
	}

	public void frankDialogue(Script script, Player player, Npc n, int cID) {
		switch (player.getQuestStage(this)) {
			case 0:
				npcsay(script, player, n, "Arrrh Matey");
				int choice = multi(script, player, n,
					"I'm in search of treasure", "Arrrh",
					"Do you want to trade?");
				if (choice == 0) {
					npcsay(script, player, n, "Arrrh treasure you be after eh?",
						"Well I might be able to tell you where to find some.",
						"For a price");
					say(script, player, n, "What sort of price?");
					npcsay(script, player, n,
						"Well for example if you can get me a bottle of rum",
						"Not just any rum mind",
						"I'd like some rum brewed on Karamja island",
						"There's no rum like Karamja rum");
					player.updateQuestStage(this, 1);
				} else if (choice == 1) {
					npcsay(script, player, n, "Arrrh");
				} else if (choice == 2) {
					npcsay(script, player, n, "No, I've got nothing to trade");
				}
				break;
			case 1:
				npcsay(script, player, n, "Arrrh Matey",
					"Have Ye brought some rum for yer old mate Frank");
				if (!player.getCarriedItems().hasCatalogID(ItemId.KARAMJA_RUM.id())) {
					say(script, player, n, "No not yet");
					return;
				}
				say(script, player, n, "Yes I've got some");
				// The rum may be gone by the end of the talk, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.KARAMJA_RUM.id())) == -1) return;

				mes(script, "Frank happily takes the rum");
				delay(script, 3);
				npcsay(script, player,
					n,
					"Now a deals a deal, I'll tell ye about the treasure",
					"I used to serve under a pirate captain called One Eyed Hector",
					"Hector was a very succesful pirate and became very rich",
					"but about a year ago we were boarded by the Royal Asgarnian Navy",
					"Hector was killed along with many of the crew",
					"I was one of the few to escape", "And I escaped with this");
				// The key with the line and the wait after, a deliberate deviation (design §2, U216); upstream waits
				// before it (PiratesTreasure.java:203).
				mes(script, "Frank hands you a key");
				give(player, ItemId.CHEST_KEY.id(), 1);
				player.updateQuestStage(this, 2);
				delay(script, 3);
				npcsay(script, player, n, "This is Hector's key",
					"I believe it opens his chest",
					"In his old room in the blue moon inn in Varrock",
					"With any luck his treasure will be in there");
				int menu = multi(script, player, n,
					"Ok thanks, I'll go and get it",
					"So why didn't you ever get it?");
				if (menu == 1) {
					npcsay(script, player, n, "I'm not allowed in the blue moon inn",
						"Apparently I'm a drunken trouble maker");
				}
				break;
			case 2:
				npcsay(script, player, n, "Arrrh Matey");
				if (player.getCarriedItems().hasCatalogID(ItemId.CHEST_KEY.id(), Optional.empty()) || player.getBank().hasItemId(ItemId.CHEST_KEY.id())) {
					npcsay(script, player, n, "Arrrh Matey");
					int menu1 = multi(script, player, n, "Arrrh",
						"Do you want to trade?");
					if (menu1 == 0) {
						npcsay(script, player, n, "Arrrh");
					} else if (menu1 == 1) {
						npcsay(script, player, n, "No I've got nothing to trade");
					}
				} else {
					say(script, player, n, "I seem to have lost my chest key");
					npcsay(script, player, n, "Arrr silly you", "Fortunatly I took the precaution to have another one made");
					mes(script, "Frank hands you a chest key");
					delay(script, 3);
					give(player, ItemId.CHEST_KEY.id(), 1);
				}
				break;
			case 3:
			case -1:
				npcsay(script, player, n, "Arrrh Matey");
				int menu2 = multi(script, player, n, "Arrrh",
					"Do you want to trade?");
				if (menu2 == 0) {
					npcsay(script, player, n, "Arrrh");
				} else if (menu2 == 1) {
					npcsay(script, player, n, "No I've got nothing to trade");
				}
				break;
		}
	}

	public void luthasDialogue(Script script, Player player, Npc n, int cID) {
		if (cID == -1) {
			if (!player.getCache().hasKey("bananas")) {
				npcsay(script, player, n,
					"Hello I'm Luthas, I run the banana plantation here");
				int choice = multi(script, player, n,
					"Could you offer me employment on your plantation?",
					"That customs officer is annoying isn't she?");
				if (choice == 0) {
					npcsay(script, player,
						n,
						"Yes, I can sort something out",
						"Yes there's a crate outside ready for loading up on the ship",
						"If you could fill it up with bananas",
						"I'll pay you 30 gold");
					player.getCache().set("bananas", 0);
				} else if (choice == 1) {
					luthasDialogue(script, player, n, Luthas.ANNOYING);
				}
			} else {
				if (player.getCache().getInt("bananas") >= 10) {
					say(script, player, n, "I've filled a crate with bananas");
					npcsay(script, player, n, "Well done here is your payment");
					player.message("Luthas hands you 30 coins");
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.COINS.id(), 30));
					if (player.getCache().hasKey("bananas")) {
						player.getCache().remove("bananas");
					}
					if (player.getCache().hasKey("rum_in_crate")) {
						player.getCache().remove("rum_in_crate");
					}
					if (!player.getCache().hasKey("rum_delivered")) {
						player.getCache().store("rum_delivered", true);
					}
					int choice = multi(
					script, 	player,
						n,
						"Will you pay me for another crate full?",
						"Thankyou, I'll be on my way",
						"So where are these bananas going to be delivered to?",
						"That customs officer is annoying isn't she?");
					if (choice == 0) {
						player.getCache().set("bananas", 0);
						npcsay(script, player,
							n,
							"Yes certainly",
							"If you go outside you should see the old crate has been loaded on to the ship",
							"and there is another empty crate in it's place");
					} else if (choice == 2) {
						npcsay(script, player, n,
							"I sell them to Wydin who runs a grocery store in Port Sarim");
					} else if (choice == 3) {
						luthasDialogue(script, player, n, Luthas.ANNOYING);
					}
					return;
				}
				npcsay(script, player, n, "Have you completed your task yet?");
				int choice = multi(script, player, n,
					"What did I have to do again?",
					"No, the crate isn't full yet");
				if (choice == 0) {
					npcsay(script, player,
						n,
						"There's a crate outside ready for loading up on the ship",
						"If you could fill it up with bananas",
						"I'll pay you 30 gold");
				} else if (choice == 1) {
					npcsay(script, player, n, "Well come back when it is");
				}
			}

		}
		switch (cID) {
			case Luthas.ANNOYING:
				npcsay(script, player, n, "Well I know her pretty well",
					"She doesn't cause me any trouble any more",
					"She doesn't even search my export crates any more",
					"She knows they only contain bananas");
				break;
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.LUTHAS.id()) {
			luthasDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.REDBEARD_FRANK.id()) {
			frankDialogue(script, player, n, -1);
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 182 || obj.getID() == 185;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		switch (obj.getID()) {
			case 182:
				String s = "";
				if (player.getCache().hasKey("bananas")) {
					int b = player.getCache().getInt("bananas");
					if (b == 0)
						s = "The crate is completely empty";
					else if (b < 10)
						s = "the crate is partially full of bananas";
					else
						s = "The crate is full of bananas";

				} else {
					s = "The crate is completely empty";
				}
				player.message(s);
				break;
			case 185:
				if (player.getCache().hasKey("rum_delivered") && player.getCache().getBoolean("rum_delivered")) {
					mes(script, "There are a lot of bananas in the crate");
					delay(script, 3);
					// The rum with its line and the wait after, and the banana's menu with its line,
					// a deliberate deviation (design §2, U216); upstream waits 3 before each (PiratesTreasure.java:371,
					// :376).
					mes(script, "You find your bottle of rum in amoungst the bananas");
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.KARAMJA_RUM.id()));
					player.getCache().remove("rum_delivered");
					delay(script, 3);
				}
				mes(script, "Do you want to take a banana?");
				int wantabanana = multi(script, player, "Yes", "No");
				if (wantabanana == 0) {
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BANANA.id()));
					player.playerServerMessage(MessageType.QUEST, "you take a banana");
				}
				break;
		}

	}

	class Frank {
		public static final int TREASURE = 0;
	}

	class Luthas {
		public static final int ANNOYING = 0;
	}
}

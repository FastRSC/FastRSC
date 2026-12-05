package fastrsc.content.plugins.authentic.npcs.varrock;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.minigames.ABoneToPick;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class Apothecary implements
	TalkNpcTrigger {

	final int[] potionIds = {
		ItemId.FULL_ATTACK_POTION.id(),
		ItemId.TWO_ATTACK_POTION.id(),
		ItemId.ONE_ATTACK_POTION.id(),
		ItemId.FULL_CURE_POISON_POTION.id(),
		ItemId.TWO_CURE_POISON_POTION.id(),
		ItemId.ONE_CURE_POISON_POTION.id(),
		ItemId.FULL_STRENGTH_POTION.id(),
		ItemId.THREE_STRENGTH_POTION.id(),
		ItemId.TWO_STRENGTH_POTION.id(),
		ItemId.ONE_STRENGTH_POTION.id(),
		ItemId.FULL_STAT_RESTORATION_POTION.id(),
		ItemId.TWO_STAT_RESTORATION_POTION.id(),
		ItemId.ONE_STAT_RESTORATION_POTION.id(),
		ItemId.FULL_DEFENSE_POTION.id(),
		ItemId.TWO_DEFENSE_POTION.id(),
		ItemId.ONE_DEFENSE_POTION.id(),
		ItemId.FULL_RESTORE_PRAYER_POTION.id(),
		ItemId.TWO_RESTORE_PRAYER_POTION.id(),
		ItemId.ONE_RESTORE_PRAYER_POTION.id(),
		ItemId.FULL_SUPER_ATTACK_POTION.id(),
		ItemId.TWO_SUPER_ATTACK_POTION.id(),
		ItemId.ONE_SUPER_ATTACK_POTION.id(),
		ItemId.FULL_POISON_ANTIDOTE.id(),
		ItemId.TWO_POISON_ANTIDOTE.id(),
		ItemId.ONE_POISON_ANTIDOTE.id(),
		ItemId.FULL_FISHING_POTION.id(),
		ItemId.TWO_FISHING_POTION.id(),
		ItemId.ONE_FISHING_POTION.id(),
		ItemId.FULL_SUPER_STRENGTH_POTION.id(),
		ItemId.TWO_SUPER_STRENGTH_POTION.id(),
		ItemId.ONE_SUPER_STRENGTH_POTION.id(),
		ItemId.WEAPON_POISON.id(),
		ItemId.FULL_SUPER_DEFENSE_POTION.id(),
		ItemId.TWO_SUPER_DEFENSE_POTION.id(),
		ItemId.ONE_SUPER_DEFENSE_POTION.id(),
		ItemId.FULL_RANGING_POTION.id(),
		ItemId.TWO_RANGING_POTION.id(),
		ItemId.ONE_RANGING_POTION.id(),
		ItemId.FULL_POTION_OF_ZAMORAK.id(),
		ItemId.TWO_POTION_OF_ZAMORAK.id(),
		ItemId.ONE_POTION_OF_ZAMORAK.id(),
		ItemId.FULL_RUNECRAFT_POTION.id(),
		ItemId.TWO_RUNECRAFT_POTION.id(),
		ItemId.ONE_RUNECRAFT_POTION.id(),
		ItemId.FULL_SUPER_RUNECRAFT_POTION.id(),
		ItemId.TWO_SUPER_RUNECRAFT_POTION.id(),
		ItemId.ONE_SUPER_RUNECRAFT_POTION.id(),
		ItemId.FULL_MAGIC_POTION.id(),
		ItemId.TWO_MAGIC_POTION.id(),
		ItemId.ONE_MAGIC_POTION.id(),
		ItemId.FULL_POTION_OF_SARADOMIN.id(),
		ItemId.TWO_POTION_OF_SARADOMIN.id(),
		ItemId.ONE_POTION_OF_SARADOMIN.id(),
	};

	@Override
	public void onTalkNpc(Script script, Player player, final Npc npc) {
		if (player.getQuestStage(Quests.ROMEO_N_JULIET) == 4) {
			say(script, player, npc, "Apothecary. Father Lawrence sent me",
				"I need some Cadava potion to help Romeo and Juliet");
			npcsay(script, player, npc, "Cadava potion. Its pretty nasty. And hard to make",
				"Wing of Rat, Tail of frog. Ear of snake and horn of dog",
				"I have all that, but I need some cadavaberries",
				"You will have to find them while I get the rest ready",
				"Bring them here when you have them. But be careful. They are nasty");
			player.updateQuestStage(Quests.ROMEO_N_JULIET, 5);
			return;
		} else if (player.getQuestStage(Quests.ROMEO_N_JULIET) == 5) {
			if (!player.getCarriedItems().hasCatalogID(ItemId.CADAVABERRIES.id())) {
				npcsay(script, player, npc, "Keep searching for the berries",
					"They are needed for the potion");
			} else {
				npcsay(script, player, npc, "Well done. You have the berries");
				mes(script, "You hand over the berries");
				delay(script, 3);
				// The berries may be gone by the end of the wait, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.CADAVABERRIES.id())) == -1) return;
				player.message("Which the apothecary shakes up in vial of strange liquid");
				npcsay(script, player, npc, "Here is what you need");
				player.message("The apothecary gives you a Cadava potion");
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.CADAVA.id()));
				player.updateQuestStage(Quests.ROMEO_N_JULIET, 6);
			}
			return;
		}
		npcsay(script, player, npc, "I am the apothecary", "I have potions to brew. Do you need anything specific?");

		/*if (!getServer().getConfig().WANT_EXPERIENCE_ELIXIRS)
			option = showMenu(p, n, "Can you make a strength potion?",
				"Do you know a potion to make hair fall out?",
				"Have you got any good potions to give way?");
		else
			option = showMenu(p, n, "Can you make a strength potion?",
				"Do you know a potion to make hair fall out?",
				"Have you got any good potions to give way?",
				"Do you have any experience elixir?");*/

		// Disabled experience elixir due to not being functional at this time

		ArrayList<String> options = new ArrayList<String>();
		options.add("Can you make a strength potion?");
		options.add("Do you know a potion to make hair fall out?");
		options.add("Have you got any good potions to give way?");

		if (config(script).A_BONE_TO_PICK
			&& ABoneToPick.getStage(player) == ABoneToPick.TALKED_TO_ODDENSTEIN
			&& !ifheld(player, ItemId.CHIPPED_PESTLE_AND_MORTAR.id())) {
			options.add("Can I have a pestle and mortar?");
		}

		else if (config(script).WANT_APOTHECARY_QOL && !player.getQolOptOut()) {
			options.add("Could you empty these vials?");
			options.add("Could you fill these vials with water?");
		}

		int option = multi(script, player, npc, options.toArray(new String[options.size()]));

		if (option == 0) {
			if (ifheld(player, ItemId.COINS.id(), 5)
				&& player.getCarriedItems().hasCatalogID(ItemId.LIMPWURT_ROOT.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.RED_SPIDERS_EGGS.id(), Optional.of(false))) {
				say(script, player, npc, "I have the root and spiders eggs needed to make it");
				npcsay(script, player, npc, "Well give me them and 5 gold and I'll make you your potion");
				int sub_option = multi(script, player, npc, "Yes ok", "No thanks");
				if (sub_option == 0) {
					int cointimes = player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) / 5;
					int roottimes = player.getCarriedItems().getInventory().countId(ItemId.LIMPWURT_ROOT.id());
					int eggtimes = player.getCarriedItems().getInventory().countId(ItemId.RED_SPIDERS_EGGS.id());
					int repeat = Math.min(cointimes, roottimes);
					repeat = Math.min(eggtimes, repeat);
					if (!player.getConfig().WANT_CUSTOM_SPRITES) {
						repeat = 1;
					}
					startbatch(script, repeat);
					batchPotion(script, player);
				}
			} else {
				npcsay(script, player, npc,
					"Yes. But the ingredients are a little hard to find",
					"If you ever get them I will make it for you. For a cost");
				say(script, player, npc, "So what are the ingredients?");
				npcsay(script, player, npc,
					"You'll need to find to find the eggs of the deadly red spider",
					"And a limpwurt root",
					"Oh and you'll have to pay me 5 coins");
				say(script, player, npc, "Ok, I'll look out for them");
			}
		} else if (option == 1) {
			npcsay(script, player, npc, "I do indeed. I gave it to my mother. That's why I now live alone");
		} else if (option == 2) {
			if (player.getCarriedItems().hasCatalogID(ItemId.POTION.id(), Optional.of(false))) {
				npcsay(script, player, npc, "Only that spot cream. Hope you enjoy it",
					"Yes, ok. Try this potion");
				give(player, ItemId.POTION.id(), 1);
			} else {
				int chance = DataConversions.random(script, 0, 2);
				if (chance < 2) {
					npcsay(script, player, npc, "Yes, ok. Try this potion");
					give(player, ItemId.POTION.id(), 1);
				} else {
					npcsay(script, player, npc, "Sorry, charity is not my strong point");
				}
			}
		} else if (option == 3 && config(script).A_BONE_TO_PICK && ABoneToPick.getStage(player) == ABoneToPick.TALKED_TO_ODDENSTEIN
			&& !ifheld(player, ItemId.CHIPPED_PESTLE_AND_MORTAR.id())) {
			ABoneToPick.apothecaryDialogue(script, player, npc);
		} else if (option == 3 && !player.getQolOptOut() && player.getConfig().WANT_CUSTOM_SPRITES) { // Empty vials
			emptyVials(script, player, npc);
		} else if (option == 4 && !player.getQolOptOut() && player.getConfig().WANT_CUSTOM_SPRITES) { // Fill with water
			fillWithWater(script, player, npc);
		}
		/* } else if (option == 3 && config().WANT_EXPERIENCE_ELIXIRS) {
			npcsay(player, n, "Yes, it's my most mysterious and special elixir",
				"It has a strange taste and sure does give you a rush",
				"I would know..",
				"I sell it for 5,000gp");
			int menu = multi(player, n, "Yes please", "No thankyou");
			if (menu == 0) {
				long lastElixir = 0;
				if (player.getCache().hasKey("buy_elixir")) {
					lastElixir = player.getCache().getLong("buy_elixir");
				}
				if (player.getWorld().wallTime() - lastElixir < 24 * 60 * 60 * 1000) {
					npcsay(player, n, "Wait.. it's you, I recently made an elixir for you",
						"I don't want to poison my customers",
						"You'll need to wait before I make you a new one");
					int time = (int) (86400 - ((player.getWorld().wallTime() - lastElixir) / 1000));
					player.message("You need to wait: " + DataConversions.getDateFromMsec(time * 1000));
					return;
				}
				if (ifheld(player, ItemId.COINS.id(), 5000)) {
					say(player, n, "I have the 5,000 gold with me");
					player.message("you give Apothecary 5,000 gold");
					player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 5000));
					mes("Apothecary: starts brewing and fixes to a elixir");
					delay(3);
					player.message("Apothecary gives you a mysterious experience elixir.");
					//TODO: Determine if elixir will be added and indexed ID if so
					//addItem(p, ItemId.EXPERIENCE_ELIXIR.id(), 1);
					player.getCache().store("buy_elixir", player.getWorld().wallTime());
				} else {
					say(player, n, "Oops, I don't have enough coins");
					npcsay(player, n, "Ok. I need my money, the ingredients are hard to find");
				}
			}
		} */
	}

	private void batchPotion(Script script, Player player) {
		if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) < 5) {
			player.message("You don't have enough coins");
			return;
		}
		if (player.getCarriedItems().getInventory().countId(ItemId.LIMPWURT_ROOT.id()) < 1
			|| player.getCarriedItems().getInventory().countId(ItemId.RED_SPIDERS_EGGS.id()) < 1) {
			player.message("You don't have all the ingredients");
			return;
		}
		player.message("You give a limpwurt root some red spiders eggs and 5 coins to the apothecary");
		var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 5));
		var _ = player.getCarriedItems().remove(new Item(ItemId.LIMPWURT_ROOT.id()));
		var _ = player.getCarriedItems().remove(new Item(ItemId.RED_SPIDERS_EGGS.id()));
		delay(script, 3);
		player.message("The Apothecary brews up a potion");
		delay(script, 4);
		player.message("The Apothecary gives you a strength potion");
		give(player, ItemId.FULL_STRENGTH_POTION.id(), 1);
		delay(script);

		// Repeat
		updatebatch(script);
		if (!ifinterrupted(script) && !isbatchcomplete(script)) {
			batchPotion(script, player);
		}
	}

	private void emptyVials(Script script, Player player, Npc npc) {
		int costPerVial = 50;

		npcsay(script, player, npc,
			"Yes, but I'll have to charge you " + costPerVial + " gold per potion for proper disposal",
			"And I can only dispose of completed potions");

		// Get all the potions the player is holding
		int vials = 0;
		for (int potion : potionIds) {
			// Counts both noted and unnoted
			vials += player.getCarriedItems().getInventory().countId(potion, Optional.empty());
		}

		if (vials <= 0) return;

		int cost = vials * costPerVial;
		int heldGp = player.getCarriedItems().getInventory().countId(ItemId.COINS.id());

		npcsay(script, player, npc,
			"Since you're holding " + vials + " potions, that will cost " + cost + " gold");

		if (heldGp >= cost) {
			npcsay(script, player, npc, "Would you like me to empty your vials for you?");
			if (multi(script, player, npc, "Yes please", "No thankyou") == 0) {
				for (int potion : potionIds) {

					// Break out if the player has no more potions or gold.
					if (vials <= 0) break;
					if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) <= 0) return;

					// Remove both noted and unnoted versions of the potion
					int notedCount = player.getCarriedItems().getInventory().countId(potion, Optional.of(true));
					int unnotedCount = player.getCarriedItems().getInventory().countId(potion, Optional.of(false));
					int totalRemoved = notedCount + unnotedCount;

					// Break out if they don't have any of this potion
					if (totalRemoved == 0)
						continue;
					// The gold may be short by the end of the menu, a deliberate deviation (design §2, U179).
					if (!ifheld(player, ItemId.COINS.id(), totalRemoved * costPerVial)) return;

					if (notedCount > 0) {
						var _ = player.getCarriedItems().remove(new Item(potion, notedCount, true));
					}

					if (unnotedCount > 0) {
						for (int i = 0; i < unnotedCount; ++i) {
							var _ = player.getCarriedItems().remove(new Item(potion, 1, false));
						}
					}

					// Subtract form the total
					vials -= totalRemoved;

					// Subtract gp
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), totalRemoved * costPerVial));

					// Give vials
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.EMPTY_VIAL.id(), totalRemoved, true));
				}
				mes(script, "You hand the potions and gold to the apothecary");
				delay(script, 3);
				mes(script, "He takes the potions and empties the contents into a large container");
				delay(script, 3);
				mes(script, "He hands you the newly-emptied vials");
				delay(script, 3);
				npcsay(script, player, npc, "There you are");
			}
		} else {
			npcsay(script, player, npc,
				"Unfortunately, it looks like you don't have enough gold to cover the costs",
				"Feel free to come back when you have more gold or less potions");
		}
	}

	private void fillWithWater(Script script, Player player, Npc npc) {
		int costPerVial = 50;
		npcsay(script, player, npc, "Yes, but I'll have to charge you "
			+ costPerVial + " gold per vial to cover my water bill");

		// Get all the vials the player is holding
		int notedCount = player.getCarriedItems().getInventory().countId(ItemId.EMPTY_VIAL.id(), Optional.of(true));
		int unnotedCount = player.getCarriedItems().getInventory().countId(ItemId.EMPTY_VIAL.id(), Optional.of(false));
		int totalVials = notedCount + unnotedCount;

		if (totalVials <= 0) return;

		int cost = totalVials * costPerVial;
		int heldGp = player.getCarriedItems().getInventory().countId(ItemId.COINS.id());

		npcsay(script, player, npc,
			"Since you're holding " + totalVials + " vials, that will cost " + cost + " gold");

		if (heldGp >= cost) {
			npcsay(script, player, npc, "Would you like me to fill your vials for you?");
			if (multi(script, player, npc, "Yes please", "No thank you") == 0) {
				// The vials or the gold may be short by the end of the menu, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().getInventory().countId(ItemId.EMPTY_VIAL.id(), Optional.of(true)) < notedCount
					|| !ifheld(player, ItemId.EMPTY_VIAL.id(), unnotedCount)
					|| !ifheld(player, ItemId.COINS.id(), totalVials * costPerVial)) return;
				// Remove both noted and unnoted versions of the vials
				if (notedCount > 0) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.EMPTY_VIAL.id(), notedCount, true));
				}

				if (unnotedCount > 0) {
					for (int i = 0; i < unnotedCount; ++i) {
						var _ = player.getCarriedItems().remove(new Item(ItemId.EMPTY_VIAL.id(), 1, false));
					}
				}

				// Subtract gp
				var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), totalVials * costPerVial));

				// Give vials
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.VIAL.id(), totalVials, true));

				// Let player know stuff happened
				mes(script, "You hand the vials and gold to the apothecary");
				delay(script, 3);
				mes(script, "He takes the vials and fills them with water");
				delay(script, 3);
				mes(script, "He hands you the newly-filled vials");
				delay(script, 3);
				npcsay(script, player, npc, "There you are");
			}
		} else {
			npcsay(script, player, npc,
				"Unfortunately, it looks like you don't have enough gold to cover the costs",
				"Feel free to come back when you have more gold or less vials");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.APOTHECARY.id();
	}
}

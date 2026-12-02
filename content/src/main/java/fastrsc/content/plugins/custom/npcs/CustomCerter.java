package fastrsc.content.plugins.custom.npcs;

import fastrsc.content.api.constants.IronmanMode;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.authentic.npcs.Certer;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.ArrayList;
import java.util.Map;

import static fastrsc.content.api.plugins.Functions.config;
import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

/**
 * This file is used to handle any NPCs that will handle non-authentic certing
 */
public class CustomCerter implements TalkNpcTrigger {

	final int[] customCerters = new int[]{NpcId.MORTIMER.id(), NpcId.RANDOLPH.id()};
	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		// Relevant information
		final String npcName = npc.getDef().getName();
		int[] itemsCerted = Certer.certerTable.get(npc.getID());

		npcsay(script, "Hello I'm " + npcName, "Welcome to my certificate stall");

		final ArrayList<String> options = new ArrayList<String>();
		if (!player.getCertOptOut()) {
			options.add("I'd like to certificate some things please");
		}
		options.add("I'd like to change some certificates for items please");
		options.add("What things do you certificate?");

		// Specific to these NPCs. Perhaps future quest???
		if (npc.getID() == NpcId.MORTIMER.id() || npc.getID() == NpcId.RANDOLPH.id()) {
			options.add("Who are you?");
		}

		int option = multi(script, options.toArray(new String[0]));
		if (option == -1) return;
		if (player.getCertOptOut()) {
			++option;
		}

		switch (option) {
			case 0: // Cert things
				if (itemsCerted == null) {
					npcsay(script, "Sorry, I can't help you with that right now");
					return;
				}
				cert(script, player, npc, itemsCerted);
				break;
			case 1: // Uncert things
				if (itemsCerted == null) {
					npcsay(script, "Sorry, I can't help you with that right now");
					return;
				}
				uncert(script, player, npc, itemsCerted);
				break;
			case 2: // What things do you cert
				if (npc.getID() == NpcId.MORTIMER.id()) {
					npcsay(script, "I can certificate rune stone",
						"stat restoration potions",
						"cure poison potions",
						"and poison antidotes");
				} else if (npc.getID() == NpcId.RANDOLPH.id()) {
					npcsay(script, "I specialize in certificating rare seafood",
						"Specifically giant carp",
						"lava eels",
						"manta rays",
						"and sea turtles");
				}
				break;
			case 3: // Who are you?
				npcsay(script, "Why, my brother and I used to be the wealthiest men in the city!",
					"We practically owned the auction house",
					"Until we were double crossed by that scoundrel Valentine",
					"But mark my words, we'll be back!",
					"You've not yet heard the last of Randolph and Mortimer!");
				break;
		}
	}

	private ArrayList<String> getCertableItemNames(Player player, int[] itemsCerted) {
		ArrayList<String> certableItemNames = new ArrayList<String>();

		for (int item : itemsCerted) {
			certableItemNames.add((new Item(item).getDef(player.getWorld()).getName()));
		}

		return certableItemNames;
	}

	private void cert(Script script, Player player, Npc npc, int[] itemsCerted) {
		ArrayList<String> certableItemNames = getCertableItemNames(player, itemsCerted);

		int itemToCert = -1;
		String itemToCertName = "";

		mes(script, "Which items would you like to certificate?");
		int choice = multi(script, false, certableItemNames.toArray(new String[0]));
		if (choice == -1) {
			return;
		}
		itemToCert = itemsCerted[choice];
		itemToCertName = certableItemNames.get(choice);


		int certId = -1;

		// Maybe maintain two maps?
		for (Map.Entry<Integer, Integer> entry : Certer.certToItemIds.entrySet()) {
			if (entry.getValue() == itemToCert) {
				certId = entry.getKey();
			}
		}

		if (certId == -1) return;

		mes(script, "How much " + itemToCertName + " would you like me to certificate?");

		int certAmountChoice;
		if (config(script).WANT_CERTER_BANK_EXCHANGE) {
			certAmountChoice = multi(script, false,
				"five", "ten", "Fifteen", "Twenty", "Twentyfive",
				"All from bank");
		} else {
			certAmountChoice = multi(script, false,
				"five", "ten", "Fifteen", "Twenty", "Twentyfive");
		}

		if (certAmountChoice == -1) return;

		if (certAmountChoice == 5 && config(script).WANT_CERTER_BANK_EXCHANGE) {
			if (player.isIronMan(IronmanMode.Ultimate.id())) {
				mes(script, "As an Ultimate Ironman, you cannot use this feature");
				return;
			}

			int certItemCount = player.getBank().countId(itemToCert);
			if (certItemCount <= 0) {
				mes(script, "You don't have any " + itemToCertName + " in your bank");
				return;
			}

			int possibleCerts = certItemCount / 5;
			if (possibleCerts <= 0) {
				mes(script, "You do not have enough " + itemToCertName + " to certificate");
				return;
			}

			int itemsToRemove = possibleCerts * 5;
			if (player.getBank().remove(itemToCert, itemsToRemove, false)) {
				give(script, certId, possibleCerts);
				mes(script, npc.getDef().getName() + " removes " + itemsToRemove + " " + itemToCertName + " from your bank");
				delay(script, 3);
				mes(script, "And hands you " + possibleCerts + " " + itemToCertName + " certificates");
				delay(script, 3);
			}
		} else {
			int certAmount = (1 + certAmountChoice) * 5;
			if (!ifheld(script, itemToCert, certAmount)) {
				mes(script, "You don't have that much " + itemToCertName);
				return;
			}

			mes(script, "You exchange your " + itemToCertName + " for certificates");
			remove(script, itemToCert, certAmount);
			give(script, certId, certAmountChoice + 1);
		}
	}

	private void uncert(Script script, Player player, Npc npc, int[] itemsCerted) {
		ArrayList<String> certableItemNames = getCertableItemNames(player, itemsCerted);

		int uncertItem = -1;
		String uncertItemName = "";

		mes(script, "Which certificates would you like to change?");
		int choice = multi(script, false, certableItemNames.toArray(new String[0]));
		if (choice == -1) {
			return;
		}
		uncertItem = itemsCerted[choice];
		uncertItemName = certableItemNames.get(choice);

		int certId = -1;

		// Maybe maintain two maps?
		for (Map.Entry<Integer, Integer> entry : Certer.certToItemIds.entrySet()) {
			if (entry.getValue() == uncertItem) {
				certId = entry.getKey();
			}
		}

		mes(script, "How many " + uncertItemName + " certificates would you like to change?");

		int certAmountChoice;
		if (config(script).WANT_CERTER_BANK_EXCHANGE) {
			certAmountChoice = multi(script, false, "One", "two", "Three", "four",
				"five", "All to bank");
		} else {
			certAmountChoice = multi(script, false, "One", "two", "Three", "four", "five");
		}

		if (certAmountChoice == -1) return;

		if (certAmountChoice == 5 && config(script).WANT_CERTER_BANK_EXCHANGE) {
			if (player.isIronMan(IronmanMode.Ultimate.id())) {
				mes(script, "As an Ultimate Ironman, you cannot use this feature");
				return;
			}

			int certsHeld = player.getCarriedItems().getInventory().countId(certId);
			if (certsHeld <= 0) {
				mes(script, "You don't have any " + uncertItemName + " certificates!");
				return;
			}

			int uncertItemAmount = certsHeld * 5;

			// Certificates whose items the bank cannot take stay in the pack, with the authentic certers' line (Certer.java:244), a deliberate deviation (design §2, U173): upstream takes them, then its bank's add refuses the items (CustomCerter.java:228-229, Bank.java:76-78).
			if (!player.getBank().canHold(new Item(uncertItem, uncertItemAmount))) {
				mes(script, "Your bank seems to be too full to exchange certificates into it at this time.");
				return;
			}
			remove(script, certId, certsHeld);
			var _ = player.getBank().add(new Item(uncertItem, uncertItemAmount));
			mes(script, "You exchange the certificates");
			delay(script, 3);
			mes(script, npc.getDef().getName() + " places " + uncertItemAmount + " " + uncertItemName + " in your bank");
			delay(script, 3);
		} else {
			int certAmount = certAmountChoice + 1;
			int uncertItemAmount = (certAmountChoice + 1) * 5;
			if (!ifheld(script, certId, certAmount)) {
				mes(script, "You don't have that many certificates!");
				return;
			}

			remove(script, certId, certAmount);
			mes(script, "You exchange your certificates for " + uncertItemName);
			give(script, uncertItem, uncertItemAmount);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return DataConversions.inArray(customCerters, npc.getID());
	}
}

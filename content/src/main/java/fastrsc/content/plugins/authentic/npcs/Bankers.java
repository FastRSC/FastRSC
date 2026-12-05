package fastrsc.content.plugins.authentic.npcs;

import fastrsc.content.api.constants.IronmanMode;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.util.rsc.MessageType;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

import java.util.ArrayList;
import java.util.Collections;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Bankers implements TalkNpcTrigger, OpNpcTrigger, UseNpcTrigger {
	private static final Logger LOGGER = LogManager.getLogger(Bankers.class);
	public static int[] BANKERS = {NpcId.BANKER.id(), NpcId.FAIRY_BANKER.id(), NpcId.BANKER_ALKHARID.id(),
		NpcId.GNOME_BANKER.id(), NpcId.JUNGLE_BANKER.id()};

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		if (inArray(npc.getID(), BANKERS)) {
			return true;
		}
		return false;
	}

	@Override
	public void onTalkNpc(Script script, Player player, final Npc npc) {
		if (npc.getID() == NpcId.GNOME_BANKER.id()) {
			say(script, player, npc, "hello");
			npcsay(script, player, npc, player.getText("BankersGnomeBankerGoodDay"));
		} else {
			npcsay(script, player, npc, "Good day" + (npc.getID() == NpcId.JUNGLE_BANKER.id() ? " Bwana" : "") + ", how may I help you?");
		}

		int menu;

		if (config(script).SPAWN_AUCTION_NPCS && player.getBankPinOption())
			menu = multi(script, player, npc,
				"I'd like to access my bank account please",
				"What is this place?",
				"I'd like to inquire about bank pins",
				"I'd like to collect my items from auction");
		else if (player.getBankPinOption())
			menu = multi(script, player, npc,
				"I'd like to access my bank account please",
				"What is this place?",
				"I'd like to inquire about bank pins");
		else if (config(script).SPAWN_AUCTION_NPCS)
			menu = multi(script, player, npc,
				"I'd like to access my bank account please",
				"What is this place?",
				"I'd like to collect my items from auction");
		else
			menu = multi(script, player, npc,
				"I'd like to access my bank account please",
				"What is this place?");

		if (menu == 0) {
			if (player.isIronMan(IronmanMode.Ultimate.id())) {
				player.message("As an Ultimate Ironman, you cannot use the bank.");
				return;
			}

			// bankers outside of bank should not allow you to open bank.
			if (!npc.getLocation().isInBank(config(script).BASED_MAP_DATA)) {
				npc.walkToRespawn(); // not known to be authentic.
				return;
			}

			if(validatebankpin(script, player, npc)) {
				if (npc.getID() == NpcId.GNOME_BANKER.id()) {
					npcsay(script, player, npc, player.getText("BankersGnomeBankerAbsolutely"));
				} else {
					npcsay(script, player, npc, player.getText("BankersRegularCertainly"));
				}

				if (!config(script).COIN_BANK && player.getClientLimitations().supportsItemBank) {
					player.setAccessingBank(true);
					ActionSender.showBank(player);
				} else {
					showCoinBank(script, player, npc);
				}
			}
		} else if (menu == 1) {
			if (npc.getID() == NpcId.GNOME_BANKER.id()) {
				npcsay(script, player, npc, "well it's the tree gnome bank off course", "a lot of custom passes through here",
					"so a bank is essential in encouraging visitors");
			} else {
				boolean isBankOfVarrock = config(script).COIN_BANK || player.getClientVersion() < 119;
				if (isBankOfVarrock) {
					npcsay(script, player, npc, "This is the bank of Varrock");
				} else {
					npcsay(script, player, npc, "This is a branch of the bank of Runescape", "We have branches in many towns");
				}
				ArrayList<String> options = new ArrayList<>();
				options.add("And what do you do?");
				if (!isBankOfVarrock) {
					options.add("Didn't you used to be called the bank of Varrock");
				}
				String[] finalOptions = new String[options.size()];
				int branchMenu = multi(script, player, npc, false, //do not send over
					options.toArray(finalOptions));
				if (branchMenu == 0) {
					say(script, player, npc, "And what do you do?");
					if (!config(script).COIN_BANK && player.getClientLimitations().supportsItemBank) {
						npcsay(script, player, npc, "We will look after your items and money for you",
							"So leave your valuables with us if you want to keep them safe");
					} else {
						npcsay(script, player, npc, "We will look after your money for you",
							"So leave your valuable with us if you want to keep it safe");
					}
				} else if (branchMenu == 1 && !isBankOfVarrock) {
					say(script, player, npc, "Didn't you used to be called the bank of Varrock?");
					npcsay(script, player, npc, "Yes we did, but people kept on coming into our branches outside of varrock",
						"And telling us our signs were wrong",
						"As if we didn't know what town we were in or something!");
				}
			}
		} else if (menu == 2 && player.getBankPinOption()) {
			int bankPinMenu;
			if (config(script).WANT_CUSTOM_SPRITES || player.getBankPinOptIn()) {
				bankPinMenu = multi(script, player, "Set a bank pin", "Change bank pin", "Delete bank pin");
			} else {
				bankPinMenu = multi(script, player, "Set a bank pin", "Change bank pin", "Delete bank pin", "Can you please never mention bank pins to me again?");
			}
			if (bankPinMenu == 0) {
				if (!player.isUsingCustomClient()) {
					npcsay(script, player, npc, "ok but i have to warn you that this is going to be pretty annoying.");
				}
				var _ = setbankpin(script, player, npc);
			} else if (bankPinMenu == 1) {
				var _ = changebankpin(script, player, npc);
			} else if (bankPinMenu == 2) {
				var _ = removebankpin(script, player, npc);
			} else if (bankPinMenu == 3 && !config(script).WANT_CUSTOM_SPRITES && !player.getBankPinOptIn()) {
				if (bankpinoptout(script, player, npc, true)) {
					player.playerServerMessage(MessageType.QUEST, "You have successfully opted out of even THE MENTION of a bank pin.");
				}
			}
		} else if ((menu == 2 || menu == 3) && config(script).SPAWN_AUCTION_NPCS) {
			if(validatebankpin(script, player, npc)) {
				player.getWorld().getMarket().addPlayerCollectItemsTask(player);
			}
		}
	}

	@Override
	public void onOpNpc(Script script, Player player, Npc n, String command) {
		if (inArray(n.getID(), BANKERS)) {
			Npc banker = player.getWorld().getNpc(n.getID(),
				player.getX() - 2, player.getX() + 2,
				player.getY() - 2, player.getY() + 2);
			if (banker == null) return;
			if (command.equalsIgnoreCase("Bank") && config(script).RIGHT_CLICK_BANK) {
				if (!player.getQolOptOut()) {
					quickFeature(script, n, player, false);
				} else {
					player.playerServerMessage(MessageType.QUEST, "Right click banking is a QoL feature which you are opted out of.");
					player.playerServerMessage(MessageType.QUEST, "Consider using an original RSC client so that you don't see the option.");
				}
			} else if (command.equalsIgnoreCase("Collect") && config(script).SPAWN_AUCTION_NPCS) {
				quickFeature(script, n, player, true);
			}
		}
	}

	@Override
	public boolean blockOpNpc(Player player, Npc n, String command) {
		if (inArray(n.getID(), BANKERS) && command.equalsIgnoreCase("Bank")) {
			return true;
		}
		if (inArray(n.getID(), BANKERS) && command.equalsIgnoreCase("Collect")) {
			return true;
		}
		return false;
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return (!player.isUsingCustomClient() && inArray(npc.getID(), BANKERS) && item.getNoted())
			|| (inArray(npc.getID(), BANKERS) && player.getWorld().getServer().getConfig().RIGHT_CLICK_BANK
				&& !item.getDef(player.getWorld()).getName().toLowerCase().endsWith("cracker"))
			|| (inArray(npc.getID(), BANKERS) && item.getDef(player.getWorld()).getName().toLowerCase().contains("key"));
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		if (item.getNoted() && !player.isUsingCustomClient()) {
			npcsay(script, player, npc, "Is that a Shantay pass?");
			npcsay(script, player, npc, "What do you want me to do with this?");
			say(script, player, npc, "Yeah it is, but look at the back.");
			delay(script, 1);
			player.playerServerMessage(MessageType.QUEST, "The Banker flips the paper over to examine the other side.");
			delay(script, 4);
			npcsay(script, player, npc, String.format("Ohhh, it's %d noted %s", item.getAmount(), item.getDef(player.getWorld()).getName()));
			npcsay(script, player, npc, "I can take these from you.");
			say(script, player, npc, "Thankyou");

			if (player.getBank().canHold(item)) {
				if (player.getCarriedItems().remove(item) > -1) {
					if (player.getBank().add(item, false)) {
						player.playerServerMessage(MessageType.QUEST, "The "
							+ item.getAmount() + " "
							+ item.getDef(player.getWorld()).getName()
							+ String.format(" %s added to your bank", item.getAmount() == 1 ? "is" : "are"));
					} else {
						npcsay(script, player, npc, "...");
						npcsay(script, player, npc, "actually nevermind. idk what happened but i can't do it right now.");
						say(script, player, npc, "ok i understand. can I have my stuff back?");
						npcsay(script, player, npc, "of course");
						var _ = player.getCarriedItems().getInventory().add(item);
					}
				}
			} else {
				npcsay(script, player, npc, "actually nevermind. Sorry, but you just don't have room for this right now.");
				delay(script, 1);
				player.playerServerMessage(MessageType.QUEST, "Your bank seems to be too full to deposit these notes at this time.");
			}
		} else if (item.getDef(player.getWorld()).getName().toLowerCase().contains("key") && player.getBankPinOptOut()) {
			if (!npc.getDef().getName().toLowerCase().contains("gundai")) {
				player.playerServerMessage(MessageType.QUEST, "There is a twinkle in the banker's eye");
				delay(script, 3);
				npcsay(script, player, npc, "Ah, you want to re-enable bank pins!");
				npcsay(script, player, npc, "I knew you had good common sense!");
				npcsay(script, player, npc, "We're very glad at the Bank of Runescape to offer this enhanced security feature to you.");
			}
			player.getCache().remove("bankpin_optout");
			if (!player.getBankPinOptOut()) {
				player.playerServerMessage(MessageType.QUEST, "You can now talk to the banker about bank pins again!");
			} else {
				player.playerServerMessage(MessageType.QUEST, "Something went wrong opting-in to bankpins.");
				player.playerServerMessage(MessageType.QUEST, "Please try opting-in again.");
			}
		} else if (player.getWorld().getServer().getConfig().RIGHT_CLICK_BANK) {
			if (!player.getQolOptOut()) {
				quickFeature(script, npc, player, false);
			} else {
				player.playerServerMessage(MessageType.QUEST, "Using an item on a banker to open the bank is a QoL feature which you are opted out of.");
			}
		}
	}

	private void quickFeature(Script script, Npc npc, Player player, boolean auction) {
		if (player.isIronMan(IronmanMode.Ultimate.id())) {
			player.message("As an Ultimate Ironman, you cannot use the bank.");
			return;
		}

		if(validatebankpin(script, player, npc)) {
			if (auction) {
				player.getWorld().getMarket().addPlayerCollectItemsTask(player);
			} else {
				player.setAccessingBank(true);
				ActionSender.showBank(player);
			}
		}
	}

	private void showCoinBank(Script script, Player player, Npc npc) {
		// Transaction Menu
		int transactionType = transactionMenu(script, player, npc);
		boolean canDoTransaction = true;
		if (transactionType == 0) {
			int maxBank = player.getBank().countId(ItemId.COINS.id());
			if (maxBank > 0) {
				player.message("How much would you like to withdraw?");
			} else {
				canDoTransaction = false;
				player.message("There are no coins in your bank");
				delay(script, 2);
			}
		} else if (transactionType == 1) {
			int maxHeld = player.getCarriedItems().getInventory().countId(ItemId.COINS.id());
			if (maxHeld > 0) {
				player.message("How much would you like to deposit?");
			} else {
				canDoTransaction = false;
				player.message("You do not have coins in your inventory");
				delay(script, 2);
			}
		}

		int amountChoice;
		int requestedAmount = 0;

		// Amount
		if (transactionType != 2 && canDoTransaction) {
			amountChoice = amountMenu(script, player, npc, transactionType);
			if (amountChoice < 0)
				return;

			final int[] possibleAmounts = new int[]{1, 10, 50, 250, 2500};
			requestedAmount = possibleAmounts[amountChoice];
		}

		// Perform transaction
		switch(transactionType) {
			case 0: // withdraw
				withdraw(script, player, npc, requestedAmount);
				break;
			case 1: // deposit
				deposit(script, player, npc, requestedAmount);
				break;
			case 2: // display balance
				balance(script, player, npc);
				break;
		}
	}

	private int transactionMenu(Script script, Player player, Npc npc) {
		ArrayList<String> options = new ArrayList<>();
		Collections.addAll(options,
			"I'd like to withdraw some gold",
			"I'd like to deposit some gold",
			"I'd like to see my banks balance");
		String[] finalOptions = new String[options.size()];

		return multi(script, player, options.toArray(finalOptions));
	}

	private int amountMenu(Script script, Player player, Npc npc, int transactionType) {
		if (transactionType == -1)
			return -1;

		ArrayList<String> options = new ArrayList<>();

		// early on there was no 1000 / 2500 option. 1000 option added in 12 June 2001, possible change to 2500 unmentioned hidden update
		// We will allow that option if world is item bank
		// per "thehate" the amounts of coin bank initially were 1/10/50
		Collections.addAll(options, "1 gp");
		switch(transactionType) {
			case 0: // withdraw
				int maxBank = player.getBank().countId(ItemId.COINS.id());
				if (maxBank >= 10) Collections.addAll(options, "10 gp");
				if (maxBank >= 50) Collections.addAll(options, "50 gp");
				if (maxBank >= 250) Collections.addAll(options, "250 gp");
				if (maxBank >= 2500 && !player.getConfig().COIN_BANK) Collections.addAll(options, "2500 gp");
				break;
			case 1: // deposit
				int maxHeld = player.getCarriedItems().getInventory().countId(ItemId.COINS.id());
				if (maxHeld >= 10) Collections.addAll(options, "10 gp");
				if (maxHeld >= 50) Collections.addAll(options, "50 gp");
				if (maxHeld >= 250) Collections.addAll(options, "250 gp");
				if (maxHeld >= 2500 && !player.getConfig().COIN_BANK) Collections.addAll(options, "2500 gp");
				break;
		}

		String[] finalOptions = new String[options.size()];

		int selection = multi(script, player, options.toArray(finalOptions));

		return selection >= 0 && selection < finalOptions.length ? selection : -1;
	}

	private void withdraw(Script script, Player player, Npc npc, int amount) {
		if (amount > 0) {
			if (player.getBank().countId(ItemId.COINS.id()) >= amount) {
				var _ = player.getBank().remove(ItemId.COINS.id(), amount, false);
				give(player, ItemId.COINS.id(), amount);
			} else {
				player.message("Sorry you don't have enough balance to complete the transaction");
			}
		}
		askAnotherTransaction(script, player, npc);
	}

	private void deposit(Script script, Player player, Npc npc, int amount) {
		if (amount > 0) {
			if (ifheld(player, ItemId.COINS.id(), amount)) {
				// Coins the bank cannot take stay in the pack, with the bank interface's line (Bank.java:569-571), a deliberate deviation (design §2, U173): upstream takes them, then its bank's add refuses them (Bankers.java:379-381, Bank.java:76-78).
				if (!player.getBank().canHold(new Item(ItemId.COINS.id(), amount))) {
					player.message("You don't have room for that in your bank");
				} else if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), amount)) != -1) {
					var _ = player.getBank().add(new Item(ItemId.COINS.id(), amount));
				}
			} else {
				player.message("Sorry you don't have enough gold to complete the transaction");
			}
		}
		askAnotherTransaction(script, player, npc);
	}

	private void balance(Script script, Player player, Npc npc) {
		player.message("Your current balance is: " + player.getBank().countId(ItemId.COINS.id()) + " gp");
		askAnotherTransaction(script, player, npc);
	}

	private void askAnotherTransaction(Script script, Player player, Npc npc) {
		player.message("Do you want to perform another transaction?");
		int response = multi(script, player, "Yes", "No");
		if (response == 0) {
			showCoinBank(script, player, npc);
		}
	}
}

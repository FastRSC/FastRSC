package fastrsc.content.plugins.authentic.minigames.mage_arena;

import fastrsc.content.api.constants.IronmanMode;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.MessageType;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Gundai implements TalkNpcTrigger, OpNpcTrigger {
	private static final Logger LOGGER = LogManager.getLogger(Gundai.class);
	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		say(script, player, n, "hello, what are you doing out here?");
		npcsay(script, player, n, "why i'm a banker, the only one around these dangerous parts");

		ArrayList<String> options = new ArrayList<>();

		String optionBank = "cool, I'd like to access my bank account please";
		options.add(optionBank);

		String optionPin = "I'd like to inquire about bank pins";
		if (player.getBankPinOption())
			options.add(optionPin);

		String optionCollect = "I'd like to collect my items from auction";
		if (config(script).SPAWN_AUCTION_NPCS)
			options.add(optionCollect);

		String optionGoodbye = "Well, now i know";
		options.add(optionGoodbye);

		String finalOptions[] = new String[options.size()];
		int option = multi(script, player, n, options.toArray(finalOptions));
		if (option == -1) return;
		if (options.get(option).equalsIgnoreCase(optionBank)) {
			if (player.isIronMan(IronmanMode.Ultimate.id())) {
				player.message("As an Ultimate Ironman, you cannot use the bank.");
				return;
			}

			// bankers outside of bank should not allow you to open bank.
			if (!n.getLocation().isInBank(config(script).BASED_MAP_DATA)) {
				n.walkToRespawn(); // not known to be authentic.
				return;
			}

			if(validatebankpin(script, player, n)) {
				npcsay(script, player, n, "no problem");
				player.setAccessingBank(true);
				ActionSender.showBank(player);
			}
		} else if (options.get(option).equalsIgnoreCase(optionPin)) {
			int menu;
			if (config(script).WANT_CUSTOM_SPRITES || player.getBankPinOptIn()) {
				menu = multi(script, player, "Set a bank pin", "Change bank pin", "Delete bank pin");
			} else {
				// WANT_BANK_PIN on a non-cabbage server
				menu = multi(script, player, "Set a bank pin", "Change bank pin", "Delete bank pin", "Can you please never mention bank pins to me again?");
			}
			if (menu == 0) {
				if (!player.isUsingCustomClient()) {
					npcsay(script, player, n, "ok but i have to warn you that this is going to be pretty annoying.");
				}
				var _ = setbankpin(script, player, n);
			} else if (menu == 1) {
				var _ = changebankpin(script, player, n);
			} else if (menu == 2) {
				var _ = removebankpin(script, player, n);
			} else if (menu == 3 && !config(script).WANT_CUSTOM_SPRITES && !player.getBankPinOptIn()) {
				if (bankpinoptout(script, player, n, false)) {
					player.playerServerMessage(MessageType.QUEST, "You have successfully opted out of even THE MENTION of a bank pin.");
				}
			}
		} else if (options.get(option).equalsIgnoreCase(optionCollect)) {
			if(validatebankpin(script, player, n)) {
				player.getWorld().getMarket().addPlayerCollectItemsTask(player);
			}
		} else if (options.get(option).equalsIgnoreCase(optionGoodbye)) {
			npcsay(script, player, n, "knowledge is power my friend");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.GUNDAI.id();
	}

	@Override
	public void onOpNpc(Script script, Player player, Npc n, String command) {
		if (n.getID() == NpcId.GUNDAI.id()) {
			Npc banker = player.getWorld().getNpc(n.getID(),
				player.getX() - 2, player.getX() + 2,
				player.getY() - 2, player.getY() + 2);
			if (banker == null) return;
			if (command.equalsIgnoreCase("Bank")) {
				quickFeature(script, n, player, false);
			} else if (config(script).SPAWN_AUCTION_NPCS && command.equalsIgnoreCase("Collect")) {
				quickFeature(script, n, player, true);
			}
		}
	}

	@Override
	public boolean blockOpNpc(Player player, Npc n, String command) {
		if (n.getID() == NpcId.GUNDAI.id() && command.equalsIgnoreCase("Bank")) {
			return true;
		}
		if (n.getID() == NpcId.GUNDAI.id() && player.getConfig().SPAWN_AUCTION_NPCS && command.equalsIgnoreCase("Collect")) {
			return true;
		}
		return false;
	}

	private void quickFeature(Script script, Npc npc, Player player, boolean auction) {
		if (player.isIronMan(IronmanMode.Ultimate.id())) {
			player.message("As an Ultimate Ironman, you cannot use the bank.");
			return;
		}

		if(validatebankpin(script, player, npc)) {
			if (config(script).SPAWN_AUCTION_NPCS && auction) {
				player.getWorld().getMarket().addPlayerCollectItemsTask(player);
			} else {
				player.setAccessingBank(true);
				ActionSender.showBank(player);
			}
		}
	}

}

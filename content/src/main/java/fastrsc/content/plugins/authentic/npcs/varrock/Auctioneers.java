package fastrsc.content.plugins.authentic.npcs.varrock;

import fastrsc.content.api.constants.IronmanMode;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.npc.NpcInteraction;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Auctioneers implements TalkNpcTrigger, OpNpcTrigger {
	private static final Logger LOGGER = LogManager.getLogger(Auctioneers.class);
	public static int AUCTIONEER = NpcId.AUCTIONEER.id();
	public static int AUCTION_CLERK = NpcId.AUCTION_CLERK.id();

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		if (npc.getID() == AUCTIONEER) {
			return true;
		}
		if (npc.getID() == AUCTION_CLERK) {
			return true;
		}
		return false;
	}

	@Override
	public void onTalkNpc(Script script, Player player, final Npc npc) {
		npcsay(script, player, npc, "Hello");
		int menu;
		if (npc.getID() == AUCTION_CLERK) {
			menu = multi(script, player, npc, "I'd like to browse the auction house", "Can you teleport me to Varrock Centre");
		} else {
			menu = multi(script, player, npc, "I'd like to browse the auction house");
		}
		if (menu == 0) {
			if (player.isIronMan(IronmanMode.Ironman.id()) || player.isIronMan(IronmanMode.Ultimate.id())
				|| player.isIronMan(IronmanMode.Hardcore.id()) || player.isIronMan(IronmanMode.Transfer.id())) {
				player.message("As an Ironman, you cannot use the Auction.");
				return;
			}
			if (player.getTotalLevel() < 100) {
				npcsay(script, player, npc, "Sorry, you don't seem trustworthy enough yet.");
				delay(script);
				mes(script, "You must have over 100 total skill to use the auction house.");
				return;
			}
			if(validatebankpin(script, player, npc)) {
				npcsay(script, player, npc, "Certainly " + (player.isMale() ? "Sir" : "Miss"));
				player.setAttribute("auctionhouse", true);
				ActionSender.sendOpenAuctionHouse(player);
			}
		} else if (menu == 1) {
			npcsay(script, player, npc, "Yes of course " + (player.isMale() ? "Sir" : "Miss"),
				"the costs is 1,000 coins");
			int tMenu = multi(script, player, npc, "Teleport me", "I'll stay here");
			if (tMenu == 0) {
				if (ifheld(player, ItemId.COINS.id(), 1000)) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 1000));
					player.teleport(133, 508);
				} else {
					player.message("You don't seem to have enough coins");
				}
			}
		}
	}

	@Override
	public boolean blockOpNpc(Player player, Npc n, String command) {
		if ((n.getID() == AUCTIONEER) && command.equalsIgnoreCase("Auction")) {
			return true;
		}
		if (n.getID() == AUCTION_CLERK && (command.equalsIgnoreCase("Teleport") || command.equalsIgnoreCase("Auction"))) {
			return true;
		}
		return false;
	}

	@Override
	public void onOpNpc(Script script, Player player, Npc n, String command) {
		if (player.getTotalLevel() < 100) {
			player.message("You must have over 100 total skill to use the auction house.");
			return;
		}
		if (n.getID() == AUCTIONEER) {
			Npc auctioneer = player.getWorld().getNpc(AUCTIONEER,
				player.getX() - 2, player.getX() + 2,
				player.getY() - 2, player.getY() + 2);
			if (auctioneer == null) return;
			if (command.equalsIgnoreCase("Auction")) {
				if (player.isIronMan(IronmanMode.Ironman.id()) || player.isIronMan(IronmanMode.Ultimate.id())
					|| player.isIronMan(IronmanMode.Hardcore.id()) || player.isIronMan(IronmanMode.Transfer.id())) {
					player.message("As an Ironman, you cannot use the Auction.");
					return;
				}
				if(validatebankpin(script, player, n)) {
					player.message("Welcome to the auction house " + (player.isMale() ? "Sir" : "Miss") + "!");
					player.setAttribute("auctionhouse", true);
					ActionSender.sendOpenAuctionHouse(player);
				}
			}
		} else if (n.getID() == AUCTION_CLERK) {
			Npc auctionClerk = player.getWorld().getNpc(AUCTION_CLERK,
				player.getX() - 2, player.getX() + 2,
				player.getY() - 2, player.getY() + 2);
			if (auctionClerk == null) return;
			if (command.equalsIgnoreCase("Auction")) {
				if (player.isIronMan(IronmanMode.Ironman.id()) || player.isIronMan(IronmanMode.Ultimate.id())
					|| player.isIronMan(IronmanMode.Hardcore.id()) || player.isIronMan(IronmanMode.Transfer.id())) {
					player.message("As an Ironman, you cannot use the Auction.");
					return;
				}
				if(validatebankpin(script, player, n)) {
					player.message("Welcome to the auction house " + (player.isMale() ? "Sir" : "Miss") + "!");
					player.setAttribute("auctionhouse", true);
					ActionSender.sendOpenAuctionHouse(player);
				}
			} else if (command.equalsIgnoreCase("Teleport")) {
				NpcInteraction interaction = NpcInteraction.NPC_TALK_TO;
				NpcInteraction.setInteractions(n, player, interaction);
				mes(script, n, "Would you like to be teleport to Varrock centre for 1000 gold?");
				delay(script, 2);
				int yesOrNo = multi(script, player, "Yes please!", "No thanks.");
				if (yesOrNo == 0) {
					if (ifheld(player, ItemId.COINS.id(), 1000)) {
						var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 1000));
						player.teleport(133, 508);
						player.message("You have been teleported to the Varrock Centre");
					} else {
						player.message("You don't seem to have enough coins");
					}
				} else if (yesOrNo == 1) {
					player.message("You decide to stay where you are located.");
				}
			}
		}
	}
}

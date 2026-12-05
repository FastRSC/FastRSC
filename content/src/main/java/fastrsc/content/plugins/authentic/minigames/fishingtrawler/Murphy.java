package fastrsc.content.plugins.authentic.minigames.fishingtrawler;

import fastrsc.content.api.constants.IronmanMode;
import fastrsc.content.api.constants.Minigames;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler;
import fastrsc.content.api.content.minigame.fishingtrawler.FishingTrawler.TrawlerBoat;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.MiniGameInterface;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Murphy implements MiniGameInterface, TalkNpcTrigger {

	/**
	 * IMPORTANT NOTES:
	 * <p>
	 * NPC: 734
	 * START EAST: 272, 741 START WEST: 320, 741 GO
	 * UNDER EAST: 248, 729 UNDER WEST: 296, 729
	 * FAIL - AFTER GO UNDER EAST: 254, 759
	 * (SHARED) FAIL - AFTER GO UNDER WEST AND/OR QUIT MINI-GAME: 302, 759 GO
	 * BACK FROM FAIL LOCATION: 550, 711
	 */

	@Override
	public int getMiniGameId() {
		return Minigames.FISHING_TRAWLER;
	}

	@Override
	public String getMiniGameName() {
		return "Fishing Trawler (members)";
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, Player player) {
		//mini-game complete handled already
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.MURPHY_LAND.id() || n.getID() == NpcId.MURPHY_BOAT.id() || n.getID() == NpcId.MURPHY_UNRELEASED.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.MURPHY_LAND.id()) { // Murphy on land
			if (!player.getCache().hasKey("fishingtrawler")) {
				say(script, player, n, "good day to you sir");
				npcsay(script, player, n, "well hello my brave adventurer");
				say(script, player, n, "what are you up to?");
				npcsay(script, player, n, "getting ready to go fishing of course",
						"there's no time to waste",
						"i've got all the supplies i need from the shop at the end of the pier",
						"they sell good rope, although their bailing buckets aren't too effective");
				showStartOption(script, player, n, true, true, true);
			} else {
				say(script, player, n, "hello again murphy");
				npcsay(script, player, n, "good day to you land lover");
				if (player.getCache().hasKey("fishing_trawler_reward")) {
					npcsay(script, player, n, "It looks like your net is full from last trip");
					return;
				}
				npcsay(script, player, n, "fancy hitting the high seas again?");
				int option = multi(script, player, n, "no thanks, i still feel ill from last time", "yes, lets do it");
				if (option == 0) {
					npcsay(script, player, n, "hah..softy");
				} else if (option == 1) {
					letsGo(script, player, n);
				}
			}
		} else if (n.getID() == NpcId.MURPHY_BOAT.id()) { // Murphy on the boat.
			onship(script, n, player);
		} else if (n.getID() == NpcId.MURPHY_UNRELEASED.id()) { // Another murphy potentially non existent
		}
	}

	private void showStartOption(Script script, Player player, Npc n, boolean showOptionFish, boolean showOptionNotSafe, boolean showOptionHelp) {
		ArrayList<String> options = new ArrayList<>();
		if (showOptionFish) {
			options.add("what fish do you catch?");
		}
		if (showOptionNotSafe) {
			options.add("your boat doesn't look too safe");
		}
		if (showOptionHelp) {
			options.add("could i help?");
		}

		String[] finalOptions = new String[options.size()];
		int option = multi(script, player, n, options.toArray(finalOptions));

		if (option == 2) {
			if (showOptionHelp) {
				chatOptionHelp(script, player, n);
			}
		}

		else if (option == 1) {
			if (showOptionFish) {
				if (showOptionNotSafe) {
					chatOptionNotSafe(script, player, n);
				}
				else if (showOptionHelp) {
					chatOptionHelp(script, player, n);
				}
			}
			else if (showOptionNotSafe) {
				if (showOptionHelp) {
					chatOptionHelp(script, player, n);
				}
			}
		}

		else if (option == 0) {
			if (showOptionFish) {
				chatOptionFish(script, player, n);
			}
			else if (showOptionNotSafe) {
				chatOptionNotSafe(script, player, n);
			}
			else if (showOptionHelp) {
				chatOptionHelp(script, player, n);
			}
		}
	}

	private void chatOptionFish(Script script, Player player, Npc npc) {
		npcsay(script, player, npc, "i get all sorts, anything that lies on the sea bed",
			"you never know what you're going to get until...",
			"...you pull up the net");
		showStartOption(script, player, npc, false, true, true);
	}

	private void chatOptionNotSafe(Script script, Player player, Npc npc) {
		npcsay(script, player, npc, "that's because it's not, the dawn thing's full of holes");
		say(script, player, npc, "oh, so i suppose you can't go out for a while");
		npcsay(script, player, npc, "oh no, i don't let a few holes stop an experienced sailor like me",
			"i could sail these seas in a barrel",
			"i'll be going out soon enough");
		showStartOption(script, player, npc, true, false, true);
	}

	private void chatOptionHelp(Script script, Player player, Npc npc) {
		npcsay(script, player, npc, "well of course you can",
			"i'll warn you though, the seas are merciless",
			"and with out fishing experience you won't catch much");
		mes(script, "you need a fishing level of 15 or above to catch any fish on the trawler");
		delay(script, 3);
		npcsay(script, player, npc, "on occasions the net rip's, so you'll need some rope to repair it");
		say(script, player, npc, "rope...ok");
		npcsay(script, player, npc, "there's also a slight problem with leaks");
		say(script, player, npc, "leaks!");
		npcsay(script, player, npc, "nothing some swamp paste won't fix");
		say(script, player, npc, "swamp paste?");
		npcsay(script, player, npc, "oh, and one more thing...",
			"..i hope you're a good swimmer");
		int gooption = multi(script, player, npc, "actually, i think i'll leave it", "i'll be fine, lets go",
			"what's swamp paste?");
		switch (gooption) {
			case 0:
				npcsay(script, player, npc, "bloomin' land lover's");
				break;
			case 1:
				letsGo(script, player, npc);
				break;
			case 2:
				npcsay(script, player, npc, "swamp tar mixed with flour...",
					"...which is then heated over a fire");
				say(script, player, npc, "where can i find swamp tar?");
				npcsay(script, player, npc, "unfortunately the only supply of swamp tar is in the swamps below lumbridge");
				break;
		}
	}

	private void letsGo(Script script, Player player, Npc n) {
		npcsay(script, player, n, "would you like to sail east or west?");
		int choice = multi(script, player, n, false, //do not send over
				"east please", "west please");
		FishingTrawler instance = null;
		if (choice == 0 || choice == 1) {
			if (choice == 0) {
				instance = player.getWorld().getFishingTrawler(TrawlerBoat.EAST);
			} else if (choice == 1) {
				instance = player.getWorld().getFishingTrawler(TrawlerBoat.WEST);
			}
			if (instance != null && instance.isAvailable()) {
				npcsay(script, player, n, "good stuff, jump aboard",
						"ok m hearty, keep your eys pealed",
						"i need you to clog up those holes quick time");
				say(script, player, n, "i'm ready and waiting");
				if (!player.getCache().hasKey("fishingtrawler")) {
					player.getCache().store("fishingtrawler", true);
				}
				instance.addPlayer(player);
			} else {
				npcsay(script, player, n, "sorry m hearty it appeears the boat is in the middle of a game");
				player.message("The boat should be available in a couple of minutes");
			}
		}
	}

	private void onship(Script script, Npc n, Player player) {
		npcsay(script, player, n, "whoooahh sailor");
		int option = multi(script, player, n, "i've had enough,  take me back", "how you doing murphy?");
		if (option == 0) {
			npcsay(script, player, n, "haa .. the soft land lovers lost there see legs have they?");
			say(script, player, n, "something like that");
			npcsay(script, player, n, "we're too far out now, it'd be dangerous");
			option = multi(script, player, n, false, //do not send over
					"I insist murphy, take me back", "Ok then murphy, just keep us afloat");
			if (option == 0) {
				say(script, player, n, "i insist murphy, take me back");
				npcsay(script, player, n, "ok, ok, i'll try, but don't say i didn't warn you");
				mes(script, "murphy sharply turns the large ship");
				delay(script, 3);
				mes(script, "the boats gone under");
				delay(script, 3);
				mes(script, "you're lost at sea!");
				delay(script, 3);
				if (player.getWorld().getFishingTrawler(player) != null) {
					player.getWorld().getFishingTrawler(player).quitPlayer(player);
				}
				else {
					player.teleport(302, 759, false);
					ActionSender.hideFishingTrawlerInterface(player);
				}
			} else if (option == 1) {
				say(script, player, n, "ok then murphy, just keep us afloat");
				npcsay(script, player, n, "that's the attitude sailor");
			}
		}
		if (option == 1) {
			int rnd = DataConversions.random(script, 0,2);
			if (rnd == 0) {
				npcsay(script, player, n, "don't bail..it's a waste of time",
						"just fill those holes");
			} else if (rnd == 1) {
				npcsay(script, player, n, "it's a fierce sea today traveller",
						"you best hold on tight");
			} else if (rnd == 2) {
				npcsay(script, player, n, "get those fishey's");
			}
		}
	}
}

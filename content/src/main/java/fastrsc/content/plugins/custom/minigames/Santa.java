package fastrsc.content.plugins.custom.minigames;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.util.rsc.MessageType;


import static fastrsc.content.api.plugins.Functions.give;
import static fastrsc.content.api.plugins.Functions.multi;
import static fastrsc.content.api.plugins.RuneScript.*;
import static fastrsc.content.plugins.custom.minigames.micetomeetyou.EakTheMouse.eakCanTalk;
import fastrsc.content.runtime.Script;

public class Santa implements TalkNpcTrigger, UseNpcTrigger {
	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		npcsay(script, "Ho Ho Ho");
		npcsay(script, "Merry Xmas, " + player.getUsername() + "!");
		say(script, "Merry Christmas Santa!");
		if (!player.getCache().hasKey("yoyo")) {
			say(script, "Do you have anything you need taken care of?");
			say(script, "Like, repairing your sleigh");
			say(script, "or helping feed your reigndeer");
			say(script, "or generally saving Christmas in some way?");
			npcsay(script, "Ho ho, no. Everything is well and jolly this year.");
			if (player.getUsername().toLowerCase().contains("evequill")) {
				// gender neutral
				npcsay(script, "Thankyou though. You've been very good this year");
			} else {
				npcsay(script, "Thankyou though. You've been a good " + (player.isMale() ? "boy" : "girl") + " this year");
			}
			npcsay(script, "So I have something special for you");
			if (player.getCarriedItems().getInventory().full()) {
				npcsay(script, "once you're able to carry it hohoho...");
				return;
			}
			player.getCache().store("yoyo", player.getWorld().today().getYear());
			give(player, ItemId.YOYO.id(), 1);
			npcsay(script, "Many years ago, I made yo-yos for all the good boys and girls in RuneScape 2");
			npcsay(script, "Though I would have liked to, I couldn't come back to RuneScape 1 that year.");
			npcsay(script, "It's quite a bit later now, but I hope my yo-yos will still bring you joy.");
			player.playerServerMessage(MessageType.QUEST, "@red@M@whi@e@gre@r@whi@r@red@y @red@C@whi@h@gre@r@whi@i@red@s@whi@t@gre@m@whi@a@red@s@whi@!"); // "Merry Christmas!"
		} else {
			int santaMulti = multi(script, player, npc, false, "Are you sure you really don't need anything?", "Thanks for the yoyo");
			if (santaMulti == 0) {
				say(script, "Are you sure you really don't need anything?");
				npcsay(script, "Well, if you really feel like doing something for me");
				npcsay(script, "I'm a bit peckish after handing out all these yoyos");
				npcsay(script, "I do enjoy a delicious christmas cookie, if you could.");
				npcsay(script, "And perhaps a beverage...?");
			} else if (santaMulti == 1) {
				say(script, "Thankyou for the yoyo");
				say(script, "It's really cool");
				npcsay(script, "Ho Ho Ho!");
				if (player.getCache().hasKey("yoyo_plays")) {
					npcsay(script, "That's elven enginuity for you!"); // {{sic}}
				} else {
					npcsay(script, "You should try Playing with it!");
					npcsay(script, "Then you'd really see how cool it is");
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.SANTA.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		int presentAmount = 0;
		switch (ItemId.getById(item.getCatalogId())) {
			case STAR_COOKIE:
			case CANE_COOKIE:
			case TREE_COOKIE:
				if (player.getCarriedItems().remove(item, true) > -1) {
					npcsay(script, "HO HO HO!!");
					npcsay(script, "These cookies are great, thankyou so much");
					presentAmount = 1;
				}
				break;
			case GNOME_WAITER_CHOC_CRUNCHIES:
			case GNOME_WAITER_SPICE_CRUNCHIES:
			case GNOME_WAITER_TOAD_CRUNCHIES:
			case GNOME_WAITER_WORM_CRUNCHIES:
				if (player.getCarriedItems().remove(item, true) > -1) {
					npcsay(script, "Gnome crunchies! I love those guys");
					npcsay(script, "I've sometimes recruited the gnomes out there you know");
					npcsay(script, "A very smart people, very clever, great at making toys and things");
					npcsay(script, "And the workshop is already built for their size! Ho Ho Ho!");
					mes(script, "Santa enjoys the crunchie and really seems touched by your christmas spirit");
					presentAmount = 1;
				}
				break;
			case CHOC_CRUNCHIES:
			case SPICE_CRUNCHIES:
			case TOAD_CRUNCHIES:
			case WORM_CRUNCHIES:
			case GNOMECRUNCHIE:
				if (player.getCarriedItems().remove(item, true) > -1) {
					npcsay(script, "Homemade crunchies? Gosh, you really are a good one");
					npcsay(script, "Straight to the top of the Nice list for you!");
					mes(script, "Santa enjoys the crunchie and really seems touched by your christmas spirit");
					presentAmount = 3;
				}
				break;
			case BURNT_GNOMECRUNCHIE:
				npcsay(script, "Oh Oh Oh...");
				npcsay(script, "Child, you've burned them.");
				npcsay(script, "though i appreciate your effort, ... I know you can do better next time...");
				break;
			case CHOCOLATY_MILK:
			case MILK:
			case GLASS_MILK:
				if (player.getCarriedItems().remove(item, true) > -1) {
					npcsay(script, "HO HO HO!!");
					npcsay(script, "Wonderful, thankyou.");
					npcsay(script, "except, I wonder if you have anything a bit... stiffer, for me to drink?");
					presentAmount = 1;
				}
				break;
			case ASGARNIAN_ALE:
			case BEER:
			case DRAGON_BITTER:
			case DWARVEN_STOUT:
			case GREENMANS_ALE:
			case GROG:
			case WIZARDS_MIND_BOMB:
			case BRANDY:
			case GIN:
			case KARAMJA_RUM:
			case KHALI_BREW:
			case VODKA:
			case WHISKY:
			case DRAYNOR_WHISKY:
			case WINE:
			case ODD_LOOKING_COCKTAIL:
			case BLURBERRY_SPECIAL:
			case CHOCOLATE_SATURDAY:
			case DRUNK_DRAGON:
			case FRUIT_BLAST:
			case PINEAPPLE_PUNCH:
			case SGG:
			case WIZARD_BLIZZARD:
			case BLURBERRY_BARMAN_BLURBERRY_SPECIAL:
			case BLURBERRY_BARMAN_CHOCOLATE_SATURDAY:
			case BLURBERRY_BARMAN_DRUNK_DRAGON:
			case BLURBERRY_BARMAN_FRUIT_BLAST:
			case BLURBERRY_BARMAN_PINEAPPLE_PUNCH:
			case BLURBERRY_BARMAN_SGG:
			case BLURBERRY_BARMAN_WIZARD_BLIZZARD:
			case POISON_CHALICE:
				mes(script, "There is a twinkle in Santa's eye");
				delay(script, 3);
				if (player.getCarriedItems().remove(item, true) > -1) {
					npcsay(script, "Cheers!");
					mes(script, "Santa downs the " + item.getDef(player.getWorld()).getName() + " in one big swig");
					delay(script, 3);
					npcsay(script, "Straight to the top of the Nice list for you!");
					presentAmount = 2;
				}
				break;

			case SANTAS_HAT:
				npcsay(script, "That looks just like the hat I lost decades ago...");
				break;
			case YOYO:
				npcsay(script, "That's for you...!");
				if (!player.getCache().hasKey("yoyo_plays")) {
					npcsay(script, "Try right clicking it and selecting the Play option");
					npcsay(script, "It took my finest elves to figure out how to make it work here");
				}
				break;
			case RESETCRYSTAL:
				npcsay(script, "Ho ho ho... Well, time to head back to the North Pole!");
				npc.setUnregistering(true);
				break;
			case EAK_THE_MOUSE:
				npcsay(script, "Ho ho ho!");
				if (!player.getCache().hasKey("eak_met_santa")) {
					npcsay(script, "And what a brave mouse this one is");
					npcsay(script, "A very good mouse indeed.");
					mes(script, "Eak looks so proud");
					delay(script, 4);
					if (eakCanTalk(player)) {
						mes(script, "@yel@Eak the Mouse: He said I'm a good mouse");
						delay(script, 4);
					}
					npcsay(script, "Such a good mouse deserves some Christmas cheese");
					player.getCache().store("eak_met_santa", true);
					give(player, ItemId.CHEESE.id(), 3);
					mes(script, "Eak squeaks excitedly and immediately eats some of the cheese");
					delay(script, 4);
					if (eakCanTalk(player)) {
						mes(script, "@yel@Eak the Mouse: Thankyou Santa");
						delay(script, 4);
					}
					npcsay(script, "You're welcome, sweet Eak");
				} else {
					npcsay(script, "Merry Christmas Eak");
					if (eakCanTalk(player)) {
						mes(script, "@yel@Eak the Mouse: Merry Christmas Santa!!");
						delay(script, 4);
					} else {
						mes(script, "@yel@Eak the Mouse: Squeak!!");
						delay(script, 4);
					}
				}
				break;
			default:
				npcsay(script, "Hoohh... thankyou but I don't need that");
				break;
		}

		if (presentAmount > 0) {
			if (player.getConfig().SANTA_GIVES_PRESENTS) {
				npcsay(script, "Here's something extra for you this year");
				give(player, ItemId.PRESENT.id(), presentAmount);
			} else {
				npcsay(script, "Very much appreciated");
			}
		}
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.SANTA.id();
	}
}

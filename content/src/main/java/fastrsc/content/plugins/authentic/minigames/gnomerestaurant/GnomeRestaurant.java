package fastrsc.content.plugins.authentic.minigames.gnomerestaurant;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Minigames;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.MiniGameInterface;
import fastrsc.content.api.plugins.triggers.DropObjTrigger;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class GnomeRestaurant implements MiniGameInterface, TalkNpcTrigger, OpInvTrigger, DropObjTrigger {

	@Override
	public int getMiniGameId() {
		return Minigames.GNOME_RESTAURANT;
	}

	@Override
	public String getMiniGameName() {
		return "Gnome Restaurant (members)";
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
		return n.getID() == NpcId.ALUFT_GIANNE.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (npc.getID() == NpcId.ALUFT_GIANNE.id()) {
			if (!player.getCache().hasKey("gnome_cooking")) {
				startGnomeRestaurant(script, player, npc);
			} else {
				int stage = player.getCache().getInt("gnome_cooking");
				switch (stage) {

					// Assigns Cheese and Tomato Batta
					case 1:
						assignCheeseTomatoBatta(script, player, npc);
						break;

					// Returns Cheese and Tomato Batta, Assigns Chocolate Bomb
					case 2:
						say(script, player, npc, "Hi mr gianne");
						npcsay(script, player, npc, "call me aluft");
						say(script, player, npc, "ok");
						npcsay(script, player, npc, "so how did you get on?");
						if (player.getCarriedItems().hasCatalogID(ItemId.CHEESE_AND_TOMATO_BATTA.id(), Optional.of(false))) {
							assignChocolateBomb(script, player, npc);
						} else {
							say(script, player, npc, "erm.. not quite done yet");
							npcsay(script, player, npc, "ok, let me know when you are",
								"i need one cheese and tomato batta");
						}
						break;

					// Returns Chocolate Bomb, Assigns Toad Batta
					case 3:
						say(script, player, npc, "hi aluft");
						npcsay(script, player, npc, "hello there, how did you get on");
						if (player.getCarriedItems().hasCatalogID(ItemId.CHOCOLATE_BOMB.id(), Optional.of(false))) {
							assignToadBatta(script, player, npc);
						} else {
							say(script, player, npc, "i haven't made it yet");
							npcsay(script, player, npc, "just follow the instructions carefully",
								"i need one choc bomb");
						}
						break;

					// Returns Toad Batta, Assigns Worm Hole
					case 4:
						say(script, player, npc, "hi mr gianne");
						npcsay(script, player, npc, "aluft");
						say(script, player, npc, "sorry, aluft");
						npcsay(script, player, npc, "so where's my toad batta?");
						if (player.getCarriedItems().hasCatalogID(ItemId.TOAD_BATTA.id(), Optional.of(false))) {
							assignWormHole(script, player, npc);
						} else {
							say(script, player, npc, "i'm not done yet");
							npcsay(script, player, npc, "ok, quick as you can though");
							say(script, player, npc, "no problem");
						}
						break;

					// Returns Worm Hole, Assigns Toad Crunchies
					case 5:
						say(script, player, npc, "hello again aluft");
						npcsay(script, player, npc, "hello traveller, how did you do?");
						if (player.getCarriedItems().hasCatalogID(ItemId.WORM_HOLE.id(), Optional.of(false))) {
							assignToadCrunchies(script, player, npc);
						} else {
							say(script, player, npc, "i'm not done yet");
							npcsay(script, player, npc, "ok, quick as you can though",
								"i need one worm hole");
							say(script, player, npc, "no problem");
						}
						break;

					// Returns Toad Crunchies
					case 6:
						say(script, player, npc, "hi aluft\"");
						npcsay(script, player, npc, "hello, how are you getting on?");
						if (player.getCarriedItems().hasCatalogID(ItemId.TOAD_CRUNCHIES.id(), Optional.of(false))) {
							completeGnomeRestaurant(script, player, npc);
						} else {
							say(script, player, npc, "no luck so for");
							npcsay(script, player, npc, "ok then but don't take too long",
								"i need one toad crunchie");
						}
						break;

					// Current Job
					case 7:
						if (player.getCache().hasKey("gnome_restaurant_job")) {
							say(script, player, npc, "hi aluft");
							myCurrentJob(script, player, npc);
						} else {
							say(script, player, npc, "hello again aluft");
							npcsay(script, player, npc, "well hello there traveller",
								"have you come to help me out?");
							int menu = multi(script, player, npc,
								"sorry aluft, i'm too busy",
								"i would be glad to help");
							if (menu == 0) {
								npcsay(script, player, npc, "no worries, let me know when you're free");
							} else if (menu == 1) {
								npcsay(script, player, npc, "good stuff");
								randomizeJob(script, player, npc);
							}
						}
						break;
				}
			}
		}
	}

	private void randomizeJob(Script script, Player player, Npc n) {
		int randomize = DataConversions.random(script, 0, 8);
		if (randomize == 0) {
			npcsay(script, player, n, "can you make me a two worm batta's, one toad batta...",
				"...and one veg batta please");
			say(script, player, n, "ok then");
		} else if (randomize == 1) {
			npcsay(script, player, n, "ok, i need a choc bomb, two choc crunchies and two toad crunchies");
			say(script, player, n, "no problem");
		} else if (randomize == 2) {
			npcsay(script, player, n, "i need two portions of choc crunchies please");
			say(script, player, n, "no problem");
		} else if (randomize == 3) {
			npcsay(script, player, n, "i just need one choc bomb and two choc crunchies please");
			say(script, player, n, "no problem");
		} else if (randomize == 4) {
			npcsay(script, player, n, "excellent, i need two veg batta's and one worm hole");
			say(script, player, n, "no problem");
		} else if (randomize == 5) {
			npcsay(script, player, n, "can you make me a one veg ball, one twisted toads legs...",
				"...and one worm hole please");
			say(script, player, n, "ok then");
		} else if (randomize == 6) {
			npcsay(script, player, n, "i need one cheese and tomato batta,one veg ball...",
				"...and two portions of worm crunchies please");
			say(script, player, n, "ok, i'll do my best");
		} else if (randomize == 7) {
			npcsay(script, player, n, "can you make a two spice crunchies, one fruit batta...",
				"...a choc bomb and a veg ball please chef");
			say(script, player, n, "i'll try");
		} else if (randomize == 8) {
			npcsay(script, player, n, "i just need one tangled toads legs and two worm crunchies please");
			say(script, player, n, "ok, i'll do my best");
		}
		if (!player.getCache().hasKey("gnome_restaurant_job")) {
			player.getCache().set("gnome_restaurant_job", randomize);
		}
	}

	private void myCurrentJob(Script script, Player player, Npc n) {
		int job = player.getCache().getInt("gnome_restaurant_job");
		if (job == 0) {
			npcsay(script, player, n, "hello again, are the dishes ready?");
			if (ifheld(player, ItemId.WORM_BATTA.id(), 2)
				&& player.getCarriedItems().hasCatalogID(ItemId.VEG_BATTA.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.TOAD_BATTA.id(), Optional.of(false))) {
				say(script, player, n, "all done, here you go");
				mes(script, "you give aluft two worm batta's a veg batta and a toad batta");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.WORM_BATTA.id(), 2) || !ifheld(player, ItemId.VEG_BATTA.id(), 1) || !ifheld(player, ItemId.TOAD_BATTA.id(), 1)) return;
				player.incExp(Skill.COOKING.id(), 425, true);
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.WORM_BATTA.id()));
				}
				var _ = player.getCarriedItems().remove(new Item(ItemId.VEG_BATTA.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.TOAD_BATTA.id()));
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 45 gold coins");
				give(player, ItemId.COINS.id(), 45);
			} else {
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "i need  two worm batta's, one toad batta",
					"...and one veg batta please",
					"be as quick as you can");
				return;
			}
		} else if (job == 1) {
			npcsay(script, player, n, "hello again, are the dishes ready?");
			if (player.getCarriedItems().hasCatalogID(ItemId.CHOCOLATE_BOMB.id(), Optional.of(false))
				&& ifheld(player, ItemId.CHOC_CRUNCHIES.id(), 2)
				&& ifheld(player, ItemId.TOAD_CRUNCHIES.id(), 2)) {
				say(script, player, n, "here you go aluft");
				mes(script, "you give aluft choc bomb, two choc crunchies and two toad crunchies");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.CHOCOLATE_BOMB.id(), 1) || !ifheld(player, ItemId.CHOC_CRUNCHIES.id(), 2) || !ifheld(player, ItemId.TOAD_CRUNCHIES.id(), 2)) return;
				var _ = player.getCarriedItems().remove(new Item(ItemId.CHOCOLATE_BOMB.id()));
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.CHOC_CRUNCHIES.id()));
				}
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.TOAD_CRUNCHIES.id()));
				}
				player.incExp(Skill.COOKING.id(), 675, true);
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 75 gold coins");
				give(player, ItemId.COINS.id(), 75);
			} else {
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "ok, i need a choc bomb, two choc crunchies and two toad crunchies",
					"don't take too long",
					"it's a full house tonight");
				return;
			}
		} else if (job == 2) {
			npcsay(script, player, n, "hello again traveller how did you do?");
			if (ifheld(player, ItemId.CHOC_CRUNCHIES.id(), 2)) {
				say(script, player, n, "here you go aluft");
				mes(script, "you aluft two portions of choc crunchies");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.CHOC_CRUNCHIES.id(), 2)) return;
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.CHOC_CRUNCHIES.id()));
				}
				player.incExp(Skill.COOKING.id(), 300, true);
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 30 gold coins");
				give(player, ItemId.COINS.id(), 30);
			} else {
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "i just need two choc crunchies",
					"should be easy");
				return;
			}
		} else if (job == 3) {
			npcsay(script, player, n, "hello again traveller how did you do?");
			if (player.getCarriedItems().hasCatalogID(ItemId.CHOCOLATE_BOMB.id(), Optional.of(false))
				&& ifheld(player, ItemId.CHOC_CRUNCHIES.id(), 2)) {
				say(script, player, n, "here you go aluft");
				mes(script, "you give aluft one choc bomb and two choc crunchies");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.CHOCOLATE_BOMB.id(), 1) || !ifheld(player, ItemId.CHOC_CRUNCHIES.id(), 2)) return;
				var _ = player.getCarriedItems().remove(new Item(ItemId.CHOCOLATE_BOMB.id()));
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.CHOC_CRUNCHIES.id()));
				}
				player.incExp(Skill.COOKING.id(), 425, true);
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 45 gold coins");
				give(player, ItemId.COINS.id(), 45);
			} else {
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "i need one choc bomb and two choc crunchies please");
				return;
			}
		} else if (job == 4) {
			npcsay(script, player, n, "hello again traveller how did you do?");
			if (ifheld(player, ItemId.VEG_BATTA.id(), 2)
				&& player.getCarriedItems().hasCatalogID(ItemId.WORM_HOLE.id(), Optional.of(false))) {
				say(script, player, n, "here you go aluft");
				mes(script, "you give aluft two veg batta's and a worm hole");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.VEG_BATTA.id(), 2) || !ifheld(player, ItemId.WORM_HOLE.id(), 1)) return;
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.VEG_BATTA.id()));
				}
				var _ = player.getCarriedItems().remove(new Item(ItemId.WORM_HOLE.id()));
				player.incExp(Skill.COOKING.id(), 425, true);
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 45 gold coins");
				give(player, ItemId.COINS.id(), 45);
			} else {
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "ok, i need two veg batta's and one worm hole",
					"ok, but try not to take too long",
					"it's a full house tonight");
				return;
			}
		} else if (job == 5) {
			npcsay(script, player, n, "hello again, are the dishes ready?");
			if (player.getCarriedItems().hasCatalogID(ItemId.VEGBALL.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.TANGLED_TOADS_LEGS.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.WORM_HOLE.id(), Optional.of(false))) {
				say(script, player, n, "all done, here you go");
				mes(script, "you give aluft one veg ball, one twisted toads legs and one worm hole");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.VEGBALL.id(), 1) || !ifheld(player, ItemId.TANGLED_TOADS_LEGS.id(), 1) || !ifheld(player, ItemId.WORM_HOLE.id(), 1)) return;
				var _ = player.getCarriedItems().remove(new Item(ItemId.VEGBALL.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.TANGLED_TOADS_LEGS.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.WORM_HOLE.id()));
				player.incExp(Skill.COOKING.id(), 425, true);
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 45 gold coins");
				give(player, ItemId.COINS.id(), 45);
			} else {
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "i need  one veg ball, one twisted toads legs...",
					"...and one worm hole please");
				return;
			}
		} else if (job == 6) {
			npcsay(script, player, n, "hello again traveller how did you do?");
			if (player.getCarriedItems().hasCatalogID(ItemId.CHEESE_AND_TOMATO_BATTA.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.VEGBALL.id(), Optional.of(false))
				&& ifheld(player, ItemId.WORM_CRUNCHIES.id(), 2)) {
				mes(script, "you give one cheese and tomato batta,one veg ball...");
				delay(script, 3);
				mes(script, "...and two portions of worm crunchies");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.CHEESE_AND_TOMATO_BATTA.id(), 1) || !ifheld(player, ItemId.VEGBALL.id(), 1) || !ifheld(player, ItemId.WORM_CRUNCHIES.id(), 2)) return;
				var _ = player.getCarriedItems().remove(new Item(ItemId.CHEESE_AND_TOMATO_BATTA.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.VEGBALL.id()));
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.WORM_CRUNCHIES.id()));
				}
				player.incExp(Skill.COOKING.id(), 550, true);
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 60 gold coins");
				give(player, ItemId.COINS.id(), 60);
			} else {
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "i need one cheese and tomato batta,one veg ball...",
					"...and two portions of worm crunchies please");
				return;
			}
		} else if (job == 7) {
			// intentional glitch on minigame, see https://youtu.be/jtc97eKmFWc?t=806
			npcsay(script, player, n, "hello again, are the dishes ready?");
			if (ifheld(player, ItemId.SPICE_CRUNCHIES.id(), 2)
				&& player.getCarriedItems().hasCatalogID(ItemId.FRUIT_BATTA.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.CHOCOLATE_BOMB.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.VEGBALL.id(), Optional.of(false))) {
				say(script, player, n, "all done, here you go");
				mes(script, "you give aluft the tangled toads legs and two worm crunchies");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.SPICE_CRUNCHIES.id(), 2) || !ifheld(player, ItemId.FRUIT_BATTA.id(), 1) || !ifheld(player, ItemId.CHOCOLATE_BOMB.id(), 1) || !ifheld(player, ItemId.VEGBALL.id(), 1)) return;
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.SPICE_CRUNCHIES.id()));
				}
				var _ = player.getCarriedItems().remove(new Item(ItemId.FRUIT_BATTA.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.CHOCOLATE_BOMB.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.VEGBALL.id()));
				player.incExp(Skill.COOKING.id(), 425, true);
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 45 gold coins");
				give(player, ItemId.COINS.id(), 45);
			} else {
				// dialogue recreated
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "i need  two spice crunchies, one fruit batta...",
					"...a choc bomb and a veg ball please");
				return;
			}
		} else if (job == 8) {
			// recreated job from message on job 7
			// made it intentionally glitched
			npcsay(script, player, n, "hello again, are the dishes ready?");
			if (player.getCarriedItems().hasCatalogID(ItemId.TANGLED_TOADS_LEGS.id(), Optional.of(false))
				&& ifheld(player, ItemId.WORM_CRUNCHIES.id(), 2)) {
				say(script, player, n, "all done, here you go");
				mes(script, "you give aluft one choc bomb and two choc crunchies");
				delay(script, 3);
				// The dishes may be gone by the end of the handover, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.TANGLED_TOADS_LEGS.id(), 1) || !ifheld(player, ItemId.WORM_CRUNCHIES.id(), 2)) return;
				var _ = player.getCarriedItems().remove(new Item(ItemId.TANGLED_TOADS_LEGS.id()));
				for (int i = 0; i < 2; i++) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.WORM_CRUNCHIES.id()));
				}
				player.incExp(Skill.COOKING.id(), 425, true);
				npcsay(script, player, n, "they look great, well done",
					"here's your share of the profit");
				player.message("mr gianne gives you 45 gold coins");
				give(player, ItemId.COINS.id(), 45);
			} else {
				// dialogue recreated
				say(script, player, n, "i'm not done yet");
				npcsay(script, player, n, "i need one tangled toads legs and two worm crunchies please");
				return;
			}
		}
		player.getCache().remove("gnome_restaurant_job");
		if (!player.getCache().hasKey("gianne_jobs_completed")) {
			player.getCache().set("gianne_jobs_completed", 1);
		} else {
			int completedJobs = player.getCache().getInt("gianne_jobs_completed");
			player.getCache().set("gianne_jobs_completed", ++completedJobs);
			if (completedJobs >= 250) {
				if (player.getConfig().WANT_GIANNE_BADGE) {
					boolean carrryingBadge = player.getCarriedItems().hasCatalogID(ItemId.GIANNE_BADGE.id(), Optional.empty());
					boolean bankedBadge = player.getBank().hasItemId(ItemId.GIANNE_BADGE.id());
					if (!carrryingBadge && !bankedBadge) {
						npcsay(script, player, n, "my my, what a good chef you have become",
							"i have this special badge for the services you have offered");
						give(player, ItemId.GIANNE_BADGE.id(), 1);
						delay(script);
						player.message("you are given a special badge");
					}
				}
				if (!player.getCache().hasKey("gianne_complete_feed")) {
					player.sendMiniGameComplete(this.getMiniGameId(), Optional.of("They have completed over 250 orders!"));
					player.getCache().store("gianne_complete_feed", true);
				}
			}
		}
		npcsay(script, player, n, "can you stay and make another dish?");
		int menu = multi(script, player, n,
			"sorry aluft, i'm too busy",
			"i would be glad to help");
		if (menu == 0) {
			npcsay(script, player, n, "no worries, let me know when you're free");
		} else if (menu == 1) {
			npcsay(script, player, n, "your a life saver");
			randomizeJob(script, player, n);
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.GIANNE_COOK_BOOK.id();
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() == ItemId.GIANNE_COOK_BOOK.id()) {
			player.message("you open aluft's cook book");
			player.message("inside are various gnome dishes");
			int menu = multi(script, player,
				"gnomebattas",
				"gnomebakes",
				"gnomecrunchies");
			if (menu == 0) {
				int battaMenu = multi(script, player,
					"cheese and tomato batta",
					"toad batta",
					"worm batta",
					"fruit batta",
					"veg batta");
				if (battaMenu == 0) {
					ActionSender.sendBox(player, "@yel@Cheese and tomato batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta, once removed place cheese and then tomato on top% %Place batta in oven once more untill cheese has melted, remove and top with equaleaves.", true);
				} else if (battaMenu == 1) {
					ActionSender.sendBox(player, "@yel@Toad batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta, mix some equa leaves with your toad's legs and then add some gnomespice% %Place the seasoned toads legs on the batta, add cheese and bake once more.", true);
				} else if (battaMenu == 2) {
					ActionSender.sendBox(player, "@yel@Worm batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta, mix some gnomespice with a king worm% %Place the seasoned worm on the batta, add cheese and bake once more% %Remove from oven and finish with a sprinkle of equaleaves...yum.", true);
				} else if (battaMenu == 3) {
					ActionSender.sendBox(player, "@yel@Fruit batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta and remove from oven, then lay four sprigs of equa leaves on the batta and bake once more% %Add chunks of pineapple, orange and lime then finish with a sprinkle of gnomespice.", true);
				} else if (battaMenu == 4) {
					ActionSender.sendBox(player, "@yel@Veg Batta% %Make some gnome batta dough from the Gianne dough% %Bake the gnome batta then add an onion, two tomatos, one cabbage and some dwellberrys, next place the batta in the oven% %Add some cheese and place in the oven once more% %To finish add a sprinkle of equa leaves.", true);
				}
			} else if (menu == 1) {
				int bakesMenu = multi(script, player,
					"choc bomb",
					"veg ball",
					"wormhole",
					"tangled toads legs");
				if (bakesMenu == 0) {
					ActionSender.sendBox(player, "@yel@Choc bomb% %Make some gnomebowl dough from the Gianne dough% %Bake the gnome bowl% %Add to the gnomebowl four bars of chocolate and one sprig of equaleaves% %Bake the gnome bowl in an oven% %Next add two portions of cream and finish with a sprinkle of chocolate dust.", true);
				} else if (bakesMenu == 1) {
					ActionSender.sendBox(player, "@yel@Vegball% %Make some gnomebowl dough from the Gianne dough% %Bake the gnomebowl% %Add two onions,two potatoes and some gnome spice% %Bake the gnomebowl once more% %To finish sprinkle with equaleaves", true);
				} else if (bakesMenu == 2) {
					ActionSender.sendBox(player, "@yel@Worm hole% %Make some gnomebowl dough from the Gianne dough% %Bake the gnomebowl% %Add six king worms, two onions and some gnome spice% %Bake the gnomebowl once more% %To finish sprinkle with equaleaves", true);
				} else if (bakesMenu == 3) {
					ActionSender.sendBox(player, "@yel@Tangled toads legs% %Make some gnomebowl dough from the Gianne dough% %Bake the gnomebowl% %Add two portions of cheese, five pairs of toad's legs, two sprigs of equa leaves, some dwell berries and two sprinkle's of gnomespice% %Bake the gnomebowl once more", true);
				}
			} else if (menu == 2) {
				int crunchiesMenu = multi(script, player,
					"choc crunchies",
					"worm crunchies",
					"toad crunchies",
					"spice crunchies");
				if (crunchiesMenu == 0) {
					ActionSender.sendBox(player, "@yel@choc crunchies% %Mix some gnome spice and two bars of chocolate with the Gianne dough% %Use dough to make gnomecrunchie dough% %Bake in oven% %Add of sprinkle of chocolate dust", true);
				} else if (crunchiesMenu == 1) {
					ActionSender.sendBox(player, "@yel@worm crunchies% %Mix some gnome spice, two king worms and some equa leaves with the Gianne dough% %Use dough to make gnomecrunchie dough% %Bake in oven% %Add of sprinkle of gnome spice", true);
				} else if (crunchiesMenu == 2) {
					ActionSender.sendBox(player, "@yel@toad crunchies% %Mix some gnome spice and two pair's of toads legs with the Gianne dough% %Use dough to make gnomecrunchie dough% %Bake in oven% %Add of sprinkle of equa leaves", true);
				} else if (crunchiesMenu == 3) {
					ActionSender.sendBox(player, "@yel@spice crunchies% %Mix three sprinkles of gnomespice and two sprigs of equa leaves with Gianne dough% %Use dough to make gnomecrunchie dough% %Bake in oven% %Add of sprinkle of gnome spice", true);
				}
			}
		}
	}

	@Override
	public void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory) {
		if (item.getCatalogId() == ItemId.GNOMECRUNCHIE.id() || item.getCatalogId() == ItemId.GNOMEBOWL.id() || item.getCatalogId() == ItemId.GNOMEBATTA.id()) {
			resetGnomeCooking(player);
		}
	}

	@Override
	public boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory) {
		return false;
	}

	private void startGnomeRestaurant(Script script, Player player, Npc npc) {
		say(script, player, npc, "hello");
		npcsay(script, player, npc, "well hello there,you hungry..",
			"you come to the right place",
			"eat green, eat gnome cruisine",
			"my waiter will be glad to take your order");
		say(script, player, npc, "thanks");
		npcsay(script, player, npc, "on the other hand if you looking for some work",
			"i have a cook's position available");
		int menu = multi(script, player, npc, "no thanks i'm no cook", "ok i'll give it a go");
		if (menu == 0) {
			npcsay(script, player, npc, "in that case please, eat and enjoy");
		} else if (menu == 1) {
			npcsay(script, player, npc, "well that's great",
				"of course i'll have to see what you're like first",
				"here, have a look at our menu");
			player.message("Aluft gives you a cook book");
			give(player, ItemId.GIANNE_COOK_BOOK.id(), 1);
			player.getCache().set("gnome_cooking", 1);
			npcsay(script, player, npc, "when you've had a look come back...",
				"... and i'll let you prepare a few dishes");
			say(script, player, npc, "good stuff");
		}
	}

	private void assignCheeseTomatoBatta(Script script, Player player, Npc npc) {
		say(script, player, npc, "hi mr gianne");
		npcsay(script, player, npc, "hello my good friend",
			"what did you think");
		say(script, player, npc, "I'm not too sure about toads legs");
		npcsay(script, player, npc, "they're a gnome delicacy, you'll love them",
			"but we'll start with something simple",
			"can you make me a cheese and tomato gnome batta");
		npcsay(script, player, npc, "here's what you need");
		mes(script, "aluft gives you one tomato, some cheese...");
		delay(script, 2);
		give(player, ItemId.TOMATO.id(), 1);
		give(player, ItemId.CHEESE.id(), 1);
		player.message("...some equa leaves and some plain dough");
		give(player, ItemId.EQUA_LEAVES.id(), 1);
		give(player, ItemId.GIANNE_DOUGH.id(), 1);
		player.getCache().set("gnome_cooking", 2);
		say(script, player, npc, "thanks");
		npcsay(script, player, npc, "Let me know how you get on");
	}

	private void assignChocolateBomb(Script script, Player player, Npc npc) {
		say(script, player, npc, "no problem, it was easy");
		mes(script, "you give aluft the gnome batta");
		delay(script, 3);
		// The cheese and tomato batta may be gone by the end of the handover, a deliberate deviation (design §2, U179).
		if (player.getCarriedItems().remove(new Item(ItemId.CHEESE_AND_TOMATO_BATTA.id())) == -1) return;
		player.message("he takes a bite");
		npcsay(script, player, npc, "not bad...not bad at all",
			"ok now for something a little harder",
			"try and make me a choc bomb.. they're my favorite",
			"here's what you need");
		mes(script, "aluft gives you four bars of chocolate");
		delay(script, 2);
		give(player, ItemId.CHOCOLATE_BAR.id(), 4);
		mes(script, "some equa leaves, some chocolate dust...");
		delay(script, 2);
		give(player, ItemId.EQUA_LEAVES.id(), 1);
		give(player, ItemId.CHOCOLATE_DUST.id(), 1);
		player.message("...some gianne dough and some cream");
		give(player, ItemId.GIANNE_DOUGH.id(), 1);
		give(player, ItemId.CREAM.id(), 2);
		say(script, player, npc, "ok aluft, i'll be back soon");
		npcsay(script, player, npc, "good stuff");
		player.getCache().set("gnome_cooking", 3);
	}

	private void assignToadBatta(Script script, Player player, Npc npc) {
		say(script, player, npc, "here you go");
		// The choc bomb may be gone by the end of the handover, a deliberate deviation (design §2, U179).
		if (player.getCarriedItems().remove(new Item(ItemId.CHOCOLATE_BOMB.id())) == -1) return;
		mes(script, "you give aluft the choc bomb");
		delay(script, 2);
		player.message("he takes a bite");
		npcsay(script, player, npc, "yes, yes, yes, that's superb",
			"i'm really impressed");
		say(script, player, npc, "i'm glad");
		npcsay(script, player, npc, "ok then, now can you make me a toad batta",
			"here's what you need");
		give(player, ItemId.GIANNE_DOUGH.id(), 1);
		give(player, ItemId.EQUA_LEAVES.id(), 1);
		give(player, ItemId.GNOME_SPICE.id(), 1);
		mes(script, "mr gianne gives you some dough, some equaleaves...");
		delay(script, 3);
		player.message("...and some gnome spice");
		npcsay(script, player, npc, "i'm afraid all are toads legs are served fresh");
		say(script, player, npc, "nice!");
		npcsay(script, player, npc, "so you'll need to go to the swamp on ground level",
			"and catch a toad",
			"let me know when the batta's ready");
		player.getCache().set("gnome_cooking", 4);
	}

	private void assignWormHole(Script script, Player player, Npc npc) {
		say(script, player, npc, "here you go, easy");
		mes(script, "you give mr gianne the toad batta");
		delay(script, 3);
		// The toad batta may be gone by the end of the handover, a deliberate deviation (design §2, U179).
		if (player.getCarriedItems().remove(new Item(ItemId.TOAD_BATTA.id())) == -1) return;
		player.message("he takes a bite");
		npcsay(script, player, npc, "ooh, that's some good toad",
			"very nice",
			"let's see if you can make a worm hole");
		say(script, player, npc, "a wormhole?");
		npcsay(script, player, npc, "yes, it's in the cooking guide i gave you",
			"you'll have to get the worms from the swamp",
			"but here's everything else you'll need",
			"let me know when your done");
		give(player, ItemId.GIANNE_DOUGH.id(), 1);
		give(player, ItemId.ONION.id(), 2);
		give(player, ItemId.EQUA_LEAVES.id(), 1);
		player.getCache().set("gnome_cooking", 5);
	}

	private void assignToadCrunchies(Script script, Player player, Npc npc) {
		say(script, player, npc, "here, see what you think");
		mes(script, "you give mr gianne the worm hole");
		delay(script, 3);
		// The worm hole may be gone by the end of the handover, a deliberate deviation (design §2, U179).
		if (player.getCarriedItems().remove(new Item(ItemId.WORM_HOLE.id())) == -1) return;
		player.message("he takes a bite");
		npcsay(script, player, npc, "hmm, that's actually really good",
			"how about you make me some toad crunchies for desert",
			"then i'll decide whether i can take you on");
		say(script, player, npc, "toad crunchies?");
		npcsay(script, player, npc, "that's right, here's all you need",
			"except the toad");
		give(player, ItemId.GIANNE_DOUGH.id(), 1);
		give(player, ItemId.EQUA_LEAVES.id(), 1);
		player.message("mr gianne gives you some gianne dough and some equa leaves");
		npcsay(script, player, npc, "let me know when your done");
		player.getCache().set("gnome_cooking", 6);
	}

	private void completeGnomeRestaurant(Script script, Player player, Npc npc) {
		say(script, player, npc, "here, try it");
		mes(script, "you give mr gianne the toad crunchie");
		delay(script, 3);
		// The toad crunchies may be gone by the end of the line, a deliberate deviation (design §2, U182).
		if (player.getCarriedItems().remove(new Item(ItemId.TOAD_CRUNCHIES.id())) == -1) return;
		player.message("he takes a bite");
		npcsay(script, player, npc, "well for a human you certainly can cook",
			"i'd love to have you on the team",
			"if you ever want to make some money",
			"or want to improve your cooking skills just come and see me",
			"i'll tell you what meals i need, and if you can, you make them");
		say(script, player, npc, "what about ingredients?");
		npcsay(script, player, npc, "well you know where to find toads and worms",
			"you can buy the rest from hudo glenfad the grocer",
			"i'll always pay you much more for the meal than you paid for the ingredients",
			"and it's a great way to improve your cooking skills");
		player.getCache().set("gnome_cooking", 7); // COMPLETED TUTORIAL!
	}
}

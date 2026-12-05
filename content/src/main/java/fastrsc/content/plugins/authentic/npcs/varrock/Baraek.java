package fastrsc.content.plugins.authentic.npcs.varrock;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class Baraek implements
	TalkNpcTrigger {

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		int menu;
		boolean hasFur = player.getCarriedItems().hasCatalogID(ItemId.FUR.id());
		boolean hasWolfFur = player.getCarriedItems().hasCatalogID(ItemId.GREY_WOLF_FUR.id());
		ArrayList<String> options = new ArrayList<>();
		int start, skip;
		skip = -1;
		start = 0;
		if (canGetInfoGang(player)) {
			options.add("Can you tell me where I can find the phoenix gang?");
		} else {
			start = 1; // menu start at 1
		}
		options.add("Can you sell me some furs?");
		options.add("Hello. I am in search of a quest");
		if (hasFur) {
			options.add("Would you like to buy my fur?");
			// The quest option has no full stop whenever a fur option is shown, where upstream drops it only for the grey wolf fur (Baraek.java:43-44), a deliberate deviation (design §2, U185).
			options.set(options.indexOf("Hello. I am in search of a quest"), "Hello I am in search of a quest");
		}
		if (hasWolfFur && player.getWorld().getServer().getConfig().MEMBER_WORLD) {
			if (!hasFur) {
				// The wolf fur's place counted as shown, where upstream counts from the first option shown (Baraek.java:38-41), a deliberate deviation (design §2, U185).
				skip = start + options.size(); // skip option of fur
				// also changed "Hello. I am in search of a quest" to "Hello I am in search of a quest"
				options.set(options.indexOf("Hello. I am in search of a quest"), "Hello I am in search of a quest");
			}
			options.add("Would you like to buy my grey wolf fur?");
		}
		String[] finalOptions = new String[options.size()];
		menu = multi(script, player, n, false, //do not send over
			options.toArray(finalOptions));

		if (menu >= 0) {
			menu += start;
			if (menu == skip) {
				// wolf fur selected but was shown in position of reg fur, selection+1
				menu++;
			}

			baraekDialogue(script, player, n, menu);
		}
	}

	private void baraekDialogue(Script script, Player player, Npc n, int chosenOption) {
		boolean bargained = false;
		if (chosenOption == 0) {
			say(script, player, n, "Can you tell me where I can find the phoenix gang?");
			npcsay(script, player, n, "Sh Sh, not so loud",
				"You don't want to get me in trouble");
			say(script, player, n, "So do you know where they are?");
			npcsay(script, player, n, "I may do",
				"Though I don't want to get into trouble for revealing their hideout",
				"Now if I was say 20 gold coins richer",
				"I may happen to be more inclined to take that sort of risk");
			int sub_menu = multi(script, player, n, "Okay have 20 gold coins",
				"No I don't like things like bribery",
				"Yes I'd like to be 20 gold coins richer too");
			if (sub_menu == 0) {
				if (!ifheld(player, ItemId.COINS.id(), 20)) {
					say(script, player, n, "Oops. I don't have 20 coins. Silly me.");
				} else {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 20));
					npcsay(script, player, n,
						"Cheers",
						"Ok to get to the gang hideout",
						"After entering Varrock through the south gate",
						"If you take the first turning east",
						"Somewhere along there is an alleyway to the south",
						"The door at the end of there is the entrance to the phoenix gang",
						"They're operating there under the name of the VTAM corporation",
						"Be careful",
						"The phoenix gang ain't the types to be messed with");
					say(script, player, n, "Thanks");
					if (player.getQuestStage(Quests.SHIELD_OF_ARRAV) == 2) {
						player.updateQuestStage(Quests.SHIELD_OF_ARRAV, 3);
					}
				}
			} else if (sub_menu == 1) {
				npcsay(script, player, n, "Heh, if you wanna deal with the phoenix gang",
					"They're involved in much worse than a bit of bribery");
			} else if (sub_menu == 2) {
				//nothing
			}
		} else if (chosenOption == 1) {
			say(script, player, n, "Can you sell me some furs?");
			npcsay(script, player, n, "Yeah sure they're 20 gold coins a piece");
			boolean canHaggle = true;
			if (player.getConfig().INFLUENCE_INSTEAD_QP && player.getSkills().getLevel(Skill.INFLUENCE.id()) < 5) {
				canHaggle = false;
			}
			ArrayList<String> furOptions = new ArrayList<>();
			furOptions.add("Yeah, okay here you go");
			furOptions.add("20 gold coins thats an outrage");
			String[] finalFurOptions = new String[furOptions.size()];
			int opts = multi(script, player, n, false, //do not send over
				furOptions.toArray(finalFurOptions));

			if (opts == 0) {
				if (!ifheld(player, ItemId.COINS.id(), 20)) {
					say(script, player, n, "Oh dear I don't seem to have enough money");
					if (canHaggle) {
						npcsay(script, player, n, "Well, okay I'll go down to 18 coins");
						bargained = true;
					}
				} else {
					say(script, player, n, "Yeah okay here you go");
					// The coins may be gone by the end of the line, a deliberate deviation (design §2, U179).
					if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 20)) == -1) return;
					player.message("You buy a fur from Baraek");
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.FUR.id()));
				}
			} else if (opts == 1) {
				say(script, player, n, "20 gold coins that's an outrage");
				if (!canHaggle) {
					npcsay(script, player, n, "Well I can't go any cheaper than that mate",
						"I have a family to feed");
					say(script, player, n, "Ah well never mind");
				} else {
					npcsay(script, player, n, "Well, okay I'll go down to 18");
					bargained = true;
				}
			}
		} else if (chosenOption == 2) {
			say(script, player, n, "Hello I am in search of a quest");
			npcsay(script, player, n,
				"Sorry kiddo, I'm a fur trader not a damsel in distress");
		} else if (chosenOption == 3) {
			say(script, player, n, "Would you like to buy my fur?");
			npcsay(script, player, n, "Lets have a look at it");
			player.message("Baraek examines a fur");
			npcsay(script, player, n, "It's not in the best of condition",
				"I guess I could give 12 coins to take it off your hands");
			int opts = multi(script, player, n, "Yeah that'll do", "I think I'll keep hold of it actually");
			if (opts == 0) {
				mes(script, "You give Baraek a fur");
				delay(script, 3);
				mes(script, "And he gives you twelve coins");
				delay(script, 3);
				// The menu can land here with no fur held, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.FUR.id())) == -1) return;
				give(player, ItemId.COINS.id(), 12);
			} else if (opts == 1) {
				npcsay(script, player, n, "Oh ok", "Didn't want it anyway");
			}
		} else if (chosenOption == 4) {
			say(script, player, n, "Would you like to buy my grey wolf fur?");
			npcsay(script, player, n, "Grey wolf fur, now you're talking",
				"Hmm I'll give you 120 per fur, does that sound fair?");
			int wolfmenu = multi(script, player, n, false, //do not send over
				"Yep sounds fine", "No I almost got my throat torn out by a wolf to get this");
			if (wolfmenu == 0) {
				say(script, player, n, "Yep that sounds fine");
				int count = player.getCarriedItems().getInventory().countId(ItemId.GREY_WOLF_FUR.id());
				for (int i=0; i<count; i++) {
					// A wolf fur may be gone by the end of the wait, a deliberate deviation (design §2, U179).
					if (player.getCarriedItems().remove(new Item(ItemId.GREY_WOLF_FUR.id())) == -1) return;
					give(player, ItemId.COINS.id(), 120);
					delay(script);
				}
			} else if (wolfmenu == 1) {
				say(script, player, n, "No I almost got my throat torn out by a wolf to get this");
			}
		}

		if (bargained) {
			int sub_opts = multi(script, player, n, false, //do not send over
				"Okay here you go", "No thanks I'll leave it");
			if (sub_opts == 0) {
				if (!ifheld(player, ItemId.COINS.id(), 18)) {
					say(script, player, n, "Oh dear I don't seem to have enough money");
					npcsay(script, player, n, "Well I can't go any cheaper than that mate",
						"I have a family to feed");
					say(script, player, n, "Ah well never mind");
				} else {
					say(script, player, n, "Okay here you go");
					// The coins may be gone by the end of the line, a deliberate deviation (design §2, U179).
					if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 18)) == -1) return;
					player.message("You buy a fur from Baraek");
					var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.FUR.id()));
				}
			} else if (sub_opts == 1) {
				say(script, player, n, "No thanks, I'll leave it");
				npcsay(script, player, n, "It's your loss mate");
			}
		}
	}

	private boolean canGetInfoGang(Player player) {
		return player.getQuestStage(Quests.SHIELD_OF_ARRAV) == 2
				|| (player.getQuestStage(Quests.SHIELD_OF_ARRAV) == 3 && !player.getCache().hasKey("arrav_mission"));
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BARAEK.id();
	}

}

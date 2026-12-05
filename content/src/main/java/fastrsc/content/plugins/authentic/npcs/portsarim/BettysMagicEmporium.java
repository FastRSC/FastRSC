package fastrsc.content.plugins.authentic.npcs.portsarim;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.AbstractShop;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.config;
import static fastrsc.content.api.plugins.RuneScript.*;
import static fastrsc.content.plugins.custom.minigames.micetomeetyou.MiceQuestStates.*;
import fastrsc.content.runtime.Script;

public final class BettysMagicEmporium extends AbstractShop {

	private Shop shop = null;

	@Override
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return npc.getID() == NpcId.BETTY.id();
	}

	@Override
	public Shop[] getShops(World world) {
		return new Shop[]{getShop(world)};
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public Shop getShop() {
		return shop;
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc npc) {
		if (npc.getID() == NpcId.BETTY.id()) {
			npcsay(script, "Welcome to the magic emporium");

			ArrayList<String> options = new ArrayList<String>();
			options.add("Can I see your wares?");
			options.add("Sorry I'm not into magic");

			int questStage = -1;

			if (config(script).MICE_TO_MEET_YOU_EVENT && player.getCache().hasKey("mice_to_meet_you")) {
				questStage = player.getCache().getInt("mice_to_meet_you");
				if (questStage == EAK_CAN_TALK) {
					options.add("Your sister sent me");
				} else if (questStage == AGREED_TO_BRING_BETTY_INGREDIENTS) {
					options.add("About that spell...");
				} else if (questStage == GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS) {
					options.add("Teach me to cast the spell");
				}
			}

			int opt = multi(script, options.toArray(new String[0]));

			if (opt == 0) {
				npcsay(script, "Yes");
				openshop(script, getShop(player.getWorld()));
			} else if (opt == 1) {
				npcsay(script, "Send anyone my way who is");
			}

			// No packet manip on my watch
			if (config(script).MICE_TO_MEET_YOU_EVENT && opt == 2) {
				if (questStage == EAK_CAN_TALK || questStage == AGREED_TO_BRING_BETTY_INGREDIENTS) {
					miceToMeetYou(script, player, npc);
				} else if (questStage == GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS) {
					miceSpell(script, player, npc);
				}
			}
		}
	}

	public Shop getShop(World world) {
		if(shop == null) {
			shop = (world.getServer().getConfig().BASED_CONFIG_DATA >= 46 ?
				new Shop(false, 6000, 100, 75, 2, new Item(ItemId.FIRE_RUNE.id(),
					30), new Item(ItemId.WATER_RUNE.id(), 30), new Item(ItemId.AIR_RUNE.id(), 30), new Item(ItemId.EARTH_RUNE.id(),
					30), new Item(ItemId.MIND_RUNE.id(), 30), new Item(ItemId.BODY_RUNE.id(), 30), new Item(ItemId.EYE_OF_NEWT.id(),
					30), new Item(ItemId.BLUE_WIZARDSHAT.id(), 1), new Item(ItemId.BLACK_WIZARDSHAT.id(), 1)) :
				new Shop(false, 6000, 100, 75, 2, new Item(ItemId.FIRE_RUNE.id(),
					30), new Item(ItemId.WATER_RUNE.id(), 30), new Item(ItemId.AIR_RUNE.id(), 30), new Item(ItemId.EARTH_RUNE.id(),
					30), new Item(ItemId.MIND_RUNE.id(), 30), new Item(ItemId.BODY_RUNE.id(), 30), new Item(ItemId.EYE_OF_NEWT.id(),
					2), new Item(ItemId.BLUE_WIZARDSHAT.id(), 1), new Item(ItemId.BLACK_WIZARDSHAT.id(), 1)));
		}
		return shop;
	}

	private void miceToMeetYou(Script script, final Player player, final Npc npc) {
		if (!ifheld(script, ItemId.EAK_THE_MOUSE.id(), 1)) {
			mes(script, "Oh no! You seem to have lost Eak!");
			delay(script, 3);
			mes(script, "Maybe you should go back to Hetty");
			delay(script, 3);
			mes(script, "And see if she knows where to find them");
			return;
		}

		if (ifvar(script, "mice_to_meet_you", EAK_CAN_TALK)) {
			mes(script, "Betty starts when you mention her sister");
			delay(script, 3);
			npcsay(script, "My sister?",
				"Tell her I'll pay her back next week");

			if (multi(script, "What?", "Uh okay") == -1) return;

			npcsay(script, "Oh",
				"Aggie didn't send you to collect the money I owe her?");
			mes(script, "Betty lets out a long sigh");
			delay(script, 3);
			npcsay(script, "Alright then, what do you need?");

			if (multi(script, "I need to enchant this mouse", "Nothing, nevermind") != 0) return;

			say(script, "Hetty said that you've been working on a way to protect rodents",
				"from Death's magic");
			mes(script, "You show Eak to Betty");
			delay(script, 3);
			mes(script, "@yel@Eak the Mouse: Hello!");
			delay(script, 3);
			npcsay(script, "Oh yes",
				"I'm pretty sure I've got it all figured out",
				"Only thing I'm missing is the ingredients");

			int option = multi(script, "Of course you are",
				"I could help you gather them");

			if (option == 0) {
				mes(script, "Betty continues talking as though she didn't hear you");
				delay(script, 3);
			} else if (option == 1) {
				npcsay(script, "Excellent");
			} else return;

			npcsay(script, "It's quite technicall really",
				"But you bring me the ingredients, and I'll teach it to you",
				"All I'll need is 10 body runes,",
				"1 eye of a newt,",
				"And you'll need to be wearing a wizardshat");

			option = multi(script, "Alright then",
				"Hang on, don't you sell all those things?");
			if (option < 0 || option > 1) {
				return;
			} else if (option == 0) {
				setvar(script, "mice_to_meet_you", AGREED_TO_BRING_BETTY_INGREDIENTS);
				return;
			} else if (option == 1) {
				npcsay(script, "Ah, would you look at that?",
					"It seems that I do",
					"How convenient for you");
				say(script, "Can't we just use what you already have in stock?");
				npcsay(script, "Don't be ridiculous!",
					"I'm not going to use my merchandise",
					"Times are tough enough as it is without rat tails");
				option = multi(script, "But this is to stop Death from killing all the rats...!",
					"How much do you really owe your sister...");
				if (option == 0) {
					npcsay(script, "I need the money");
				} else if (option == 1) {
					npcsay(script, "Not much");
				} else {
					return;
				}
				npcsay(script, "I bought a bunch of black dyes for my wizardshats and if I don't pay her soon");
				npcsay(script, "she's likely to turn me into frog...");
				say(script, "Alright, I'll pay");
				setvar(script, "mice_to_meet_you", AGREED_TO_BRING_BETTY_INGREDIENTS);
				return;
			}
		} else if (ifvar(script, "mice_to_meet_you", AGREED_TO_BRING_BETTY_INGREDIENTS)) {
			if (ifheld(script, ItemId.BODY_RUNE.id(), 10)
				&& ifheld(script, ItemId.EYE_OF_NEWT.id(), 1)) {
				if (isHoldingHat(script)) {
					npcsay(script, "It looks like you have everything",
						"But you need to be wearing the hat for the spell");
					return;
				}
				int hatType = isWearingHat(player);
				if (hatType != -1) {
					say(script, "I have everything that you asked for");
					npcsay(script, "Good, good!");
					if (hatType == ItemId.BLACK_WIZARDSHAT.id()) {
						npcsay(script, "And such good taste in fashion too");
					}
					mes(script, "You hand Betty the runes and eye");
					// The runes or the eye may be gone by the end of the talk, a deliberate deviation (design §2, U182).
					if (!ifheld(script, ItemId.BODY_RUNE.id(), 10) || !ifheld(script, ItemId.EYE_OF_NEWT.id(), 1)) return;
					remove(script, ItemId.EYE_OF_NEWT.id(), 1);
					remove(script, ItemId.BODY_RUNE.id(), 10);
					setvar(script, "mice_to_meet_you", GIVEN_BETTY_IMMORTAL_MOUSE_INGREDIENTS);
					delay(script, 3);
					mes(script, "She takes them and puts them away in a drawer");
					delay(script, 3);
					say(script, "Don't we need those for the spell?");
					npcsay(script, "Don't worry about it, my sweet");
					miceSpell(script, player, npc);
					return;
				}
			}

			npcsay(script, "It doesn't look like you have everything yet",
				"I can't teach you the spell unless you bring everything I've asked for");
			npcsay(script, "All I'll need is 10 body runes,",
				"1 eye of a newt,",
				"And you'll need to be wearing a wizardshat");
		}
	}

	private void miceSpell(Script script, final Player player, final Npc npc) {
		if (!ifheld(script, ItemId.EAK_THE_MOUSE.id(), 1)) {
			mes(script, "Oh no! You seem to have lost Eak!");
			delay(script, 3);
			mes(script, "Maybe you should go back to Hetty");
			delay(script, 3);
			mes(script, "And see if she knows where to find them");
			return;
		}

		npcsay(script, "I will now teach you how to cast the spell",
			"This spell is very powerful, evil magic",
			"Are you ready?");

		int option = multi(script, "I was born ready",
			"As ready as I'll ever be",
			"I need a moment to prepare");

		if (option == 2 || option == -1) return;

		npcsay(script, "Alright",
			"All you have to do is hold Eak in your hands");
		mes(script, "You take Eak in your hands");
		delay(script, 3);
		mes(script, "They look a little nervous");
		delay(script, 3);
		npcsay(script, "Close your eyes");
		mes(script, "You close your eyes");
		delay(script, 3);
		npcsay(script, "Concentrate hard");
		mes(script, "You screw up your face in concentration");
		delay(script, 3);
		npcsay(script, "And repeat after me",
			"Custodire");
		option = multi(script, "Custodire", "Custodian", "Custody");
		if (option == -1) return;
		else if (option != 0) {
			messUp(script);
			return;
		}

		mes(script, "You start to feel breeze around the room");
		delay(script, 3);
		npcsay(script, "Mus");
		option = multi(script, "Mush", "Nus", "Mus");
		if (option == -1) return;
		else if (option != 2) {
			messUp(script);
			return;
		}

		mes(script, "You feel Eak squirm a bit in your hands");
		delay(script, 3);
		npcsay(script, "Brassica!");
		option = multi(script, "Cabbage", "Brassica", "Coleslaw");
		if (option == -1) return;
		else if (option != 1) {
			messUp(script);
			return;
		}

		mes(script, "Eak stops squirming");
		delay(script, 3);
		mes(script, "The breeze stops");
		delay(script, 3);
		mes(script, "You feel very powerful after having cast such a complex spell");
		delay(script, 3);
		ActionSender.sendSound(player, "advance");
		mes(script, "@gre@You just advanced 99 EvilMagic level");
		mes(script, "@gre@Too bad it isn't a skill anymore");
		delay(script, 3);
		npcsay(script, "You can open your eyes now");
		mes(script, "You do so");
		delay(script, 3);
		npcsay(script, "Eak is now protected from Death's magic",
			"You should ask them what they think you should do next",
			"If you find anything, go talk to Aggie in Draynor",
			"She's cleverer than me and could probably think of something",
			"I don't think I'll be of any more help");
		setvar(script, "mice_to_meet_you", EAK_IS_IMMORTAL);
	}

	private void messUp(Script script) {
		npcsay(script, "No no!",
			"That's not what I said",
			"We'll have to start all over",
			"Speak to me again when you can do what you're told");
	}

	private boolean isHoldingHat(Script script) {
		int[] hatIds = {
			ItemId.BLUE_WIZARDSHAT.id(),
			ItemId.BLACK_WIZARDSHAT.id()
		};

		for (int hatId : hatIds) {
			if (ifheld(script, hatId, 1)) return true;
		}

		return false;
	}

	private int isWearingHat(final Player player) {
		if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.BLUE_WIZARDSHAT.id()))
			return ItemId.BLUE_WIZARDSHAT.id();
		if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.BLACK_WIZARDSHAT.id()))
			return ItemId.BLACK_WIZARDSHAT.id();
		return -1;
	}
}

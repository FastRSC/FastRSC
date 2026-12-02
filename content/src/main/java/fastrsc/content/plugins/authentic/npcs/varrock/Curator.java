package fastrsc.content.plugins.authentic.npcs.varrock;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.plugins.custom.minigames.ArmyOfObscurity;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;

import java.util.ArrayList;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class Curator implements TalkNpcTrigger, UseNpcTrigger {
	public boolean blockTalkNpc(final Player player, final Npc npc) {
		return npc.getID() == NpcId.CURATOR.id();
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		npcsay(script, player, n, "Welcome to the museum of Varrock");
		if (player.getCarriedItems().hasCatalogID(ItemId.BROKEN_SHIELD_ARRAV_1.id()) && player.getCarriedItems().hasCatalogID(ItemId.BROKEN_SHIELD_ARRAV_2.id())) {
			// curator authentically does not check if you already have a certificate in your inventory before triggering this
			if (player.getQuestStage(Quests.SHIELD_OF_ARRAV) == 5) {
				say(script, player, n,
					"I have retrieved the shield of Arrav and I would like to claim my reward");
				npcsay(script, player, n, "The shield of Arrav?", "Let me see that");
				mes(script, "The curator peers at the shield");
				delay(script, 3);
				npcsay(script, player,
					n,
					"This is incredible",
					"That shield has been missing for about twenty five years",
					"Well give me the shield",
					"And I'll write you out a certificate",
					"Saying you have returned the shield",
					"So you can claim your reward from the king");
				say(
				script, 	player,
					n,
					"Can I have two certificates?",
					"I needed significant help from a friend to get the shield",
					"We'll split the reward");
				npcsay(script, player, n, "Oh ok");
				mes(script, "You hand over the shield parts");
				delay(script, 3);
				// The shield halves may be gone by the end of the wait, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.BROKEN_SHIELD_ARRAV_1.id(), 1) || !ifheld(player, ItemId.BROKEN_SHIELD_ARRAV_2.id(), 1)) return;
				var _ = player.getCarriedItems().remove(new Item(ItemId.BROKEN_SHIELD_ARRAV_1.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.BROKEN_SHIELD_ARRAV_2.id()));
				mes(script, "The curator writes out two certificates");
				delay(script, 3);
				give(player, ItemId.CERTIFICATE.id(), 1);
				give(player, ItemId.CERTIFICATE.id(), 1);
				npcsay(script, player, n, "Take these to the king",
					"And he'll pay you both handsomely");

				return;
			}
		} else if (player.getCarriedItems().hasCatalogID(ItemId.BROKEN_SHIELD_ARRAV_1.id()) || player.getCarriedItems().hasCatalogID(ItemId.BROKEN_SHIELD_ARRAV_2.id())) {
			if (player.getQuestStage(Quests.SHIELD_OF_ARRAV) == 5 || player.getQuestStage(Quests.SHIELD_OF_ARRAV) < 0) {
				// possible this triggers always, but confirmed that it does occur authentically after the quest is complete. (state < 0)
				say(script, player, n,
						"I have half the shield of Arrav here",
						"Can I get a reward");
				npcsay(script, player, n, "Well it might be worth a small reward",
						"The entire shield would me worth much much more");
				say(script, player, n,
						"Ok I'll hang onto it",
						"And see if I can find the other half");
				return;
			}
		}

		ArrayList<String> options = new ArrayList<>();
		options.add("Have you any interesting news?");
		options.add("Do you know where I could find any treasure?");

		// Halloween 2024
		if (config(script).ARMY_OF_OBSCURITY) {
			if (ArmyOfObscurity.getStage(player) == ArmyOfObscurity.STAGE_OFF_TO_MUSEUM) {
				options.add("Do you have any ancient amulets lying around?");
			} else if ((ArmyOfObscurity.getStage(player) == ArmyOfObscurity.STAGE_COMPLETED || ArmyOfObscurity.getStage(player) >= ArmyOfObscurity.STAGE_OBTAINED_AMULET)
				&& !ifheld(player, ItemId.ZOMBITE_AMULET.id(), 1) && !player.getCarriedItems().getEquipment().hasEquipped(ItemId.ZOMBITE_AMULET.id())) {
				options.add("I've lost the amulet you gave me");
			}
		}

		int option = multi(script, player, n, options.toArray(new String[0]));

		if (option == 0) {
			npcsay(script, player, n, "No, I'm only interested in old stuff");
		}

		else if (option == 1) {
			npcsay(script, player, n, "This museum is full of treasures");
			say(script, player, n, "No, I meant treasures for me");
			npcsay(script, player, n, "Any treasures this museum knows about",
				"It aquires");
		}

		else if (config(script).ARMY_OF_OBSCURITY && option == 2) {
			if (ArmyOfObscurity.getStage(player) == ArmyOfObscurity.STAGE_OFF_TO_MUSEUM) {
				npcsay(script, player, n, "Ancient amulets you say?",
					"Typically no",
					"But a strange man tried to put an amulet in one of my display cases",
					"He insisted that it was ancient and valuable",
					"I confiscated the amulet and had him forcefully removed",
					"I can't have such hysterics in my museum",
					"The amulet looks neither ancient nor valuable though",
					"You can have it if you want");
				mes(script, "The museum curator hands you the amulet");
				delay(script, 5);
				give(player, ItemId.ZOMBITE_AMULET.id(), 1);
				ArmyOfObscurity.setStage(player, ArmyOfObscurity.STAGE_OBTAINED_AMULET);
			} else if (ArmyOfObscurity.getStage(player) >= ArmyOfObscurity.STAGE_OBTAINED_AMULET) {
				npcsay(script, player, n, "Luckily for you",
					"It seems like trinkets have a way of finding their way back to me",
					"Try to be more careful from now on");
				mes(script, "The museum curator hands you the amulet");
				delay(script, 5);
				give(player, ItemId.ZOMBITE_AMULET.id(), 1);
			} else if (ArmyOfObscurity.getStage(player) == ArmyOfObscurity.STAGE_COMPLETED) {
				npcsay(script, player, n, "Luckily for you",
					"I found it smuggled into one of my display cases...",
					"Are you sure you weren't the one that put it there?");
				say(script, player, n, "no, it wasn't me");
				npcsay(script, player, n, "I hope it doesn't keep coming back then",
					"Please try to be more careful from now on");
				mes(script, "The museum curator hands you the amulet");
				delay(script, 5);
				give(player, ItemId.ZOMBITE_AMULET.id(), 1);
			}
		}
	}

	@Override
	public boolean blockUseNpc(Player player, Npc n, Item item) {
		if (n.getID() == NpcId.CURATOR.id() && (item.getCatalogId() == ItemId.UNSTAMPED_LETTER_OF_RECOMMENDATION.id()
			|| item.getCatalogId() == ItemId.LEVEL_1_CERTIFICATE.id()
			|| item.getCatalogId() == ItemId.LEVEL_2_CERTIFICATE.id()
			|| item.getCatalogId() == ItemId.LEVEL_3_CERTIFICATE.id())) {
			return true;
		}
		return false;
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc n, Item item) {
		if (n.getID() == NpcId.CURATOR.id()) {
			if (item.getCatalogId() == ItemId.UNSTAMPED_LETTER_OF_RECOMMENDATION.id()) {
				say(script, player, n, "I have been given this by the examiner at the digsite",
					"Can you stamp this for me ?");
				npcsay(script, player, n, "What have we here ?",
					"A letter of recommendation indeed",
					"Normally I wouldn't do this",
					"But in this instance I don't see why not",
					"There you go, good luck student...");
				// The letter may be gone by the end of the dialogue, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.UNSTAMPED_LETTER_OF_RECOMMENDATION.id())) == -1) return;
				give(player, ItemId.STAMPED_LETTER_OF_RECOMMENDATION.id(), 1);
				npcsay(script, player, n, "Be sure to come back and show me your certificates",
					"I would like to see how you get on");
				say(script, player, n, "Okay, I will, thanks, see you later");
			} else if (item.getCatalogId() == ItemId.STAMPED_LETTER_OF_RECOMMENDATION.id()) {
				npcsay(script, player, n, "No, I don't want it back, thankyou");
			} else if (item.getCatalogId() == ItemId.LEVEL_1_CERTIFICATE.id()) {
				say(script, player, n, "Look what I have been awarded");
				var _ = player.getCarriedItems().remove(new Item(ItemId.LEVEL_1_CERTIFICATE.id()));
				npcsay(script, player, n, "Well that's great, well done",
					"I'll take that for safekeeping",
					"Come and tell me when you are the next level");
			} else if (item.getCatalogId() == ItemId.LEVEL_2_CERTIFICATE.id()) {
				say(script, player, n, "Look, I am level 2 now...");
				npcsay(script, player, n, "Excellent work!");
				var _ = player.getCarriedItems().remove(new Item(ItemId.LEVEL_2_CERTIFICATE.id()));
				npcsay(script, player, n, "I'll take that for safekeeping",
					"Remember to come and see me when you have graduated");
			} else if (item.getCatalogId() == ItemId.LEVEL_3_CERTIFICATE.id()) {
				say(script, player, n, "Look at this certificate, curator...");
				npcsay(script, player, n, "Well well, a level 3 graduate!",
					"I'll keep your certificate safe for you",
					"I feel I must reward you for your work...",
					"What would you prefer, something to eat or drink ?");
				int menu = multi(script, player, n,
					"Something to eat please",
					"Something to drink please");
				if (menu == 0) {
					// The certificate may be gone by the end of the menu, a deliberate deviation (design §2, U179).
					if (player.getCarriedItems().remove(new Item(ItemId.LEVEL_3_CERTIFICATE.id())) == -1) return;
					npcsay(script, player, n, "Very good, come and eat this cake I baked");
					say(script, player, n, "Yum, thanks!");
					give(player, ItemId.CHOCOLATE_CAKE.id(), 1);
				} else if (menu == 1) {
					// The certificate may be gone by the end of the menu, a deliberate deviation (design §2, U179).
					if (player.getCarriedItems().remove(new Item(ItemId.LEVEL_3_CERTIFICATE.id())) == -1) return;
					npcsay(script, player, n, "Certainly, have this...");
					give(player, ItemId.FRUIT_BLAST.id(), 1);
					say(script, player, n, "A cocktail ?");
					npcsay(script, player, n, "It's a new recipie from the gnome kingdom",
						"You'll like it I'm sure");
					say(script, player, n, "Cheers!");
					npcsay(script, player, n, "Cheers!");
				}
			}
		}
	}
}

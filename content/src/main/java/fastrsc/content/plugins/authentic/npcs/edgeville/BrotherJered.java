package fastrsc.content.plugins.authentic.npcs.edgeville;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;

import java.util.ArrayList;
import java.util.Optional;

import static fastrsc.content.api.plugins.RuneScript.*;
import static fastrsc.content.api.plugins.Functions.config;
import fastrsc.content.runtime.Script;

public class BrotherJered implements TalkNpcTrigger, UseNpcTrigger {

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		ArrayList<String> options = new ArrayList<String>();
		options.add("What can you do to help a bold adventurer like myself?");
		options.add("Praise be to Saradomin");
		if (config(script).WANT_CUSTOM_SPRITES) {
			options.add("That cape is quite extravagant for a monk");
		}
		int option = multi(script, options.toArray(new String[0]));
		if (option == 0) {
			if (!player.getCarriedItems().hasCatalogID(ItemId.UNBLESSED_HOLY_SYMBOL.id(), Optional.of(false))
				&& !player.getCarriedItems().hasCatalogID(ItemId.UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN.id(), Optional.of(false))) {
				npcsay(script, "If you have a silver star",
						"Which is the holy symbol of Saradomin",
						"Then I can bless it",
						"Then if you are wearing it",
						"It will help you when you are praying");
			} else if (player.getCarriedItems().hasCatalogID(ItemId.UNBLESSED_HOLY_SYMBOL.id(), Optional.of(false))) {
				npcsay(script, "Well I can bless that star of Saradomin you have");
				int sub_option = multi(script, false, //do not send over
						"Yes Please", "No thankyou");
				if (sub_option == 0) {
					// The symbol may be gone by the end of the menu, a deliberate deviation (design §2, U179).
					if (player.getCarriedItems().remove(new Item(ItemId.UNBLESSED_HOLY_SYMBOL.id())) == -1) return;
					say(script, "Yes Please");
					mes(script, "You give Jered the symbol");
					delay(script, 3);
					mes(script, "Jered closes his eyes and places his hand on the symbol");
					delay(script, 3);
					mes(script, "He softly chants");
					delay(script, 3);
					mes(script, "Jered passes you the holy symbol");
					delay(script, 3);
					give(script, ItemId.HOLY_SYMBOL_OF_SARADOMIN.id(), 1);
				} else if (sub_option == 1) {
					say(script,  "No Thankyou");
				}
			} else if (player.getCarriedItems().hasCatalogID(ItemId.UNSTRUNG_HOLY_SYMBOL_OF_SARADOMIN.id(), Optional.of(false))) {
				npcsay(script, "Well if you put a string on that holy symbol",
						"I can bless it for you\"");
			}
		} else if (option == 1) {
			npcsay(script, "Yes praise he who brings life to this world");
		} else if (config(script).WANT_CUSTOM_SPRITES && option == 2) {
			prayerCape(script, player, npc);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.BROTHER_JERED.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		if (item.getCatalogId() == ItemId.CROWN_OF_THE_HERBALIST.id()) {
			if (!player.getCache().hasKey("herbalistcrown")) {
				npcsay(script, "I see you have an uncharged crown",
					"Capable of purifying herbs back into nature",
					"I will charge it for you");
				player.getCache().set("herbalistcrown", 0);
			} else {
				npcsay(script, "Your crown already holds charges");
			}
		}
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.BROTHER_JERED.id() && item.getCatalogId() == ItemId.CROWN_OF_THE_HERBALIST.id();
	}

	public void prayerCape(Script script, final Player player, final Npc npc) {
		npcsay(script, "Ah yes",
			"This cape shows devotion to Saradomin",
			"It is customarily given to those who are truly committed");

		if (player.getSkills().getMaxStat(Skill.PRAYER.id()) < 99) return;

		npcsay(script, "It looks like you might be worthy to be the next recipient");

		int choice = 1;
		while (choice == 1) {
			choice = multi(script, "Wow, what an honor",
				"What can it do?");
			if (choice == 1) {
				npcsay(script, "By wearing this cape, you show your devotion to the gods",
					"Your prayers to the gods will endure longer",
					"Also, when you show your respect to the deceased...",
					"...you will receive additional favor from the gods");
			}
		}
		if (choice == 0) {
			npcsay(script, "I will bestow upon you a similar cape to the one I wear",
				"All I ask in return is that you donate 99,000 coins to the monastery",
				"So that we may continue the good works of Saradomin",
				"What say you?");
			if (multi(script, "Sounds fair enough", "No thankyou") == 0) {
				if (ifheld(script, ItemId.COINS.id(), 99000)) {
					remove(script, ItemId.COINS.id(), 99000);
					mes(script, "Brother Jered accepts your generous donation");
					delay(script, 3);
					mes(script, "And gives a cape exactly like the one he is wearing");
					give(script, ItemId.PRAYER_CAPE.id(), 1);
					delay(script, 3);
					npcsay(script, "May Saradomin's light illuminate your path");
				} else {
					say(script, "Except I don't have enough coins on me",
						"I'll have to come back later");
					npcsay(script, "I will be here",
						"Gods be with you");
				}
			}
		}
	}
}

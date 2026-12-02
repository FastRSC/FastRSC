package fastrsc.content.plugins.authentic.quests.members.shilovillage;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import java.util.Optional;
import java.util.concurrent.TimeUnit;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class ShiloVillageTombDolmen implements QuestInterface, OpLocTrigger, UseLocTrigger {

	private static final int TOMB_DOLMEN = 689;

	@Override
	public int getQuestId() {
		return Quests.SHILO_VILLAGE;
	}

	@Override
	public String getQuestName() {
		return "Shilo village (members)";
	}

	@Override
	public int getQuestPoints() {
		return Quest.SHILO_VILLAGE.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, Player player) {
		/* REMOVE CACHES AFTER QUEST COMPLETE THAT NO LONGER IS USED */
		if (player.getCache().hasKey("obtained_shilo_info")) {
			player.getCache().remove("obtained_shilo_info");
		}
		if (player.getCache().hasKey("coins_shilo_cave")) {
			player.getCache().remove("coins_shilo_cave");
		}
		if (player.getCache().hasKey("can_chisel_bone")) {
			player.getCache().remove("can_chisel_bone");
		}
		if (player.getCache().hasKey("tomb_door_shilo")) {
			player.getCache().remove("tomb_door_shilo");
		}
		if (player.getCache().hasKey("SV_DIG_LIT")) {
			player.getCache().remove("SV_DIG_LIT");
		}
		if (player.getCache().hasKey("SV_DIG_ROPE")) {
			player.getCache().remove("SV_DIG_ROPE");
		}
		if (player.getCache().hasKey("SV_DIG_BUMP")) {
			player.getCache().remove("SV_DIG_BUMP");
		}
		if (player.getCache().hasKey("dolmen_zombie")) {
			player.getCache().remove("dolmen_zombie");
		}
		if (player.getCache().hasKey("dolmen_skeleton")) {
			player.getCache().remove("dolmen_skeleton");
		}
		if (player.getCache().hasKey("dolmen_ghost")) {
			player.getCache().remove("dolmen_ghost");
		}
		player.message("Well Done!");
		player.message("You have completed the Shilo Village Quest.");
		player.message("You gain some experience in crafting.");
		final QuestReward reward = Quest.SHILO_VILLAGE.reward();
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == TOMB_DOLMEN;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == TOMB_DOLMEN) {
			if (player.getQuestStage(Quests.SHILO_VILLAGE) == -1) {
				player.message("You find nothing on the Dolmen.");
				return;
			}
			if (command.equalsIgnoreCase("Look")) {
				mes(script, "The Dolmen is intricately decorated with the family");
				delay(script, 3);
				mes(script, "symbol of two crossed palm trees .");
				delay(script, 3);
				if (player.getQuestStage(Quests.SHILO_VILLAGE) == 8) {
					player.message("There is nothing on the Dolmen.");
					return;
				}
				if (player.getCarriedItems().hasCatalogID(ItemId.SWORD_POMMEL.id(), Optional.empty())
					&& player.getCarriedItems().hasCatalogID(ItemId.LOCATING_CRYSTAL.id(), Optional.empty())) {
					player.message("There is nothing on the Dolmen.");
				} else if (player.getCarriedItems().hasCatalogID(ItemId.SWORD_POMMEL.id(), Optional.empty())
					|| player.getCarriedItems().hasCatalogID(ItemId.LOCATING_CRYSTAL.id(), Optional.empty())) {
					player.message("You can see an item on the Dolmen");
				} else {
					player.message("You can see that there are some items on the Dolmen.");
				}
			} else if (command.equalsIgnoreCase("Search")) {
				mes(script, "The Dolmen is intricately decorated with the symbol of");
				delay(script, 3);
				mes(script, "two crossed palm trees. It might be the family crest?");
				delay(script, 3);
				if (player.getCarriedItems().hasCatalogID( ItemId.SWORD_POMMEL.id(), Optional.empty())
					&& player.getCarriedItems().hasCatalogID(ItemId.LOCATING_CRYSTAL.id(), Optional.empty())) {
					mes(script, "There is nothing on the Dolmen.");
					delay(script, 3);
				} else if (player.getCarriedItems().hasCatalogID(ItemId.SWORD_POMMEL.id(), Optional.empty())
					|| player.getCarriedItems().hasCatalogID(ItemId.LOCATING_CRYSTAL.id(), Optional.empty())) {
					mes(script, "You can see an item on the Dolmen");
					delay(script, 3);
				} else {
					mes(script, "You can see that there are some items on the Dolmen.");
					delay(script, 3);
				}
				if (!player.getCarriedItems().hasCatalogID(ItemId.SWORD_POMMEL.id(), Optional.empty())
					&& !player.getCarriedItems().hasCatalogID(ItemId.BONE_BEADS.id(), Optional.empty())) { // SWORD POMMEL
					mes(script, "You find a rusty sword with an ivory pommel.");
					delay(script, 3);
					player.message("You take the pommel and place it into your inventory.");
					give(player, ItemId.SWORD_POMMEL.id(), 1);
					delay(script);
				}
				if (!player.getCarriedItems().hasCatalogID(ItemId.LOCATING_CRYSTAL.id(), Optional.empty())) { // crystal
					mes(script, "You find a Crystal Sphere ");
					delay(script, 3);
					give(player, ItemId.LOCATING_CRYSTAL.id(), 1);
				}
				mes(script, "You find some writing on the dolmen,");
				delay(script, 3);
				if (!player.getCarriedItems().hasCatalogID(ItemId.BERVIRIUS_TOMB_NOTES.id(), Optional.empty()) && player.getCache().hasKey("dropped_writing")) {
					mes(script, "You would need some Papyrus and Charcoal");
					delay(script, 3);
					player.message("to take more notes from this Dolmen!");
				} else if (!player.getCarriedItems().hasCatalogID(ItemId.BERVIRIUS_TOMB_NOTES.id(), Optional.empty()) && !player.getCache().hasKey("dropped_writing")) {
					mes(script, "you grab some nearby scraps of delicate paper together ");
					delay(script, 3);
					mes(script, "and copy the text as best you can and collect");
					delay(script, 3);
					player.message("them together as a scroll");
					give(player, ItemId.BERVIRIUS_TOMB_NOTES.id(), 1);
				}
			}
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == TOMB_DOLMEN;
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == TOMB_DOLMEN) {
			switch (ItemId.getById(item.getCatalogId())) {
				case PAPYRUS:
					if (player.getCarriedItems().hasCatalogID(ItemId.BERVIRIUS_TOMB_NOTES.id(), Optional.of(false))) {
						player.message("You already have Bervirius Tomb Notes in your inventory.");
					} else {
						mes(script, "You try to take some new notes on the delicate papyrus.");
						delay(script, 3);
						if (!player.getCarriedItems().hasCatalogID(ItemId.A_LUMP_OF_CHARCOAL.id(), Optional.of(false))) {
							player.message("You need some charcoal to make notes.");
							return;
						}
						mes(script, "You use the charcoal and the Papyrus to make some new notes.");
						delay(script, 3);
						player.message("You collect the notes together as a scroll.");
						// The papyrus or the charcoal may be gone by the end of the note-taking, a deliberate deviation (design §2, U179).
						if (!ifheld(player, ItemId.PAPYRUS.id(), 1) || !ifheld(player, ItemId.A_LUMP_OF_CHARCOAL.id(), 1)) return;
						var _ = player.getCarriedItems().remove(new Item(ItemId.PAPYRUS.id()));
						var _ = player.getCarriedItems().remove(new Item(ItemId.A_LUMP_OF_CHARCOAL.id()));
						give(player, ItemId.BERVIRIUS_TOMB_NOTES.id(), 1);
					}
					break;
				case RASHILIYA_CORPSE: // COMPLETE QUEST - RASHILIYIA CORPSE
					if (player.getQuestStage(Quests.SHILO_VILLAGE) == 8) {
						player.message("You carefully place Rashiliyia's remains on the Dolmen.");
						delay(script, 2);
						player.message("You feel a strange vibration in the air.");
						Npc rash = addnpc(player.getWorld(), NpcId.RASHILIYIA.id(), player.getX(), player.getY(), (int) TimeUnit.SECONDS.toMillis(60));
						if (rash != null) {
							rash.teleport(rash.getX() + 1, rash.getY());
							npcsay(script, player, rash, "You have my gratitude for releasing my spirit.",
								"I have suffered a vengeful and evil existence.",
								"I was tricked by Zamorak. He returned my son to me as an undead Creature.",
								"My hatred and bitterness corrupted me.",
								"I tried too destroy all life...now I am released.",
								"And am grateful to contemplate eternal rest...");
							mes(script, "Without warning the spirit of Rashiliyia disapears.");
							delay(script, 3);
							rash.remove();
						}
						// The remains may be gone by the end of the wait, a deliberate deviation (design §2, U182).
						if (player.getCarriedItems().remove(new Item(ItemId.RASHILIYA_CORPSE.id())) == -1) return;
						player.sendQuestComplete(script, Quests.SHILO_VILLAGE);
					}
					break;
				default:
					player.message("Nothing interesting happens");
					break;
			}
		}
	}
}

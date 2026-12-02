package fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;
import java.util.concurrent.TimeUnit;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LegendsQuestInvAction implements OpInvTrigger, UseInvTrigger {

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return inArray(item.getCatalogId(),
			ItemId.SCRIBBLED_NOTES.id(), ItemId.SCRAWLED_NOTES.id(), ItemId.SCATCHED_NOTES.id(),
			ItemId.ROUGH_SKETCH_OF_A_BOWL.id(), ItemId.SHAMANS_TOME.id(), ItemId.BOOKING_OF_BINDING.id(),
			ItemId.YOMMI_TREE_SEED.id(), ItemId.GERMINATED_YOMMI_TREE_SEED.id(),
			ItemId.A_RED_CRYSTAL.id(), ItemId.HOLY_FORCE_SPELL.id(),
			ItemId.GILDED_TOTEM_POLE.id(), ItemId.GUJUO_POTION.id());
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() == ItemId.GUJUO_POTION.id()) {
			player.message("Are you sure you want to drink this?");
			int drink = multi(script, player,
				"Yes, I'm sure...",
				"No, I've had second thoughts...");
			if (drink == 0) {
				if (player.getCarriedItems().remove(new Item(ItemId.GUJUO_POTION.id())) == -1) return;
				player.message("You drink the potion...");
				give(player, ItemId.EMPTY_VIAL.id(), 1);
				if (!player.getCache().hasKey("gujuo_potion")) {
					player.getCache().store("gujuo_potion", true);
				}
				say(script, player, null, "Mmmm.....");
				delay(script, 2);
				player.message("It tastes sort of strange...like fried oranges...");
				say(script, player, null, ".....!.....");
				delay(script, 2);
				player.message("You feel somehow different...");
				delay(script, 2);
				say(script, player, null, "Let's just hope that this isn't a placibo!");
			} else if (drink == 1) {
				player.message("You decide against drinking the potion...");
			}
		}
		else if (item.getCatalogId() == ItemId.GILDED_TOTEM_POLE.id()) {
			mes(script, "This totem pole is utterly awe inspiring.");
			delay(script, 2);
			mes(script, "Perhaps you should show it to Radimus Erkle...");
			delay(script, 2);
		}
		else if (item.getCatalogId() == ItemId.HOLY_FORCE_SPELL.id()) {
			Npc n = ifnearvisnpc(script, player, NpcId.ECHNED_ZEKIN.id(), 5);
			if (n != null && player.getQuestStage(Quests.LEGENDS_QUEST) == 7) {
				mes(script, "You thrust the Holy Force spell in front of the spirit.");
				delay(script, 3);
				mes(script, n, "A bright, holy light streams out from the paper spell.");
				delay(script, 2);
				if (player.getCache().hasKey("already_cast_holy_spell")) {
					npcsay(script, player, n, "Argghhhhh...not again....!");
				} else {
					npcsay(script, player, n, "Argghhhhh...noooooo!");
					player.getCache().store("already_cast_holy_spell", true);
				}
				mes(script, n, "The spirit lets out an unearthly, blood curdling scream...");
				delay(script, 2);
				int formerNpcX = n.getX();
				int formerNpcY = n.getY();
				if (n != null)
					n.remove();
				Npc second_nezikchened = addnpc(NpcId.NEZIKCHENED.id(), formerNpcX, formerNpcY, (int)TimeUnit.SECONDS.toMillis(500), player);
				if (second_nezikchened != null) {
					mes(script, second_nezikchened, "The spell seems to weaken the Demon.");
					delay(script);
					second_nezikchened.getSkills().setLevel(Skill.DEFENSE.id(), second_nezikchened.getSkills().getLevel(Skill.DEFENSE.id()) - 5);
					if (player.getCache().hasKey("ran_from_2nd_nezi")) {
						second_nezikchened.getUpdateFlags().setChatMessage(new ChatMessage(second_nezikchened, "So you have returned and I am prepared for you now!", player));
					} else {
						second_nezikchened.getUpdateFlags().setChatMessage(new ChatMessage(second_nezikchened, "Now I am revealed to you Vacu, so shall ye perish.", player));
					}
					second_nezikchened.startCombat(player);
					int newPray = (int) Math.ceil((double) player.getSkills().getLevel(Skill.PRAYER.id()) / 2);
					if (player.getSkills().getLevel(Skill.PRAYER.id()) - newPray < 30) {
						mes(script, "A sense of fear comes over you ");
						delay(script, 2);
						mes(script, "You feel a sense of loss...");
						delay(script, 2);
					} else {
						mes(script, "An intense sense of fear comes over you ");
						delay(script, 2);
						mes(script, "You feel a great sense of loss...");
						delay(script, 2);
					}
					player.getSkills().setLevel(Skill.PRAYER.id(), newPray);
					if (player.getCache().hasKey("ran_from_2nd_nezi")) {
						delay(script, 11);
						mes(script, "The Demon takes out a dark dagger and throws it at you...");
						delay(script, 2);
						if (DataConversions.random(script, 0, 1) == 1) {
							mes(script, "The dagger hits you with an agonising blow...");
							delay(script, 2);
							player.damage(14);
						} else {
							mes(script, "But you neatly manage to dodge the attack.");
							delay(script);
						}
					}
				}

			} else {
				mes(script, "There is no suitable candidate to cast this spell on.");
				delay(script);
			}
		}
		else if (item.getCatalogId() == ItemId.A_RED_CRYSTAL.id() && !config(script).WANT_PETS) {
			mes(script, "As the crystal touches your hands a voice inside of your head says..");
			delay(script, 2);
			mes(script, "@gre@Voice in head: Bring life to the dragons eye.");
			delay(script, 2);
		}
		else if (item.getCatalogId() == ItemId.GERMINATED_YOMMI_TREE_SEED.id()) {
			mes(script, "These seeds have been germinated in pure water...");
			delay(script, 2);
			player.message("They can be planted in fertile soil now...");
		}
		else if (item.getCatalogId() == ItemId.YOMMI_TREE_SEED.id()) {
			player.message("These seeds need to be germinated in pure water...");
		}
		else if (item.getCatalogId() == ItemId.BOOKING_OF_BINDING.id()) {
			player.message("You read the Book of Binding...");
			int page = multi(script, player,
				"Arcana..",
				"Instructo...",
				"Defeati...",
				"Enchanto...");
			if (page == 0) {
				mes(script, "You read the section entitled Arcana...");
				delay(script, 2);
				ActionSender.sendBox(player, "Arcana...% % Use holy water to determine possesion, slight changes in appearance may be percieved when doused.% % Legendary Silverlight will help to defeat any demon by weakening it.% % Be wary of any demon, it may have special forms of attack. % % Use an Octagram shape to confine unearthly creatures of the underworld - the perfect geometry confuses them.", true);
			} else if (page == 1) {
				mes(script, "You read the section entitled Instructo...");
				delay(script, 2);
				ActionSender.sendBox(player, "Instructo...% % To make Holy water enchant small vials to contain the magic water.% % See later chapters for enchantment. Place sacred water into vial and equip as any other missile.", true);
			} else if (page == 2) {
				mes(script, "You read the section entitled Defeati...");
				delay(script, 2);
				ActionSender.sendBox(player, "Defeati...% %. Hold the book of binding open to the possesed letting the goodlight fall on them completely. Be prepared for as soon as the beast is released it will strike and strike hard.", true);
			} else if (page == 3) {
				mes(script, "You read the section entitled Enchanto...");
				delay(script, 2);
				mes(script, "This looks like an enchantment, it requires some magic and prayer to cast.");
				delay(script, 2);
				player.message("Would you like to try and cast this enchantment?");
				int opt = multi(script, player,
					"Yes, I'll try.",
					"No, I don't think I'll bother.");
				//authentic, didn't matter option chosen
				if (opt == 0 || opt == 1)
				{
					if (getCurrentLevel(player, Skill.PRAYER.id()) < 10) {
						player.message("You need at least ten prayer points to cast this spell.");
						return;
					}
					if (getCurrentLevel(player, Skill.MAGIC.id()) < 10) {
						player.message("You need at least ten magic points to cast this spell.");
						return;
					}
					if (player.getCarriedItems().hasCatalogID(ItemId.EMPTY_VIAL.id(), Optional.of(false))) {
						mes(script, "The spell is cast perfectly..");
						delay(script, 3);
						mes(script, "You enchant one of the empty vials.");
						delay(script, 3);
						// The vial may be gone by the end of the spell, a deliberate deviation (design §2, U179).
						if (player.getCarriedItems().remove(new Item(ItemId.EMPTY_VIAL.id())) == -1) return;
						var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.ENCHANTED_VIAL.id()));
					} else {
						player.message("This spell looks as if it needs some other components.");
					}
				}
			}
		}
		else if (inArray(item.getCatalogId(), ItemId.SCRIBBLED_NOTES.id(), ItemId.SCRAWLED_NOTES.id(), ItemId.SCATCHED_NOTES.id())) {
			player.message("You try your best to decode the writing, this is what you make out.");
			if (item.getCatalogId() == ItemId.SCRIBBLED_NOTES.id()) {
				ActionSender.sendBox(player, "Daily notes of Ungadulu...% % Day 1...% % I have prepared the incantations and will invoke the spirits of my ancestors and pay them hommage. Though I feel a strange presence in these caves, it is with the heart of the lion that I fight my fears and mark the magical pentagram. % % Day 2... % % What have I done? My spirit is overthrown by a feeling of fear and evil, I am not myself these days and feel helpless and weak. % % From my teachings...                                                               ", true);
			} else if (item.getCatalogId() == ItemId.SCRAWLED_NOTES.id()) {
				ActionSender.sendBox(player, "I fear that the spirit of an ancient one resides within me and uses me...I am too weak to cast the curse myself and fight the beast within.% % Day 3....% %...my last hope is that someone will read this and aid me...I am undone and I fear....", true);
			} else if (item.getCatalogId() == ItemId.SCATCHED_NOTES.id()) {
				ActionSender.sendBox(player, "Day 4 ...% % These days come so fleetingly, I have no idea how long I have been here now...% % Day 5... % %A wizened charm will release me, but never magic that would would harm...", true);
			}
		}
		else if (item.getCatalogId() == ItemId.ROUGH_SKETCH_OF_A_BOWL.id()) {
			mes(script, "You look at the rough sketch that Gujuo gave you.");
			delay(script, 2);
			player.message("It looks like a picture of a bowl...");
		}
		else if (item.getCatalogId() == ItemId.SHAMANS_TOME.id()) {
			mes(script, "You read the ancient shamans tome.");
			delay(script, 2);
			mes(script, "It is written in a strange sort of language but you manage a rough translation.");
			delay(script, 6);
			ActionSender.sendBox(player, "% % ...scattered are my hopes that I will ever be released from this flaming Octagram, it is the only thing which will contain this beast within.% %Although it's grip over me is weakened with magic, it is hopeless to know if a saviour would guess this. % % I am doomed...", true);
		}
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return compareItemsIds(item1, item2, ItemId.YOMMI_TREE_SEED.id(), ItemId.BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id());
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (compareItemsIds(item1, item2, ItemId.YOMMI_TREE_SEED.id(), ItemId.BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())) {
			for (int i = 0; i < player.getCarriedItems().getInventory().countId(ItemId.YOMMI_TREE_SEED.id()); i++) {
				var _ = player.getCarriedItems().remove(new Item(ItemId.YOMMI_TREE_SEED.id()));
				give(player, ItemId.GERMINATED_YOMMI_TREE_SEED.id(), 1);
			}
			player.message("You place the seeds in the pure sacred water...");
			// The trigger's item is still carried at the plugin's first run (design §2, U178).
			var _ = player.getCarriedItems().remove(new Item(ItemId.BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id()));
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BLESSED_GOLDEN_BOWL.id()));
			mes(script, "The pure water in the golden bowl has run out...");
			delay(script, 2);
			player.message("You start to see little shoots growing on the seeds.");
			if (player.getQuestStage(Quests.LEGENDS_QUEST) == 4) {
				player.setQuestStage(Quests.LEGENDS_QUEST, 5);
			}
		}
	}

}

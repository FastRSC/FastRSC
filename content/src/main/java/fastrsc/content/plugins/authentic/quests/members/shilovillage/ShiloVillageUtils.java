package fastrsc.content.plugins.authentic.quests.members.shilovillage;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.content.ResumableCrossings;
import fastrsc.content.api.content.ResumableCrossings.Crossing;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.DropObjTrigger;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.TakeObjTrigger;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;

import java.util.concurrent.TimeUnit;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class ShiloVillageUtils implements DropObjTrigger, OpInvTrigger, UseInvTrigger, TakeObjTrigger {

	static void BUMPY_DIRT_HOLDER(Script script, Player player) {
		player.message("Do you want to try to crawl through the fissure?");
		if (player.getCache().hasKey("SV_DIG_ROPE")) {
			player.message("You see that a rope is attached nearby");
		}
		int menu = multi(script, player,
			"Yes, I'll give it a go!",
			"No thanks, it looks a bit dark!");
		if (menu == 0) {
			player.message("You start to contort your body...");
			mes(script, "With some dificulty you manage to push your body");
			delay(script, 3);
			mes(script, "through the small crack in the rock.");
			delay(script, 3);
			if (!player.getCache().hasKey("SV_DIG_ROPE")) {
				fissureFall(script, player, 0);
			}
			else {
				mes(script, "You squeeze through the fissure in the granite");
				delay(script, 3);
				mes(script, "And once through, you cleverly use the rope to slowly lower");
				delay(script, 3);
				mes(script, "yourself to the floor.");
				delay(script, 3);
				say(script, player, null, "Yay!");
				player.teleport(352, 3650);
				fissureFloor(player);
			}
		} else if (menu == 1) {
			player.message("You think better of attempting to squeeze your body into the fissure.");
			say(script, player, null, "It looked very dangerous, and dark...",
				"scarey!");
		}
	}

	/**
	 * The fall through the fissure without the rope from {@code from} (ShiloVillageUtils.java:37-55, :66-69): before each
	 * step's waits the record names the next step, and it is cleared as the player is given the floor's experience. A
	 * deliberate deviation (design §2, D-resumable-crossings): a save part-way is run on from there at the next login.
	 */
	static void fissureFall(Script script, Player player, int from) {
		switch (from) {
			case 0:
				mes(script, "As you squeeze out of the hole...");
				ResumableCrossings.reached(player, Crossing.SHILO_FISSURE_FALL, 1);
				delay(script, 3);
			case 1:
				player.message("you realise that there is a huge drop underneath you");
				player.message("You begin falling....");
				player.teleport(380, 3692);
				ResumableCrossings.reached(player, Crossing.SHILO_FISSURE_FALL, 2);
				delay(script);
			case 2:
				ResumableCrossings.reached(player, Crossing.SHILO_FISSURE_FALL, 3);
				say(script, player, null, "Ahhhhh!");
			case 3:
				player.damage(1);
				player.message("Your body is battered as you hit the cavern walls.");
				ResumableCrossings.reached(player, Crossing.SHILO_FISSURE_FALL, 4);
				say(script, player, null, "Ooooff!");
			case 4:
				player.damage(1);
				ResumableCrossings.reached(player, Crossing.SHILO_FISSURE_FALL, 5);
				delay(script);
			case 5:
				player.teleport(352, 3650);
				player.damage((int) (getCurrentLevel(player, Skill.HITS.id()) * 0.2 + 10));
				mes(script, "You hit the floor and it knocks the wind out of you!");
				ResumableCrossings.reached(player, Crossing.SHILO_FISSURE_FALL, 6);
				delay(script, 3);
			case 6:
				ResumableCrossings.reached(player, Crossing.SHILO_FISSURE_FALL, 7);
				say(script, player, null, "Ugghhhh!!");
			case 7:
				fissureFloor(player);
				ResumableCrossings.crossed(player);
				break;
			default:
				throw new IllegalArgumentException("step " + from);
		}
	}

	/** Down the fissure either way (ShiloVillageUtils.java:66-69). */
	private static void fissureFloor(Player player) {
		player.incExp(Skill.AGILITY.id(), 30, true);
		if(player.getQuestStage(Quests.SHILO_VILLAGE) == 2) {
			player.updateQuestStage(Quests.SHILO_VILLAGE, 3);
		}
	}

	public static boolean succeed(Script script, Player player, int req) {
		int level_difference = getCurrentLevel(player, Skill.AGILITY.id()) - req;
		int percent = random(script, 1, 100);

		if (level_difference < 0)
			return true;
		if (level_difference >= 15)
			level_difference = 80;
		if (level_difference >= 20)
			level_difference = 90;
		else
			level_difference = 30 + level_difference;

		return percent <= level_difference;
	}

	// Zadimus: 589
	private void dropZadimusCorpse(Script script, Player player) {
		mes(script, "You feel an uneartly compunction to bury this corpse!");
		delay(script, 3);
		if (player.getLocation().inBounds(445, 749, 449, 753)) {
			mes(script, "You hear an unearthly moaning sound as you see");
			delay(script, 3);
			mes(script, "an apparition materialises right in front of you.");
			delay(script, 3);
			Npc zadimus = addnpc(player.getWorld(), NpcId.ZADIMUS.id(), player.getX(), player.getY(), (int)TimeUnit.SECONDS.toMillis(60));
			delay(script);
			if (zadimus != null) {
				npcsay(script, player, zadimus, "You have released me from my torture, and now I shall aid you");
				delay(script);
				npcsay(script, player, zadimus, "You seek to dispell the one who tortured and killed me");
				delay(script);
				npcsay(script, player, zadimus, "Remember this...");
				delay(script);
				npcsay(script, player, zadimus, "'I am the key, but only kin may approach her.'");
				mes(script, "The apparition disapears into the ground where you buried the corpse.");
				delay(script, 3);
				zadimus.remove();
				mes(script, "You see the ground in front of you shake ");
				delay(script, 3);
				mes(script, "as a shard of bone forces its way to the surface.");
				delay(script, 3);
				player.message("You take the bone shard and place it in your inventory.");
				// Buried, the corpse is gone by now: Bones takes the option too and removes it (Bones.java:22, :55).
				var _ = player.getCarriedItems().remove(new Item(ItemId.ZADIMUS_CORPSE.id()));
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BONE_SHARD.id()));
				if (player.getQuestStage(Quests.SHILO_VILLAGE) == 3) {
					player.setQuestStage(Quests.SHILO_VILLAGE, 4);
				}
			}
		} else {
			mes(script, "You hear a ghostly wailing sound coming from the corpse");
			delay(script, 3);
			mes(script, "and a whispering voice says,");
			delay(script, 3);
			player.message("'@yel@Zadimus: Let me rest in a sacred place and assist you I will'");
		}
	}

	@Override
	public boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory) {
		return inArray(item.getCatalogId(), ItemId.STONE_PLAQUE.id(), ItemId.CRUMPLED_SCROLL.id(), ItemId.TATTERED_SCROLL.id(), ItemId.ZADIMUS_CORPSE.id(),
				ItemId.BONE_KEY.id(), ItemId.BONE_BEADS.id(), ItemId.BONE_SHARD.id(), ItemId.LOCATING_CRYSTAL.id(), ItemId.BERVIRIUS_TOMB_NOTES.id(),
				ItemId.SWORD_POMMEL.id(), ItemId.RASHILIYA_CORPSE.id(), ItemId.BEADS_OF_THE_DEAD.id());
	}

	//533
	@Override
	public void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory) {
		if (item.getCatalogId() == ItemId.RASHILIYA_CORPSE.id()) {
			mes(script, "The remains of Rashiliyia look quite delicate.");
			delay(script, 3);
			mes(script, "You sense that a spirit needs to be put to rest.");
			delay(script, 3);
			player.message("Are you sure that you want to drop the remains ?");
			int menu = multi(script, player,
				"Yes, I am sure.",
				"No, I'll keep hold of the remains.");
			if (menu == 0) {
				if (player.getCache().hasKey("dolmen_zombie")) {
					player.getCache().remove("dolmen_zombie");
				}
				if (player.getCache().hasKey("dolmen_skeleton")) {
					player.getCache().remove("dolmen_skeleton");
				}
				if (player.getCache().hasKey("dolmen_ghost")) {
					player.getCache().remove("dolmen_ghost");
				}
				var _ = player.getCarriedItems().remove(new Item(ItemId.RASHILIYA_CORPSE.id()));
				mes(script, "You drop Rashiliyias remains on the ground.");
				delay(script, 3);
				mes(script, "The bones turn to dust and forms into the shape of a human figure.");
				delay(script, 3);
				Npc rash = addnpc(player.getWorld(), NpcId.RASHILIYIA.id(), player.getX(), player.getY(), (int)TimeUnit.SECONDS.toMillis(30));
				mes(script, "The figure turns to you and you hear a cackling, croaky voice on the air.");
				delay(script, 3);
				if (rash != null) {
					npcsay(script, player, rash, "Many thanks for releasing me!",
						"Please excuse me, I must attend to my plans!");
					rash.remove();
				}
				player.message("The figure turns and soars away quickly disapearing into the distance.");
			} else if (menu == 1) {
				player.message("You decide to keep hold of Rashiliyias remains.");
			}
		}
		else if (item.getCatalogId() == ItemId.BEADS_OF_THE_DEAD.id()) {
			mes(script, "Are you sure you want to drop the Beads of the Dead?");
			delay(script, 3);
			player.message("It looks very rare and unique.");
			int menu = multi(script, player,
				"Yes, I'm sure.",
				"Nope, I've had second thoughts.");
			if (menu == 0) {
				mes(script, "As the necklace hits the floor, it disintigrates");
				delay(script, 3);
				mes(script, "into a puff of white powder.");
				delay(script, 3);
				player.message("and you start to wonder if it ever really existed?");
				var _ = player.getCarriedItems().remove(new Item(ItemId.BEADS_OF_THE_DEAD.id()));
			} else if (menu == 1) {
				player.message("You decide not to drop the Beads of the Dead.");
			}
		}
		else if (item.getCatalogId() == ItemId.BONE_BEADS.id()) {
			mes(script, "As the beads hit the floor, they disintegrate into");
			delay(script, 3);
			player.message("puffs of white powder.");
			var _ = player.getCarriedItems().remove(new Item(ItemId.BONE_BEADS.id()));
		}
		else if (item.getCatalogId() == ItemId.BERVIRIUS_TOMB_NOTES.id()) {
			player.message("As you drop the delicate scrolls onto the floor, they");
			player.message("disintegrate immediately.");
			if (!player.getCache().hasKey("dropped_writing")) {
				player.getCache().store("dropped_writing", true);
			}
			var _ = player.getCarriedItems().remove(new Item(ItemId.BERVIRIUS_TOMB_NOTES.id()));
		}
		else if (item.getCatalogId() == ItemId.LOCATING_CRYSTAL.id()) {
			player.message("Are you sure you want to drop this crystal?");
			player.message("It looks very delicate and it may break.");
			int menu = multi(script, player,
				"Yes, I am sure.",
				"No, I've reconsidered, I'll keep it!");
			if (menu == 0) {
				mes(script, "As you drop the cystal, it hits a rock and explodes.");
				delay(script, 3);
				player.message("You are lascerated by shards of glass.");
				player.damage(10);
				var _ = player.getCarriedItems().remove(new Item(ItemId.LOCATING_CRYSTAL.id()));
			} else if (menu == 1) {
				player.message("You decide to keep the Locating Crystal ");
				player.message("tucked into your inventory safe and sound.");
			}
		}
		else if (item.getCatalogId() == ItemId.SWORD_POMMEL.id()) {
			mes(script, "You drop the sword pommel on the floor.");
			delay(script, 3);
			player.message("It turns to dust as soon as it hits the ground.");
			var _ = player.getCarriedItems().remove(new Item(ItemId.SWORD_POMMEL.id()));
		}
		else if (item.getCatalogId() == ItemId.BONE_KEY.id()) {
			player.message("This looks quite valuable.");
			player.message("As you go to throw the item away");
			player.message("Zadimus' words come to you again.");
			player.message("@yel@'I am the key, but only kin may approach her'");
		}
		else if (item.getCatalogId() == ItemId.BONE_SHARD.id()) {
			player.message("You cannot bring yourself to drop this item.");
			player.message("You remember the words that Zadimus said when he appeared");
			player.message("in front of you.");
			player.message("@yel@'I am the key, but only kin may approach her.");
		}
		else if (item.getCatalogId() == ItemId.CRUMPLED_SCROLL.id()) {
			player.message("This looks quite important, are you sure you want to drop it?");
			int menu = multi(script, player,
				"Yes, I'm sure.",
				"No, I think I'll keep it.");
			if (menu == 0) {
				player.message("As you drop the item, it gets carried off by the wind.");
				player.message("never to be seen again.");
				var _ = player.getCarriedItems().remove(new Item(ItemId.CRUMPLED_SCROLL.id()));
			} else if (menu == 1) {
				player.message("You decide against throwing the item away.");
			}
		}
		else if (item.getCatalogId() == ItemId.TATTERED_SCROLL.id()) {
			player.message("This looks quite important, are you sure you want to drop it?");
			int menu = multi(script, player,
				"Yes, I'm sure.",
				"No, I think I'll keep it.");
			if (menu == 0) {
				player.message("You decide to throw the item away.");
				player.message("As you drop the item, it falls down a narrow crevice.");
				player.message("never to be seen again.");
				var _ = player.getCarriedItems().remove(new Item(ItemId.TATTERED_SCROLL.id()));
			} else if (menu == 1) {
				player.message("You decide against throwing the item away.");
			}
		}
		else if (item.getCatalogId() == ItemId.ZADIMUS_CORPSE.id()) {
			dropZadimusCorpse(script, player);
		}
		else if (item.getCatalogId() == ItemId.STONE_PLAQUE.id()) {
			player.message("This looks quite important, are you sure you want to drop it?");
			int menu = multi(script, player,
				"Yes, I'm sure.",
				"No, I think I'll keep it.");
			if (menu == 0) {
				player.message("As you drop the item, it bounces into a stream.");
				player.message("never to be seen again.");
				var _ = player.getCarriedItems().remove(new Item(ItemId.STONE_PLAQUE.id()));
			} else if (menu == 1) {
				player.message("You decide against throwing the item away.");
			}
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return inArray(item.getCatalogId(), ItemId.ZADIMUS_CORPSE.id(), ItemId.CRUMPLED_SCROLL.id(), ItemId.TATTERED_SCROLL.id(), ItemId.STONE_PLAQUE.id(),
				ItemId.BONE_SHARD.id(), ItemId.BERVIRIUS_TOMB_NOTES.id(), ItemId.LOCATING_CRYSTAL.id(), ItemId.BONE_KEY.id(), ItemId.RASHILIYA_CORPSE.id());
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) { // bury corpse
		if (item.getCatalogId() == ItemId.RASHILIYA_CORPSE.id()) {
			player.message("Nothing interesting happens");
		}
		else if (item.getCatalogId() == ItemId.BONE_KEY.id()) { // bone key
			player.message("The key is intricately carved out of bone.");
		}
		else if (item.getCatalogId() == ItemId.LOCATING_CRYSTAL.id()) { // activate crystal
			mes(script, "You feel the crystal trying to draw upon your spiritual energy.");
			delay(script, 3);
			player.message("Do you want to let it.");
			int menu = multi(script, player,
				"Yes, that seems fine.",
				"No, it sounds a bit dangerous.");
			if (menu == 0) {
				if (getCurrentLevel(player, Skill.PRAYER.id()) < 10) {
					player.message("You have no spiritual energy that the crystal can draw from.");
					delay(script, 2);
					player.message("You need to have at least 10 prayer points for it to work.");
					return;
				}
				int objectX = 351;
				//TODO: check ranges
				if (objectX - player.getX() <= 5 && objectX - player.getX() >= -5) {
					player.message("The crystal blazes brilliantly.");
					player.getSkills().subtractLevel(Skill.PRAYER.id(), 1);
				} else if (objectX - player.getX() <= 7 && objectX - player.getX() >= -7) {
					player.message("@yel@The crystal is very bright.");
					player.getSkills().subtractLevel(Skill.PRAYER.id(), 1);
				}else if (objectX - player.getX() <= 10 && objectX - player.getX() >= -10) {
					player.message("@red@The crystal glows brightly");
					player.getSkills().subtractLevel(Skill.PRAYER.id(), 1);
				} else if (objectX - player.getX() <= 20 && objectX - player.getX() >= -20) {
					player.message("The crystal glows feintly");
					player.getSkills().subtractLevel(Skill.PRAYER.id(), 1);
				} else {
					player.message("Nothing seems different about the Crystal.");
					player.getSkills().subtractLevel(Skill.PRAYER.id(), 2);
				}
			} else if (menu == 1) {
				player.message("You decide not to allow the crystal to draw spiritual energy from your body.");
			}
		}
		else if (item.getCatalogId() == ItemId.BERVIRIUS_TOMB_NOTES.id()) { // read tomb notes
			player.message("This scroll is a collection of writings..");
			delay(script, 2);
			player.message("Some of them are just scraps of papyrus with what looks like random scribblings.");
			delay(script, 2);
			player.message("Which would you like to read?");
			delay(script, 2);
			int menu = multi(script, player,
				"Tattered Yellow papyrus",
				"Decayed White papyrus",
				"Crusty Orange papyrus");
			if (menu >= 0 && !player.getCache().hasKey("read_tomb_notes")) {
				player.getCache().store("read_tomb_notes", true);
			}
			if (menu == 0) {
				ActionSender.sendBox(player, "...and rest like your mother who is silent in the peace of her "
					+ "tomb far to the North of Ah Za Rhoon. Near the sea, and under "
					+ "the hills deep in the underground to watch all of nature from the "
					+ "darkness of her final resting place.", false);
			} else if (menu == 1) {
				ActionSender.sendBox(player, "...Rashiliyia did so love objects of beauty. Her tomb was "
					+ "adnorned with crystals that glowed brightly when near to each other.", false);
			} else if (menu == 2) {
				ActionSender.sendBox(player, "...the sphere is activated when power of a spiritual nature is "
					+ "expended upon it, this can be very draining on the body...", false);
			}
		}
		else if (item.getCatalogId() == ItemId.BONE_SHARD.id()) {
			player.message("The words of Zadimus come back to you.");
			player.message("@yel@'I am the key, but only kin may approach her.'");
		}
		else if (item.getCatalogId() == ItemId.ZADIMUS_CORPSE.id()) {
			dropZadimusCorpse(script, player);
		}
		else if (item.getCatalogId() == ItemId.CRUMPLED_SCROLL.id()) {
			mes(script, "This looks like part of a scroll about Rashiliyia");
			delay(script, 3);
			mes(script, "Would you like to read it?");
			delay(script, 3);
			int menu = multi(script, player,
				"Yes please!",
				"No thanks.");
			if (menu == 0) {
				ActionSender.sendBox(player, "Rashiliyia's rage went unchecked.% %"
					+ "She killed without mercy for revenge of her sons life.% %"
					+ "Like a spectre through the night she entered houses and one "
					+ "by one quietly strangled life from the occupants.% %"
					+ "It is said that only a handful survived, protected by necklace wards to keep the Witch Queen at bay.", true);
			} else if (menu == 1) {
				player.message("You decide to leave the scroll well alone.");
			}
		}
		else if (item.getCatalogId() == ItemId.TATTERED_SCROLL.id()) {
			mes(script, "This looks like part of a scroll about someone called Berverius..");
			delay(script, 3);
			player.message("Would you like to read it?");
			int menu = multi(script, player,
				"Yes please.",
				"No thanks.");
			if (menu == 0) {
				ActionSender.sendBox(player, "Bervirius, song of King Danthalas, was killed in battle.% %"
					+ "His devout Mother Rashiliyia was so heartbroken that she% swore fealty to Zamorak "
					+ "if he would return her son to her.% %"
					+ "Bervirius returned as an undead creature and terrorized the "
					+ "King and Queen. Many guards died fighting the Undead "
					+ "Berverious, eventually the undead Bervirius was set on fire and "
					+ "soon only the bones remained.% %"
					+ "His remains were taken far to the South, and then towards the "
					+ "setting sun to a tomb that is surrounded by and level with the "
					+ "sea. The only remedy for containing the spirits of witches and undead.", true);
			} else if (menu == 1) {
				player.message("You decide not to open the scroll but instead put it carefully back into your inventory.");
			}
		}
		else if (item.getCatalogId() == ItemId.STONE_PLAQUE.id()) {
			mes(script, "The markings are very intricate. It's a very strange language.");
			delay(script, 3);
			mes(script, "The meaning of it evades you though.");
			delay(script, 3);
		}
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		//chisel and pommel sword / bone beads and wire / chisel and bone shard
		return compareItemsIds(item1, item2, ItemId.CHISEL.id(), ItemId.SWORD_POMMEL.id())
				|| compareItemsIds(item1, item2, ItemId.BONE_BEADS.id(), ItemId.BRONZE_WIRE.id())
				|| compareItemsIds(item1, item2, ItemId.CHISEL.id(), ItemId.BONE_SHARD.id());
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (compareItemsIds(item1, item2, ItemId.BONE_BEADS.id(), ItemId.BRONZE_WIRE.id())) {
			if (getCurrentLevel(player, Skill.CRAFTING.id()) < 20) {
				player.message("You need a level of 20 Crafting to craft this.");
				return;
			}
			mes(script, "You successfully craft the beads and Bronze Wire ");
			delay(script, 3);
			player.message("into a necklace which you name, 'Beads of the dead'");
			// The wire or the beads may be gone by the end of the crafting, a deliberate deviation (design §2, U179).
			if (!ifheld(player, ItemId.BRONZE_WIRE.id(), 1) || !ifheld(player, ItemId.BONE_BEADS.id(), 1)) return;
			var _ = player.getCarriedItems().remove(new Item(ItemId.BRONZE_WIRE.id()));
			var _ = player.getCarriedItems().remove(new Item(ItemId.BONE_BEADS.id()));
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BEADS_OF_THE_DEAD.id()));
		}
		else if (compareItemsIds(item1, item2, ItemId.CHISEL.id(), ItemId.BONE_SHARD.id())) {
			if (player.getQuestStage(Quests.SHILO_VILLAGE) == -1) {
				player.message("You're not quite sure what to make with this.");
				return;
			}
			if (player.getCache().hasKey("can_chisel_bone")) {
				if (getCurrentLevel(player, Skill.CRAFTING.id()) < 20) {
					player.message("You need a level of 20 Crafting to craft this.");
					return;
				}
				mes(script, "Remembering Zadimus' words and the strange bone lock,");
				delay(script, 3);
				mes(script, "you start to craft the bone.");
				delay(script, 3);
				player.message("You succesfully make a key out of the bone shard.");
				// The bone shard may be gone by the end of the crafting, a deliberate deviation (design §2, U179).
				if (player.getCarriedItems().remove(new Item(ItemId.BONE_SHARD.id())) == -1) return;
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BONE_KEY.id()));
				player.incExp(Skill.CRAFTING.id(), 35, true);
			} else {
				mes(script, "You're not quite sure what to make with this.");
				delay(script, 3);
				player.message("Perhaps it will come to you as you discover more about Rashiliyia?");
			}
		}
		else if (compareItemsIds(item1, item2, ItemId.CHISEL.id(), ItemId.SWORD_POMMEL.id())) {
			if (getCurrentLevel(player, Skill.CRAFTING.id()) < 20) {
				player.message("You need a level of 20 Crafting to craft this.");
				return;
			}
			mes(script, "You prepare the ivory pommel and the chisel to start crafting...");
			delay(script, 3);
			mes(script, "You successfully craft some of the ivory into beads.");
			delay(script, 3);
			player.message("They may look good as part of a necklace.");
			// The pommel may be gone by the end of the crafting, a deliberate deviation (design §2, U179).
			if (!ifheld(player, ItemId.SWORD_POMMEL.id(), 1)) return;
			player.incExp(Skill.CRAFTING.id(), 35, true);
			var _ = player.getCarriedItems().remove(new Item(ItemId.SWORD_POMMEL.id()));
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BONE_BEADS.id()));
		}
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem i) {
		return i.getID() == ItemId.COINS.id() && i.getX() == 358 && i.getY() == 3626;
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem i) {
		if (i.getID() == ItemId.COINS.id() && i.getX() == 358 && i.getY() == 3626) {
			if (player.getCache().hasKey("coins_shilo_cave")) {
				i.remove();
				give(player, ItemId.COINS.id(), 10);
				player.message("The coins turn to dust in your hand...");
			} else {
				mes(script, "As soon as you touch the coins...");
				delay(script, 3);
				mes(script, "You hear the grinding sound of bones");
				delay(script, 3);
				player.message("against stone as you see skeletons and ");
				delay(script, 2);
				player.message("Zombies rising up out of the ground.");
				addnpc(player.getWorld(), 40, player.getX() - 1, player.getY() + 1, 60000);
				addnpc(player.getWorld(), 40, player.getX() - 1, player.getY() - 1, 60000);

				addnpc(player.getWorld(), 542, player.getX() + 2, player.getY() + 1, 60000);
				addnpc(player.getWorld(), 542, player.getX() + 1, player.getY() - 1, 60000);
				player.message("The coins turn to dust in your hands.");
				player.getCache().store("coins_shilo_cave", true);
			}
		}
	}
}

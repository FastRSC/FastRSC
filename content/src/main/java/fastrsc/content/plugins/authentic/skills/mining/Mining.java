package fastrsc.content.plugins.authentic.skills.mining;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.SceneryId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.content.EnchantedCrowns;
import fastrsc.content.api.content.SkillCapes;
import fastrsc.content.api.external.GameObjectDef;
import fastrsc.content.api.external.ObjectMiningDef;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;
import fastrsc.content.api.util.rng.Rng;
import fastrsc.content.api.util.rng.Scope;
import fastrsc.content.api.util.rng.Streams;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.Formulae;
import fastrsc.content.api.util.rsc.MessageType;

import java.util.Map;
import java.util.Optional;
import java.util.Random;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class Mining implements OpLocTrigger, UseLocTrigger {

	public static int getAxe(Player player) {
		int lvl = player.getSkills().getLevel(Skill.MINING.id());
		for (int i = 0; i < Formulae.miningAxeIDs.length; i++) {
			if (player.getCarriedItems().getEquipment().hasCatalogID(Formulae.miningAxeIDs[i])) {
				return Formulae.miningAxeIDs[i];
			}
			if (player.getCarriedItems().getInventory().countId(Formulae.miningAxeIDs[i], Optional.of(false)) > 0) {
				if (lvl >= Formulae.miningAxeLvls[i]) {
					return Formulae.miningAxeIDs[i];
				}
			}
		}
		return -1;
	}

	@Override
	public void onOpLoc(Script script, Player player, final GameObject object, String command) {
		if ((command.equals("mine") || command.equals("prospect"))
			&& object.getID() != 588 && object.getID() != 1227) {
			if (command.equals("mine") && player.getConfig().GATHER_TOOL_ON_SCENERY) {
				player.playerServerMessage(MessageType.QUEST, "You need to use the pickaxe on the rock to mine it");
				return;
			}
			handleMiningEntry(script, player, object, command);
		}
	}

	private void handleMiningEntry(Script script, Player player, final GameObject object, String command) {
		if (object.getID() == 269) {
			if (command.equalsIgnoreCase("mine")) {
				if (player.getCarriedItems().hasCatalogID(getAxe(player), Optional.of(false))) {
					if (getCurrentLevel(player, Skill.MINING.id()) >= 50) {
						player.message("you manage to dig a way through the rockslide");
						if (player.getX() <= 425) {
							player.teleport(428, 438);
						} else {
							player.teleport(425, 438);
						}
					} else {
						player.playerServerMessage(MessageType.QUEST, "You need a mining level of 50 to clear the rockslide");
					}
				} else {
					player.playerServerMessage(MessageType.QUEST, "you need a pickaxe to clear the rockslide");
				}
			} else if (command.equalsIgnoreCase("prospect")) {
				player.playerServerMessage(MessageType.QUEST, "these rocks contain nothing interesting");
				player.playerServerMessage(MessageType.QUEST, "they are just in the way");
			}
		} else if (object.getID() == 770) {
			if (player.getCarriedItems().hasCatalogID(getAxe(player), Optional.of(false))) {
				mes(script, "you mine the rock");
				delay(script, 3);
				mes(script, "and break of several large chunks");
				delay(script, 3);
				give(player, ItemId.ROCKS.id(), 1);
			} else {
				player.message("you need a pickaxe to mine this rock");
			}
		} else if (object.getID() == 1026) { // watchtower - rock of dalgroth
			if (command.equalsIgnoreCase("mine")) {
				if (player.getQuestStage(Quests.WATCHTOWER) == 9) {
					if (!player.getCarriedItems().hasCatalogID(getAxe(player), Optional.of(false))) {
						player.playerServerMessage(MessageType.QUEST, "You need a pickaxe to mine the rock");
						return;
					}
					if (getCurrentLevel(player, Skill.MINING.id()) < 40) {
						player.playerServerMessage(MessageType.QUEST, "You need a mining level of 40 to mine this crystal out");
						return;
					}
					if (player.getCarriedItems().hasCatalogID(ItemId.POWERING_CRYSTAL4.id(), Optional.empty())) {
						say(script, player, null, "I already have this crystal",
							"There is no benefit to getting another");
						return;
					}
					player.playSound("mine");
					// special bronze pick bubble for rock of dalgroth - see wiki
					thinkbubble(script, new Item(ItemId.BRONZE_PICKAXE.id()));
					player.message("You have a swing at the rock!");
					player.playerServerMessage(MessageType.QUEST, "You swing your pick at the rock...");
					player.message("A crack appears in the rock and you prize a crystal out");
					give(player, ItemId.POWERING_CRYSTAL4.id(), 1);
				} else {
					say(script, player, null, "I can't touch it...",
						"Perhaps it is linked with the shaman some way ?");
				}
			} else if (command.equalsIgnoreCase("prospect")) {
				player.playSound("prospect");
				player.playerServerMessage(MessageType.QUEST, "You examine the rock for ores...");
				player.playerServerMessage(MessageType.QUEST, "This rock contains a crystal!");
			}
		} else {
			handleMining(script, object, player, player.click);
		}
	}

	/**
	 * What prospecting finds the ore to be, a deliberate deviation (design §2, U225): Jagex's words, as the recordings show,
	 * where upstream names the ore's item ("Silver", "gold", "Rocks"; Mining.java:180).
	 */
	static String prospected(int oreId, String name) {
		switch (ItemId.getById(oreId)) {
			case GOLD:
			case GOLD_FAMILYCREST:
				return "gold!";
			case MITHRIL_ORE:
				return "mithril ore!";
			case ADAMANTITE_ORE:
				return "adamantite ore!";
			case RUNITE_ORE:
				return "runite ore!";
			case SILVER:
				return "silver";
			case ROCKS:
				return "unknown ores...";
			default:
				return name;
		}
	}

	/**
	 * The line for a gem found while mining, a deliberate deviation (design §2, U224): "an emerald", as the recordings
	 * show, where upstream's "a" + the name without "uncut" makes "a emerald" (Mining.java:244).
	 */
	static String foundGem(String name) {
		String found = name.toLowerCase().replaceAll("uncut", "");
		return "You just found a" + ("aeiou".indexOf(found.charAt(1)) >= 0 ? "n" : "") + found + "!";
	}

	private void handleMining(Script script, final GameObject rock, Player player, int click) {

		if (!player.withinRange(rock, 1)) {
			return;
		}

		final ObjectMiningDef def = player.getWorld().getServer().getEntityHandler().getObjectMiningDef(rock.getID());
		final int axeId = getAxe(player);
		int repeat = 1;
		final int mineLvl = player.getSkills().getLevel(Skill.MINING.id());
		final int mineXP = player.getSkills().getExperience(Skill.MINING.id());
		int reqlvl = 1;
		switch (ItemId.getById(axeId)) {
			case IRON_PICKAXE:
				repeat = 2;
				break;
			case STEEL_PICKAXE:
				repeat = 3;
				reqlvl = 6;
				break;
			case MITHRIL_PICKAXE:
				repeat = 5;
				reqlvl = 21;
				break;
			case ADAMANTITE_PICKAXE:
				repeat = 8;
				reqlvl = 31;
				break;
			case RUNE_PICKAXE:
				repeat = 12;
				reqlvl = 41;
				break;
		}

		if (player.click == 1) {
			player.playSound("prospect");
			player.playerServerMessage(MessageType.QUEST, "You examine the rock for ores...");
			delay(script, 3);
			if (rock.getID() == 496) {
				// Tutorial Island rock handler
				mes(script, "This rock contains " + new Item(def.getOreId()).getDef(player.getWorld()).getName(),
						"Sometimes you won't find the ore but trying again may find it",
						"If a rock contains a high level ore",
						"You will not find it until you increase your mining level");
				if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 49)
					player.getCache().set("tutorial", 50);
			} else {
				if (def == null || def.getRespawnTime() < 1) {
					player.playerServerMessage(MessageType.QUEST, "You fail to find anything interesting");
				}
				// Before the fatigue system (13 November 2002) it was possible to fail prospecting
				// which could happen based on "some chance" when the player had the level to mine the rock
				// and always failed when the player did not meet the level to mine the rock
				// here we set it as config option
				else if (player.getConfig().CAN_PROSPECT_FAIL
					&& (DataConversions.random(script, 0, 3) != 1 || reqlvl > mineLvl)) {
					player.playerServerMessage(MessageType.QUEST, "You fail to find any ore in the rock");
				} else {
					player.playerServerMessage(MessageType.QUEST, "This rock contains "
						+ prospected(def.getOreId(), new Item(def.getOreId()).getDef(player.getWorld()).getName()));
				}
			}
			return;
		}

		if (axeId < 0 || reqlvl > mineLvl) {
			mes(script, "You need a pickaxe to mine this rock");
			delay(script, 3);
			mes(script, "You do not have a pickaxe which you have the mining level to use");
			delay(script, 3);
			return;
		}
		// Family Crest's gold rock gives no ore before Boot has told of it (stage 6), the pickaxe shown, and is mined from
		// then on and once the quest is done, a deliberate deviation (design §2, U238), where upstream's test compares the
		// rock's ore, 690, with the rock's id and never holds, so the rock gives perfect gold at any stage (Mining.java:193).
		final int crestStage = player.getQuestStage(Quests.FAMILY_CREST);
		if (player.click == 0 && (def == null || (def.getRespawnTime() < 1 && rock.getID() != 496) || (rock.getID() == FAMILY_CREST_GOLD_ROCK && crestStage >= 0 && crestStage < 6))) {
			player.playSound("mine");
			// An empty rock shows no pickaxe, a deliberate deviation (design §2, U236): the sound, the two lines and the
			// wait are upstream's, which shows the pickaxe here too (Mining.java:195-196). A rock with a definition keeps
			// it, as Jagex's Family Crest gold rock did before the quest let it be mined.
			if (def != null) {
				int pickBubbleId = player.getClientLimitations().supportsTypedPickaxes ? ItemId.IRON_PICKAXE.id() : ItemId.BRONZE_PICKAXE.id();
				thinkbubble(script, new Item(pickBubbleId)); // authentic to only show the original pickaxe sprite
			}
			player.playerServerMessage(MessageType.QUEST, "You swing your pick at the rock...");
			delay(script, 3);
			player.playerServerMessage(MessageType.QUEST, "There is currently no ore available in this rock");
			return;
		}
		if (config(script).STOP_SKILLING_FATIGUED >= 1
			&& player.getFatigue() >= player.MAX_FATIGUE) {
			// authentically on fatigued, shows pickaxe that would have been used
			thinkbubble(script, new Item(axeId));
			player.playerServerMessage(MessageType.QUEST, "You are too tired to mine this rock");
			return;
		}
		if (rock.getID() == 496 && mineXP >= 210) {
			player.message("Thats enough mining for now");
			return;
		}

		if(config(script).BATCH_PROGRESSION) {
			repeat = Formulae.getRepeatTimes(player, Skill.MINING.id());
		}

		startbatch(script, repeat);
		batchMining(script, player, rock, def, axeId, mineLvl);
	}

	private void batchMining(Script script, Player player, GameObject rock, ObjectMiningDef def, int axeId, int mineLvl) {
		player.playSound("mine");
		int pickBubbleId = player.getClientLimitations().supportsTypedPickaxes ? ItemId.IRON_PICKAXE.id() : ItemId.BRONZE_PICKAXE.id();
		thinkbubble(script, new Item(pickBubbleId)); // authentic to only show the original pickaxe sprite
		player.playerServerMessage(MessageType.QUEST, "You swing your pick at the rock...");
		delay(script, 3);

		final Item ore = new Item(def.getOreId());
		if (config(script).WANT_FATIGUE) {
			if (config(script).STOP_SKILLING_FATIGUED >= 1
				&& player.getFatigue() >= player.MAX_FATIGUE) {
				// authentically on fatigued, shows pickaxe that would have been used
				thinkbubble(script, new Item(axeId));
				player.playerServerMessage(MessageType.QUEST, "You are too tired to mine this rock");
				return;
			}
		}
		// Jagex's gem table: drawn first on every swing, whatever the level, the ore's roll left undrawn on a hit, its
		// nothing a slip that ends the batch, a deliberate deviation (design §2, U232), where upstream rolls 1 in 200
		// only on a swing that got the ore and never slips (Mining.java:239-240).
		final int found;
		try (Scope scope = Rng.scope(Streams.MINING_GEM, player)) {
			Random gems = DataConversions.getRandom(script);
			found = gemSwing(gems, player.getCarriedItems().getEquipment().hasEquipped(ItemId.CHARGED_DRAGONSTONE_AMULET.id()))
				? jagexGem(gems) : -1;
		}
		if (found == SLIP) {
			player.playerServerMessage(MessageType.QUEST, "You slip and fail to hit the rock");
			return;
		}
		if (found >= 0 ||(getOre(script, def, player.getSkills().getLevel(Skill.MINING.id()), axeId) && mineLvl >= def.getReqLevel())) {
			if (found >= 0) {
				player.playSound("foundgem");
				Item gem = new Item(found, 1);
				var _ = player.getCarriedItems().getInventory().add(gem);
				player.playerServerMessage(MessageType.QUEST, foundGem(gem.getDef(player.getWorld()).getName()));
				return;
			} else {
				GameObject obj = player.getViewArea().getGameObject(rock.getID(), rock.getX(), rock.getY());
				if (!player.getConfig().SHARED_GATHERING_RESOURCES || obj != null) {
					// Successful mining attempt
					// It is authentic to allow multiple players to get the rock if they have already started mining it.
					// In retro mechanic, if other player had depleted it you would not get it
					// In both cases if there is no ore in the rock, there will be no retry
					if (SkillCapes.shouldActivate(player, ItemId.MINING_CAPE)) {
						thinkbubble(script, new Item(ItemId.MINING_CAPE.id(), 1));
						player.playerServerMessage(MessageType.QUEST, "You manage to obtain two " + ore.getDef(player.getWorld()).getName().toLowerCase());
						if (ore.getCatalogId() == ItemId.CLAY.id()
							&& EnchantedCrowns.shouldActivate(player, ItemId.CROWN_OF_DEW)) {
							player.playerServerMessage(MessageType.QUEST, "Your crown shines and the clay softens");
							give(player, ItemId.SOFT_CLAY.id(), 1);
							EnchantedCrowns.useCharge(player, ItemId.CROWN_OF_DEW);
						} else {
							give(player, ore.getCatalogId(), 1);
						}
						player.incExp(Skill.MINING.id(), def.getExp() * 2, true);
						give(player, ore.getCatalogId(), 1);
					} else {
						if (ore.getCatalogId() == ItemId.CLAY.id()
							&& EnchantedCrowns.shouldActivate(player, ItemId.CROWN_OF_DEW)) {
							player.playerServerMessage(MessageType.QUEST, "Your crown shines and the clay softens");
							var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.SOFT_CLAY.id(), 1));
							EnchantedCrowns.useCharge(player, ItemId.CROWN_OF_DEW);
						} else {
							var _ = player.getCarriedItems().getInventory().add(ore);
						}
						player.playerServerMessage(MessageType.QUEST, "You manage to obtain some " + ore.getDef(player.getWorld()).getName().toLowerCase());
						player.incExp(Skill.MINING.id(), def.getExp(), true);

						if (EnchantedCrowns.shouldActivate(player, ItemId.CROWN_OF_THE_ITEMS)) {
							player.playerServerMessage(MessageType.QUEST, "Your crown shines and an extra item appears on the ground");
							player.getWorld().registerItem(
								new GroundItem(player.getWorld(), ore.getCatalogId(), player.getX(), player.getY(), 1, player), player.getConfig().GAME_TICK * 50);
							EnchantedCrowns.useCharge(player, ItemId.CROWN_OF_THE_ITEMS);
						}
					}
				} else {
					player.playerServerMessage(MessageType.QUEST, "You only succeed in scratching the rock");
				}
				if (rock.getID() == 496 && player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 51) {
					player.getCache().set("tutorial", 52);
				}
				if (!config(script).MINING_ROCKS_EXTENDED || DataConversions.random(script, 1, 100) <= def.getDepletion()) {
					if (def.getRespawnTime() > 0) {
						changeloc(rock, emptyMs(script, rock.getID(), def.getRespawnTime(), player.getWorld().countPlayers()), SceneryId.ROCK_GENERIC.id());
					}
					return;
				}
			}
		} else {
			if (rock.getID() == 496) {
				player.playerServerMessage(MessageType.QUEST, "You fail to make any real impact on the rock");
			} else {
				player.playerServerMessage(MessageType.QUEST, "You only succeed in scratching the rock");
				if (!isbatchcomplete(script)) {
					GameObject checkObj = player.getViewArea().getGameObject(rock.getID(), rock.getX(), rock.getY());
					if (checkObj == null) {
						return;
					}
				}
			}
		}

		GameObject obj = player.getViewArea().getGameObject(rock.getID(), rock.getX(), rock.getY());
		if(obj == null) {
			// There is no more ore in the rock, end batch
			stopbatch(script);
			return;
		}

		// Repeat
		updatebatch(script);
		boolean customBatch = config(script).BATCH_PROGRESSION;
		if (!isbatchcomplete(script)) {
			if (!customBatch || !ifinterrupted(script)) {
				batchMining(script, player, rock, def, axeId, mineLvl);
			}
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return (command.equals("mine") || command.equals("prospect"))
			&& obj.getID() != 588 && obj.getID() != 1227;
	}

	/** The gem table's nothing: the swing slips, with no ore and no gem. */
	static final int SLIP = -2;

	/** Family Crest's gold rock, which gives perfect gold (ObjectMining.xml). */
	private static final int FAMILY_CREST_GOLD_ROCK = 315;

	/**
	 * Jagex's ticks a rock stays empty, by rock id, for each rock whose ObjectMining.xml time is upstream's own, that time
	 * first, in seconds: copper and tin 10, iron 20, coal 100, gold, Family Crest's gold and silver 200, mithril 400,
	 * adamantite and blurite 800, runite 2,400, clay 5. The tutorial's tin and Tourist Trap's jail rocks are not here.
	 */
	private static final Map<Integer, int[]> JAGEX_EMPTY_TICKS = Map.ofEntries(
		Map.entry(100, new int[] {4, 10}), Map.entry(101, new int[] {4, 10}),
		Map.entry(104, new int[] {4, 10}), Map.entry(105, new int[] {4, 10}),
		Map.entry(102, new int[] {7, 20}), Map.entry(103, new int[] {7, 20}),
		Map.entry(110, new int[] {25, 100}), Map.entry(111, new int[] {25, 100}),
		Map.entry(112, new int[] {70, 200}), Map.entry(113, new int[] {70, 200}), Map.entry(315, new int[] {70, 200}),
		Map.entry(195, new int[] {70, 200}), Map.entry(196, new int[] {70, 200}),
		Map.entry(106, new int[] {110, 400}), Map.entry(107, new int[] {110, 400}),
		Map.entry(108, new int[] {220, 800}), Map.entry(109, new int[] {220, 800}),
		Map.entry(176, new int[] {510, 800}),
		Map.entry(210, new int[] {900, 2400}), Map.entry(211, new int[] {900, 2400}),
		Map.entry(114, new int[] {2, 5}), Map.entry(115, new int[] {2, 5}));

	/**
	 * The delay of the rock's respawn once it is emptied, in ms, a deliberate deviation (design §2, U235): on a world at
	 * Jagex's tick, a rock whose time is upstream's own stays empty Jagex's ticks, counted from the tick its emptying shows
	 * to the tick it shows again. The spawn is queued as an event of its own first (Functions.java:595, :533-535), a tick
	 * more, so the delay is a tick less. Jagex's ticks are cut by the world's players at the emptying, in the form of Lost
	 * City's ~scale_by_playercount (player_count.rs2): base × (N − players) / N rounded down, the players counted up to
	 * N / 2, N the world's respawn_population (1,000, the recordings'; Lost City's is 4,000). Any other rock or world
	 * keeps upstream's seconds (Mining.java:293).
	 * Either is then the world's rock_respawn_percent of itself, rounded down, Jagex's ticks at least one.
	 */
	static int emptyMs(Script script, int rockId, int seconds, int players) {
		fastrsc.content.api.ServerConfiguration c = config(script);
		int percent = c.rockRespawnPercent();
		int ticks = jagexEmptyTicks(rockId, seconds);
		if (ticks > 0 && c.onJagexTick()) {
			int scaled = byPopulation(ticks, players, c.respawnPopulation());
			return (Math.max(1, scaled * percent / 100) - 1) * c.GAME_TICK;
		}
		return (int) (c.scaledGameMs(seconds * 1000L) * percent / 100);
	}

	/**
	 * {@code ticks} cut by the population, as Lost City's ~scale_by_playercount (player_count.rs2:1-4): ticks × (N − players)
	 * / N rounded down, the players counted up to N / 2 (its 2,000 of 4,000); N 0 cuts nothing.
	 */
	static int byPopulation(int ticks, int players, int population) {
		if (population == 0) {
			return ticks;
		}
		return (int) ((long) ticks * (population - Math.min(players, population / 2)) / population);
	}

	/** Jagex's ticks empty for the rock of that id whose ObjectMining.xml time is {@code seconds}; -1 for none. */
	static int jagexEmptyTicks(int rockId, int seconds) {
		int[] jagex = JAGEX_EMPTY_TICKS.get(rockId);
		return jagex != null && jagex[0] == seconds ? jagex[1] : -1;
	}

	/**
	 * Whether a swing reaches the gem table: one U[0, 255], a hit on less than 1, or 4 with the charged dragonstone amulet
	 * worn, as the recordings' 71 hits (29 gems, 42 slips) in 16,624 swings and 17 (8, 9) in 929 show, where upstream's
	 * U[1, 200] against 1 or 2 is drawn only on a swing that got the ore (Mining.java:240).
	 */
	static boolean gemSwing(Random gems, boolean dragonstone) {
		return gems.nextInt(256) < (dragonstone ? 4 : 1);
	}

	/**
	 * The gem table, a deliberate deviation (design §2, U232): one U[0, 127], a diamond on 0 and 1, a ruby on 2 to 9, an
	 * emerald on 10 to 25, a sapphire on 26 to 57 and {@link #SLIP} on 58 to 127, which the recordings' 24 sapphires, 8
	 * rubies, 5 emeralds and 51 slips fit, where upstream's U[0, 100] gives 10, 20, 30 and 41 of 101 and no slip
	 * (Mining.java:338-349).
	 */
	static int jagexGem(Random gems) {
		int rand = gems.nextInt(128);
		if (rand < 2) {
			return ItemId.UNCUT_DIAMOND.id();
		} else if (rand < 10) {
			return ItemId.UNCUT_RUBY.id();
		} else if (rand < 26) {
			return ItemId.UNCUT_EMERALD.id();
		} else if (rand < 58) {
			return ItemId.UNCUT_SAPPHIRE.id();
		} else {
			return SLIP;
		}
	}

	private int calcAxeBonus(Script script, int axeId) {
		//If server doesn't use batching, pickaxe shouldn't improve gathering chance
		if (!config(script).BATCH_PROGRESSION) {
			return 0;
		}
		int bonus = 0;
		switch (ItemId.getById(axeId)) {
			case BRONZE_PICKAXE:
				bonus = 0;
				break;
			case IRON_PICKAXE:
				bonus = 1;
				break;
			case STEEL_PICKAXE:
				bonus = 2;
				break;
			case MITHRIL_PICKAXE:
				bonus = 4;
				break;
			case ADAMANTITE_PICKAXE:
				bonus = 8;
				break;
			case RUNE_PICKAXE:
				bonus = 16;
				break;
		}
		return bonus;
	}

	/**
	 * Should we can get an ore from the rock?
	 */
	private boolean getOre(Script script, ObjectMiningDef def, int miningLevel, int axeId) {
		// Jagex's chance for the ores the recordings cover, a deliberate deviation (design §2, U210); the others, and the
		// custom batch with its pickaxe bonus, keep upstream's roll.
		int[] curve = config(script).BATCH_PROGRESSION ? null : jagexCurve(def.getOreId());
		if (curve == null) {
			return Formulae.calcGatheringSuccessfulLegacy(script, def.getReqLevel(), miningLevel, calcAxeBonus(script, axeId));
		}
		return jagexSwing(script, curve, def.getReqLevel(), miningLevel);
	}

	/**
	 * Jagex's chance of an ore from a swing, as {low, high}: interp(low, high) of the current level, low and high the
	 * chances in 256ths at levels 1 and 99 (Formulae.java:369-373), whatever the pickaxe, which sets only the swings a
	 * click takes; Tourist Trap's jail rocks always give. Clay, coal, gold, mithril, adamantite and runite are Jagex's
	 * own numbers for its later game, which the recordings fit; copper and tin, for which Jagex gave none, the
	 * recordings' fit; silver, for which Jagex gave none either, the later game's wiki value. Null for iron, whose Jagex
	 * numbers the recordings reject, and blurite, which has none.
	 */
	static int[] jagexCurve(int oreId) {
		return switch (ItemId.getById(oreId)) {
			case COPPER_ORE, TIN_ORE -> new int[] {96, 350};
			case CLAY -> new int[] {128, 400};
			case COAL -> new int[] {16, 100};
			case GOLD, GOLD_FAMILYCREST -> new int[] {7, 75};
			case SILVER -> new int[] {25, 200};
			case MITHRIL_ORE -> new int[] {4, 50};
			case ADAMANTITE_ORE -> new int[] {2, 25};
			case RUNITE_ORE -> new int[] {1, 18};
			case ROCKS -> new int[] {256, 256};
			default -> null;
		};
	}

	/** One U[1, 256], drawn first whatever the level as upstream's roll is (Formulae.java:332-343), against the curve. */
	static boolean jagexSwing(Script script, int[] curve, int levelReq, int miningLevel) {
		int roll = DataConversions.random(script, 1, 256);
		return miningLevel >= levelReq && roll <= 256 * Formulae.interp(curve[0], curve[1], miningLevel);
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject object, Item item) {
		final GameObjectDef def = player.getWorld().getServer().getEntityHandler().getGameObjectDef(object.getID());
		if (inArray(item.getCatalogId(), Formulae.miningAxeIDs) && (player.getConfig().GATHER_TOOL_ON_SCENERY || !player.getClientLimitations().supportsClickMine)
			&& def != null && def.command1.equalsIgnoreCase("mine") && object.getID() != 588 && object.getID() != 1227) {
			player.click = 0;
			handleMiningEntry(script, player, object, "mine");
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		final GameObjectDef def = player.getWorld().getServer().getEntityHandler().getGameObjectDef(obj.getID());
		return (inArray(item.getCatalogId(), Formulae.miningAxeIDs) && (player.getConfig().GATHER_TOOL_ON_SCENERY || !player.getClientLimitations().supportsClickMine)
			&& def != null && def.command1.equalsIgnoreCase("mine") && obj.getID() != 588 && obj.getID() != 1227);
	}
}

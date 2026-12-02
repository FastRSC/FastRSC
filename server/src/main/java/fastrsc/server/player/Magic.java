package fastrsc.server.player;

import fastrsc.server.CheckResult;
import fastrsc.server.action.Actions;
import fastrsc.server.action.Triggers;
import fastrsc.server.action.Triggers.Trigger;
import fastrsc.server.action.WalkToAction;
import fastrsc.server.combat.Combat;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.defs.OreRequirement;
import fastrsc.world.defs.SmeltingDef;
import fastrsc.world.defs.SpellDef;
import fastrsc.world.spawn.SceneryLoc;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntFunction;
import java.util.function.Supplier;

/**
 * Upstream's {@code SpellHandler} (net/rsc/handlers/SpellHandler.java) for the custom client: casts on
 * oneself (the teleports, Bones to Bananas, Charge), on a player or an NPC (the combat spells, the stat
 * curses, Crumble Undead, Iban Blast, the god spells), on an inventory item (the enchantments, the
 * talismans' curses, alchemy, Superheat), on a ground item (Telekinetic Grab), on scenery (the orbs) and
 * on the ground; a cast on a boundary is refused with upstream's line. Each hands its trigger to the
 * plugin seam where upstream does: {@code SpellNpc}, {@code SpellPlayer}, {@code SpellInv},
 * {@code SpellLoc}. Spell failure draws on ({@code spell-fail}, caster), damage on
 * ({@code magic-damage}, caster).
 */
final class Magic {

    /** {@code Constants.spellMap} (Constants.java:232-281): the client's spell index to {@code Spells}. */
    private static final String[] SPELLS = {
        "WIND_STRIKE", "CONFUSE", "WATER_STRIKE", "ENCHANT_LVL1_AMULET", "EARTH_STRIKE", "WEAKEN", "FIRE_STRIKE", "BONES_TO_BANANAS",
        "WIND_BOLT", "CURSE", "LOW_LEVEL_ALCHEMY", "WATER_BOLT", "VARROCK_TELEPORT", "ENCHANT_LVL2_AMULET", "EARTH_BOLT",
        "LUMBRIDGE_TELEPORT", "TELEKINETIC_GRAB", "FIRE_BOLT", "FALADOR_TELEPORT", "CRUMBLE_UNDEAD", "WIND_BLAST", "SUPERHEAT_ITEM",
        "CAMELOT_TELEPORT", "WATER_BLAST", "ENCHANT_LVL3_AMULET", "IBAN_BLAST", "ARDOUGNE_TELEPORT", "EARTH_BLAST",
        "HIGH_LEVEL_ALCHEMY", "CHARGE_WATER_ORB", "ENCHANT_LVL4_AMULET", "WATCHTOWER_TELEPORT", "FIRE_BLAST", "CLAWS_OF_GUTHIX",
        "SARADOMIN_STRIKE", "FLAMES_OF_ZAMORAK", "CHARGE_EARTH_ORB", "WIND_WAVE", "CHARGE_FIRE_ORB", "WATER_WAVE", "CHARGE_AIR_ORB",
        "VULNERABILITY", "ENCHANT_LVL5_AMULET", "EARTH_WAVE", "ENFEEBLE", "FIRE_WAVE", "STUN", "CHARGE",
    };

    /**
     * {@code SpellDamages.modernMagicProjectiles} (SpellDamages.java:76-125), the same against a player and
     * an NPC, by spell index; -1 for a spell it has none for.
     */
    private static final double[] MODERN_DAMAGE = new double[SPELLS.length];

    static {
        java.util.Arrays.fill(MODERN_DAMAGE, -1.0);
        int[] ids = {0, 2, 4, 6, 8, 11, 14, 17, 20, 23, 27, 32, 37, 39, 43, 45};
        double[] max = {1.0, 2.0, 3.0, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5, 7.0, 7.5, 8.0, 8.5, 9.0, 9.5, 10.0};
        for (int i = 0; i < ids.length; i++) {
            MODERN_DAMAGE[ids[i]] = max[i];
        }
    }

    private static final int WIND_STRIKE = 0;
    private static final int CONFUSE = 1;
    private static final int WATER_STRIKE = 2;
    private static final int ENCHANT_LVL1_AMULET = 3;
    private static final int EARTH_STRIKE = 4;
    private static final int WEAKEN = 5;
    private static final int FIRE_STRIKE = 6;
    private static final int BONES_TO_BANANAS = 7;
    private static final int CURSE = 9;
    private static final int LOW_LEVEL_ALCHEMY = 10;
    private static final int VARROCK_TELEPORT = 12;
    private static final int ENCHANT_LVL2_AMULET = 13;
    private static final int LUMBRIDGE_TELEPORT = 15;
    private static final int TELEKINETIC_GRAB = 16;
    private static final int FALADOR_TELEPORT = 18;
    private static final int CRUMBLE_UNDEAD = 19;
    private static final int SUPERHEAT_ITEM = 21;
    private static final int CAMELOT_TELEPORT = 22;
    private static final int ENCHANT_LVL3_AMULET = 24;
    private static final int IBAN_BLAST = 25;
    private static final int ARDOUGNE_TELEPORT = 26;
    private static final int HIGH_LEVEL_ALCHEMY = 28;
    private static final int CHARGE_WATER_ORB = 29;
    private static final int ENCHANT_LVL4_AMULET = 30;
    private static final int WATCHTOWER_TELEPORT = 31;
    private static final int CLAWS_OF_GUTHIX = 33;
    private static final int SARADOMIN_STRIKE = 34;
    private static final int FLAMES_OF_ZAMORAK = 35;
    private static final int CHARGE_EARTH_ORB = 36;
    private static final int CHARGE_FIRE_ORB = 38;
    private static final int CHARGE_AIR_ORB = 40;
    private static final int VULNERABILITY = 41;
    private static final int ENCHANT_LVL5_AMULET = 42;
    private static final int ENFEEBLE = 44;
    private static final int STUN = 46;
    private static final int CHARGE = 47;
    private static final int FIRE_BLAST = 32;
    /**
     * What the chaos gauntlets of Family Crest add to a bolt's maximum, as Jagex's, a
     * deliberate deviation (design §2, U204); upstream adds one (SpellHandler.java:1795-1800).
     */
    static final double CHAOS_BOLT_BONUS = 1.5;


    private static final int ATTACK = 0;
    private static final int DEFENSE = 1;
    private static final int STRENGTH = 2;
    private static final int HITS = 3;
    private static final int PRAYER = 5;
    private static final int MAGIC = 6;
    private static final int SMITHING = 13;
    /** {@code MessageType.QUEST}. */
    private static final int QUEST = 3;
    /** {@code KillType.MAGIC}. */
    private static final int KILL_MAGIC = 1;
    /** {@code Constants.CRUMBLE_UNDEAD_MAX}, and Iban Blast's (CombatFormula.java:96-100). */
    private static final int CRUMBLE_UNDEAD_MAX = 8;
    private static final int IBAN_BLAST_MAX = 15;
    /** {@code Quests.UNDERGROUND_PASS}. */
    private static final int UNDERGROUND_PASS = 41;

    /** {@code ItemId}: the runes the elemental staves stand in for, and the staves (SpellHandler.java:65-70). */
    private static final int FIRE_RUNE = 31;
    private static final int WATER_RUNE = 32;
    private static final int AIR_RUNE = 33;
    private static final int EARTH_RUNE = 34;
    private static final int[] FIRE_STAVES = {197, 615, 682};
    private static final int[] WATER_STAVES = {102, 616, 683};
    private static final int[] AIR_STAVES = {101, 617, 684};
    private static final int[] EARTH_STAVES = {103, 618, 685};
    private static final int MAGIC_CAPE = 1382;
    private static final int SMITHING_CAPE = 1383;
    private static final int STAFF_OF_ZAMORAK = 1216;
    private static final int STAFF_OF_GUTHIX = 1217;
    private static final int STAFF_OF_SARADOMIN = 1218;
    private static final int STAFF_OF_IBAN = 1000;
    private static final int GAUNTLETS_OF_CHAOS = 701;
    /** {@code Gauntlets.CHAOS}, the {@code famcrest_gauntlets} value of the chaos gauntlets. */
    private static final int GAUNTLETS_CHAOS = 2;
    /** {@code ItemId.ZAMORAK_CAPE}, {@code SARADOMIN_CAPE}, {@code GUTHIX_CAPE}. */
    private static final int[] GOD_CAPES = {1213, 1214, 1215};
    private static final int COINS = 10;
    private static final int BONES = 20;
    private static final int BANANA = 249;
    private static final int COAL = 155;
    private static final int COPPER_ORE = 150;
    private static final int IRON_ORE = 151;
    private static final int TIN_ORE = 202;
    private static final int ANA_IN_A_BARREL = 1039;
    private static final int KARAMJA_RUM = 318;
    private static final int PLAGUE_SAMPLE = 812;
    /** {@code ItemSmeltingDef} 9999: iron ore without the coal for steel smelts into iron (SpellHandler.java:1117-1119). */
    private static final int IRON_SMELT_WITHOUT_COAL = 9999;

    /** Per enchantment tier, the jewellery it takes, in its switch's order, and what each becomes (SpellHandler.java:816-1030). */
    private static final int[][] ENCHANT_FROM = {
        {302, 1504, 284, 1321}, {303, 1505, 285}, {304, 1506, 286}, {305, 1507, 287}, {610, 543},
    };
    private static final int[][] ENCHANT_TO = {
        {314, 1509, 1314, 1320}, {315, 1510, 1315}, {316, 1511, 1316}, {317, 1512, 1317}, {522, 0},
    };
    private static final String[][] ENCHANT_TYPE = {
        {"amulet", "crown", "ring", "ring"}, {"amulet", "crown", "ring"}, {"amulet", "crown", "ring"}, {"amulet", "crown", "ring"},
        {"amulet", ""},
    };
    private static final String[] ENCHANT_GEM = {"sapphire", "emerald", "ruby", "diamond", "dragonstone"};

    /** {@code buffTalisman}'s talismans, in order; the cursed and enfeebled ones follow the air ones' ids in it (SpellHandler.java:853-907). */
    private static final int[] TALISMANS = {1300, 1301, 1302, 1303, 1304, 1305, 1306, 1307, 1308, 1309, 1310, 1311};
    private static final int CURSED_AIR_TALISMAN = 1386;
    private static final int ENFEEBLED_AIR_TALISMAN = 1398;

    /** {@code handleChargeOrb}'s obelisks and orbs (SpellHandler.java:1934-1990). */
    private static final int AIR_OBELISK = 303;
    private static final int WATER_OBELISK = 300;
    private static final int EARTH_OBELISK = 304;
    private static final int FIRE_OBELISK = 301;
    private static final int AIR_ORB = 626;
    private static final int WATER_ORB = 613;
    private static final int EARTH_ORB = 627;
    private static final int FIRE_ORB = 612;

    /** What Telekinetic Grab refuses with "I can't use telekinetic grab on this object" (SpellHandler.java:1181-1206). */
    private static final int[] UNGRABBABLE = {1289, 1156, 991, 992, 993, 994, 1003, 1213, 1214, 1215, 746, 727, 728, 729, 730, 725, 723,
        557, 539, 27};
    /** The Legends Quest's carved-rock gems, as {id, x, y}, which no grab takes (SpellHandler.java:1218-1226). */
    private static final int[][] LEGENDS_GEMS = {
        {894, 471, 3722}, {163, 474, 3730}, {162, 471, 3734}, {161, 466, 3739}, {164, 460, 3737}, {892, 464, 3730}, {893, 469, 3728},
    };
    private static final int PRESENT = 980;
    private static final int A_BLUE_WIZARDS_HAT = 1264;
    private static final int GERTRUDES_CAT = 1093;
    private static final int PUMPKIN = 422;

    /** {@code NpcId}. */
    private static final int DELRITH = 35;
    private static final int LUCIEN_EDGE = 364;
    private static final int CHRONOZON = 315;
    /** {@code Quests.TEMPLE_OF_IKOV}, {@code ItemId.PENDANT_OF_ARMADYL}. */
    private static final int TEMPLE_OF_IKOV = 27;
    private static final int PENDANT_OF_ARMADYL = 726;
    private static final int SALARIN_THE_TWISTED = 567;
    private static final int[] KOLODIONS_AND_BATTLE_MAGES = {713, 757, 758, 759, 760, 789, 790, 791};
    /** The NPCs a player may cast at, unattackable as they are, while fighting them (SpellHandler.java:1398-1411). */
    private static final int[] FIGHT_BACK = {245, 246, 247, 288, 363, 362, 689, 688, 691, 682};

    /** The objects the god spells and Charge show where they land (SpellHandler.java:643-662). */
    private static final int CLAWS_OBJECT = 1142;
    private static final int SARADOMIN_OBJECT = 1031;
    private static final int FLAMES_OBJECT = 1036;
    private static final int CHARGE_OBJECT = 1147;

    /** Six minutes of the charge, in milliseconds of the authentic clock, unscaled (SpellHandler.java:751-752). */
    private static final int CHARGE_MS = 6 * 60000;

    private final GameWorld world;
    private final Actions actions;
    private final Items items;
    private final Combat combat;
    private final Supplier<Triggers> triggers;
    private final Ranged.AttackCheck checkAttack;
    private final IntFunction<Player> byIndex;
    private final Experience experience;

    Magic(GameWorld world, Actions actions, Items items, Combat combat, Supplier<Triggers> triggers, Ranged.AttackCheck checkAttack,
            IntFunction<Player> byIndex) {
        this.world = world;
        this.actions = actions;
        this.items = items;
        this.combat = combat;
        this.triggers = triggers;
        this.checkAttack = checkAttack;
        this.byIndex = byIndex;
        this.experience = new Experience(world);
    }

    /**
     * {@code SpellHandler.process} (SpellHandler.java:240-554): the spell index first in every packet, then its target
     * as {@code PayloadCustomParser} reads it (PayloadCustomParser.java:684-740). There is no duel to be in. The other
     * clients' branch (:261-438) checks the spell inside each case, which differs only for a boundary, never checked
     * (:369-380).
     */
    void handle(Player p, Inbound.Spell b) {
        Inbound.Op opcode = b.op();
        int spellIndex = b.spell();
        if ((p.busy && !p.inCombat()) || p.ranging()) {
            return;
        }
        if (!canCast(p)) {
            return;
        }
        // No changing the inventory by magic behind a trade's or a duel's screens (SpellHandler.java:253-257).
        if (opcode == Inbound.Op.CAST_ON_INVENTORY_ITEM && (p.trade.active || (p.duel.active && !p.inCombat()))) {
            return;
        }
        actions.resetAllExceptDueling(p);
        // The other clients' branch looks the player up before the spell's checks, so an index past the list throws first
        // (SpellHandler.java:284-285, World.java:263-265).
        if (opcode == Inbound.Op.PLAYER_CAST_PVP && !p.profile.spellChecksFirst()) {
            byIndex.apply(b.targetIndex());
        }
        if (opcode == Inbound.Op.CAST_ON_BOUNDARY && !p.profile.spellChecksFirst()) {
            Items.message(p, "@or1@This type of spell is not yet implemented.");
            return;
        }
        SpellDef spell = sanityChecks(p, spellIndex, opcode);
        if (spell == null) {
            return;
        }
        if (!successCheck(p, spell)) {
            return;
        }
        switch (opcode) {
            case CAST_ON_SELF -> {
                // The boost spells are no index of spellMap, so a custom client never casts one.
                if (spell.type() == 0) {
                    teleport(p, spell, spellIndex);
                    return;
                }
                groundCast(p, spell, spellIndex);
            }
            case PLAYER_CAST_PVP -> {
                if (spell.type() == 1 || spell.type() == 2) {
                    // World.getPlayer: an index past the list throws (SpellHandler.java:466, World.java:263-265).
                    Player target = byIndex.apply(b.targetIndex());
                    if (target == null) {
                        actions.resetPath(p);
                        return;
                    }
                    if (checkCastOnPlayer(p, target, spellIndex)) {
                        return;
                    }
                    mobCast(p, target, spellIndex, spell);
                }
            }
            case CAST_ON_NPC -> {
                if (spell.type() == 2) {
                    int index = b.targetIndex();
                    Npc n = index >= 0 && index < GameWorld.NPC_CAPACITY ? world.npcs[index] : null;
                    if (n == null) {
                        actions.resetPath(p);
                        return;
                    }
                    if (checkCastOnNpc(p, n, spell)) {
                        return;
                    }
                    mobCast(p, n, spellIndex, spell);
                }
            }
            case CAST_ON_INVENTORY_ITEM -> itemCast(p, spell, spellIndex, b.targetIndex());
            case CAST_ON_BOUNDARY -> Items.message(p, "@or1@This type of spell is not yet implemented.");
            case CAST_ON_SCENERY -> sceneryCast(p, spell, spellIndex, b.targetCoord().x(), b.targetCoord().y());
            case CAST_ON_GROUND_ITEM -> groundItemCast(p, spell, spellIndex, b.targetCoord().x(), b.targetCoord().y(), b.targetIndex());
            case CAST_ON_LAND -> groundCast(p, spell, spellIndex);
            default -> throw new IllegalStateException("not a spell opcode: " + opcode);
        }
    }

    /** {@code canCast} (SpellHandler.java:91-100): {@code castTimer} (Player.java:841-844). */
    private boolean canCast(Player p) {
        int hold = world.config.retro().rapidCastSpells() ? 0 : world.config.game().millisecondsBetweenCasts();
        if (world.wallTime() - p.lastSpellCast > hold) {
            return true;
        }
        // getSpellWait (Player.java:1571-1573).
        int wait = Math.max((int) ((world.config.game().millisecondsBetweenCasts() - (world.wallTime() - p.lastSpellCast)) / 1000D), 1);
        Items.message(p, "You need to wait " + wait + " seconds before you can cast another spell");
        actions.resetPath(p);
        return false;
    }

    /**
     * {@code EntityHandler.getSpellDef(Spells)} (EntityHandler.java:1039-1050): the first definition whose name,
     * without dashes and brackets and with spaces as underscores, is the spell's. A client index outside
     * {@code spellMap} gives upstream a null spell, on which this lookup throws. A retro book's spell
     * ({@link Inbound.Spell#RETRO}) is cast only on a world that defines it, which is not modelled; elsewhere it has no
     * definition, and the cast stops there (SpellHandler.java:189-194).
     */
    private SpellDef spellDef(int spellIndex) {
        int retro = spellIndex - Inbound.Spell.RETRO;
        if (retro >= 0 && retro < Inbound.Spell.RETRO_SPELLS.size()) {
            if (spellDefNamed(Inbound.Spell.RETRO_SPELLS.get(retro)) != null) {
                throw new UnsupportedOperationException("a retro book's spell, " + Inbound.Spell.RETRO_SPELLS.get(retro) + ", is not modelled");
            }
            return null;
        }
        if (spellIndex < 0 || spellIndex >= SPELLS.length) {
            // getSpellDef calls toString() on the null enum such an index maps to (EntityHandler.java:1044): the packet's
            // handler fails and the player is asked to leave (PayloadProcessorManager.java:166-168).
            throw new NullPointerException("no Spells for index " + spellIndex);
        }
        return spellDefNamed(SPELLS[spellIndex]);
    }

    SpellDef spellDefNamed(String spellsName) {
        for (SpellDef d : world.image.definitions().spells()) {
            if (d.name().replaceAll("[-()]", "").replaceAll(" ", "_").equalsIgnoreCase(spellsName)) {
                return d;
            }
        }
        return null;
    }

    /** {@code spellSanityChecks} (SpellHandler.java:189-226), with no duel to be in. */
    private SpellDef sanityChecks(Player p, int spellIndex, Inbound.Op opcode) {
        SpellDef spell = spellDef(spellIndex);
        if (spell == null) {
            return null;
        }
        if (spell.members() && !world.config.game().memberWorld()) {
            Items.message(p, "You need to login to a members world to use this spell");
            actions.resetPath(p);
            return null;
        }
        if (world.config.retro().dividedGoodEvil()) {
            throw new UnsupportedOperationException("good and evil magic are not modelled");
        }
        if (p.level[MAGIC] < spell.reqLevel()) {
            Items.message(p, "Your magic ability is not high enough for this spell.");
            actions.resetPath(p);
            return null;
        }
        if (opcode == Inbound.Op.CAST_ON_SELF && spell.type() == 0 && !canTeleport(p, spellIndex)) {
            return null;
        }
        // In a duel only the opponent may be cast on (SpellHandler.java:219-223).
        if (opcode != Inbound.Op.PLAYER_CAST_PVP && p.duel.active) {
            Items.message(p, "You can't do that during a duel!");
            return null;
        }
        return spell;
    }

    /**
     * {@code spellSuccessCheck} (SpellHandler.java:228-238), {@code Formulae.castSpell} (Formulae.java:209-229):
     * a failure locks casting for twenty seconds of game time.
     */
    private boolean successCheck(Player p, SpellDef spell) {
        if (castSpell(p, spell)) {
            return true;
        }
        Items.message(p, "The spell fails! You may try again in 20 seconds");
        items.playSound(p, "spellfail");
        p.lastSpellCast = world.wallTime() + world.scaledGameMs(20000);
        actions.resetPath(p);
        return false;
    }

    private boolean castSpell(Player p, SpellDef spell) {
        int levelDiff = p.level[MAGIC] - spell.reqLevel();
        int magicEquip = items.magicPoints(p);
        if (magicEquip >= 30 && levelDiff >= 5 || magicEquip >= 25 && levelDiff >= 6 || magicEquip >= 20 && levelDiff >= 7
                || magicEquip >= 15 && levelDiff >= 8 || magicEquip >= 10 && levelDiff >= 9) {
            return true;
        }
        if (levelDiff < 0) {
            return false;
        }
        if (levelDiff >= 10) {
            return true;
        }
        // DataConversions.random(0, (levelDiff + 2) * 2).
        return world.streams.stream("spell-fail", p.usernameHash).nextInt((levelDiff + 2) * 2 + 1) != 0;
    }

    /**
     * {@code checkSpellRunes} (SpellHandler.java:110-151): null when the magic cape spares the runes, else
     * the runes to take in the order upstream's {@code HashSet} of them iterates; a rune an elemental staff
     * worn stands in for is not among them. Throws {@link MissingRunes} with the line sent.
     */
    private List<SpellDef.RuneCost> checkSpellRunes(Player p, SpellDef spell, boolean rollMagicCape) throws MissingRunes {
        if (rollMagicCape && cape(p, MAGIC_CAPE, "cape-magic", 10)) {
            Items.message(p, "You manage to cast the spell without using any runes");
            return null;
        }
        List<SpellDef.RuneCost> consume = new ArrayList<>();
        for (SpellDef.RuneCost e : spell.requiredRunes()) {
            if (staffWorn(p, e.rune())) {
                continue;
            }
            if (countUnnoted(p, e.rune()) < e.count()) {
                Items.message(p, "You don't have all the reagents you need for this spell");
                throw new MissingRunes();
            }
            consume.add(e);
        }
        // HashSet<SimpleEntry<rune, count>> of default capacity: by (rune ^ count) & 15, then insertion order.
        consume.sort(java.util.Comparator.comparingInt(e -> bucket(e.rune() ^ e.count())));
        return consume;
    }

    private static int bucket(int h) {
        return (h ^ (h >>> 16)) & 15;
    }

    private static final class MissingRunes extends Exception {
        private static final long serialVersionUID = 1L;

        MissingRunes() {
            super(null, null, false, false);
        }
    }

    /**
     * {@code checkAndRemoveRunes(player, spell, magicCapeActivated)} (SpellHandler.java:158-177): a null
     * {@code capeActivated} may roll the cape, false checks again without it, true takes nothing.
     */
    @CheckResult
    boolean checkAndRemoveRunes(Player p, SpellDef spell, Boolean capeActivated) {
        if (capeActivated == null || !capeActivated) {
            List<SpellDef.RuneCost> runes;
            try {
                runes = checkSpellRunes(p, spell, capeActivated == null);
            } catch (MissingRunes e) {
                return false;
            }
            if (runes != null) {
                for (SpellDef.RuneCost r : runes) {
                    // Counted by checkSpellRunes; upstream reads none of the removals (SpellHandler.java:165).
                    var _ = items.carriedRemove(p, r.rune(), r.count(), false, true);
                }
            }
        }
        return true;
    }

    /**
     * {@code SkillCapes.shouldActivate(player, cape)} (SkillCapes.java:27-59): on custom-sprite worlds without
     * OpenPK points, worn, one U[1,99] roll on the cape's stream (SkillCapes.java:198-200), at most
     * {@code chance}.
     */
    private boolean cape(Player p, int capeId, String stream, int chance) {
        if (!world.config.custom().wantCustomSprites() || world.config.custom().wantOpenpkPoints()) {
            return false;
        }
        if (!items.hasEquipped(p, capeId)) {
            return false;
        }
        return (int) (world.streams.stream(stream, p.usernameHash).nextDouble() * 99) + 1 <= chance;
    }

    private boolean staffWorn(Player p, int rune) {
        int[] staves = switch (rune) {
            case FIRE_RUNE -> FIRE_STAVES;
            case WATER_RUNE -> WATER_STAVES;
            case AIR_RUNE -> AIR_STAVES;
            case EARTH_RUNE -> EARTH_STAVES;
            default -> new int[0];
        };
        for (int staff : staves) {
            if (items.hasEquipped(p, staff)) {
                return true;
            }
        }
        return false;
    }

    /** {@code Inventory.countId(id)}: the unnoted items of the id (Inventory.java:589-605). */
    private static int countUnnoted(Player p, int id) {
        long n = 0;
        for (Item i : p.inventory) {
            if (i.id == id && !i.noted) {
                n += i.amount;
            }
        }
        return (int) Math.min(n, Integer.MAX_VALUE);
    }

    /**
     * {@code finalizeSpell(player, spell, message, giveExp)} (SpellHandler.java:628-641): the sound, the
     * line (none for a null message, the default for an empty one), the experience, and the cast timer
     * from now.
     */
    void finalizeSpell(Player p, SpellDef spell, String message, boolean giveExp) {
        items.playSound(p, "spellok");
        if (message != null) {
            p.send(new Outbound.ServerMessage(0, QUEST, message.trim().isEmpty() ? "Cast spell successfully" : message));
        }
        if (giveExp) {
            experience.award(p, MAGIC, spell.exp(), true, false);
        }
        p.lastSpellCast = world.wallTime();
    }

    private static void quest(Player p, String message) {
        p.send(new Outbound.ServerMessage(0, QUEST, message));
    }

    /** {@code Point.inMageArena} (Point.java:422-424). */
    private static boolean inMageArena(Mob m) {
        return m.x >= 217 && m.x <= 239 && m.y >= 119 && m.y <= 141;
    }

    /** {@code Cache.getInt} of a {@code _casts} key. */
    private static int casts(Player p, String key) {
        return CacheRead.getInt(p, key);
    }

    private static boolean learnt(Player p, String spellName) {
        String key = spellName + "_casts";
        return p.cache.containsKey(key) && casts(p, key) >= 100;
    }

    // ---- on oneself and on the ground ----

    /** {@code handleGroundCast} (SpellHandler.java:702-758): Bones to Bananas and Charge; any other spell does nothing. */
    private void groundCast(Player p, SpellDef spell, int spellIndex) {
        if (spellIndex == BONES_TO_BANANAS) {
            bonesToBananas(p, spell);
        } else if (spellIndex == CHARGE) {
            charge(p, spell);
        }
    }

    /** Bones to Bananas (SpellHandler.java:704-723): the runes go first, then each unnoted bone, the last first, a banana for it. */
    private void bonesToBananas(Player p, SpellDef spell) {
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        int boneCount = countUnnoted(p, BONES);
        if (boneCount == 0) {
            Items.message(p, "You aren't holding any bones!");
            return;
        }
        for (int i = 0; i < boneCount; i++) {
            items.inventoryRemoveWhole(p, p.inventory.get(Items.lastIndexById(p, BONES, false)), true);
            var _ = items.inventoryAdd(p, BANANA, 1, false, true);
        }
        finalizeSpell(p, spell, "", true);
    }

    /**
     * Charge (SpellHandler.java:725-757): outside the Mage Arena only once a god spell is learnt and none is
     * half learnt; not where an object stands; six minutes of charge.
     */
    private void charge(Player p, SpellDef spell) {
        if (!inMageArena(p)) {
            String[] gods = {"Flames of Zamorak", "Saradomin strike", "Claws of Guthix"};
            boolean none = true;
            boolean halfLearnt = false;
            for (String g : gods) {
                if (p.cache.containsKey(g + "_casts")) {
                    none = false;
                    halfLearnt |= !learnt(p, g);
                }
            }
            if (none || halfLearnt) {
                Items.message(p, "this spell can only be used in the mage arena");
                return;
            }
        }
        if (objectInView(p, p.x, p.y) != null) {
            Items.message(p, "You can't charge power here, please move to a different area");
            return;
        }
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        Items.message(p, "@gre@You feel charged with magic power");
        addCharge(world, p, CHARGE_MS);
        // Cache.store(String, long): the int widens (Cache.java:74-76).
        p.cache.put("charge_remaining", (long) CHARGE_MS);
        godSpellObject(p, p, CHARGE);
        finalizeSpell(p, spell, "", true);
    }

    /** {@code ViewArea.getGameObject(location)} (ViewArea.java:36-43): the first object in view on the tile but a boundary. */
    private WorldObject objectInView(Player p, int x, int y) {
        return fastrsc.server.view.ViewUpdater.objectInView(world, p, x, y, false, 0);
    }

    /**
     * {@code Player.addCharge} (Player.java:772-788): a charge already on restarts its count; a new one is
     * the "Charge Spell Removal" event, which takes the charge and its saved time off when it runs.
     */
    static void addCharge(GameWorld world, Player p, long timeLeftMs) {
        if (p.chargeEvent != null) {
            p.chargeEvent.resetCountdown();
            return;
        }
        // A DelayedEvent's milliseconds, as ticks rounded up (DelayedEvent.java:15-17).
        long ticks = (int) Math.ceil((double) timeLeftMs / (double) world.gameTick);
        p.chargeEvent = new GameEvent(p, "Charge Spell Removal", GameEvent.Dedup.ALLOW_MULTIPLE, ticks) {
            @Override
            protected void run() {
                // removeCharge (Player.java:764-770).
                stop();
                p.chargeEvent = null;
                p.cache.remove("charge_remaining");
                Items.message(p, "@red@Your magic charge fades");
            }
        };
        world.events.add(p.chargeEvent);
    }

    /**
     * {@code canTeleport} (SpellHandler.java:1819-1853): not from past level 20 of the wilderness, the
     * Fisher King's realm, under the Grand Tree or the moderators' room, nor holding Ana; Ardougne and Watchtower
     * only once learnt. Ana's refusal is Jagex's, a deliberate deviation (design §2, U105): her second line two ticks
     * after the first, both game messages, the player busy between, so a cast then has no answer; so all 7 casts in the
     * rscplus archives' 2 recordings with it (R-36f7cd79 among them). Upstream calls {@code mes} and {@code delay} from
     * the packet handler (:1833-1836), which have no plugin task there (Functions.java:197), so the packet fails and
     * the player is logged out. The wilderness refusal's two lines come in one tick, as in each of the archives' 13.
     */
    private boolean canTeleport(Player p, int spellIndex) {
        boolean can = true;
        if (Interactions.wildernessLevel(p.x, p.y) >= 20 || inFisherKingRealm(p) || p.inBounds(410, 158, 422, 170)
                || (inModRoom(p) && !p.isAdmin())) {
            Items.message(p, "A mysterious force blocks your teleport spell!");
            Items.message(p, "You can't use teleport after level 20 wilderness");
            can = false;
        } else if (countUnnoted(p, ANA_IN_A_BARREL) > 0) {
            Items.message(p, "You can't teleport while holding Ana,");
            p.busy = true;
            // A player's event counts down first in the tick it is added, after the packets (PlayerTick.processTick), so
            // a countdown of 3 runs two ticks on.
            world.events.add(new GameEvent(p, "Ana's teleport refusal", GameEvent.Dedup.ALLOW_MULTIPLE, 3) {
                @Override
                protected void run() {
                    stop();
                    Items.message(p, "It's just too difficult to concentrate.");
                    // No script's: a script started in the cast's tick keeps the player (D-menu-cancel-keeps-busy).
                    world.free(p, 0);
                }
            });
            can = false;
        } else if (!p.cache.containsKey("ardougne_scroll") && spellIndex == ARDOUGNE_TELEPORT) {
            Items.message(p, "You don't know how to cast this spell yet");
            Items.message(p, "You need to do the plague city quest");
            can = false;
        } else if (!p.cache.containsKey("watchtower_scroll") && spellIndex == WATCHTOWER_TELEPORT) {
            Items.message(p, "You cannot cast this spell");
            Items.message(p, "You need to finish the watchtower quest first");
            can = false;
        }
        if (inModRoom(p)) {
            can = false;
        }
        return can;
    }

    /** {@code Point.isInFisherKingRealm} (Point.java:360-366). */
    private static boolean inFisherKingRealm(Player p) {
        return p.inBounds(388, 4, 427, 40) || p.inBounds(484, 4, 523, 40) || p.inBounds(411, 976, 519, 984)
                || p.inBounds(411, 1920, 518, 1925) || p.inBounds(511, 976, 519, 984) || p.inBounds(511, 1920, 518, 1925);
    }

    /** {@code Point.inModRoom} (Point.java:264-266). */
    private static boolean inModRoom(Player p) {
        return p.inBounds(64, 1639, 80, 1643);
    }

    /**
     * {@code handleTeleport} (SpellHandler.java:1855-1897): the runes; Karamja's rum left behind when leaving
     * Karamja or Brimhaven, a plague sample everywhere; the teleport with its bubble.
     */
    private void teleport(Player p, SpellDef spell, int spellIndex) {
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        boolean karamja = p.inBounds(323, 644, 679, 908);
        if (karamja || p.inBounds(435, 644, 477, 709)) {
            while (countUnnoted(p, KARAMJA_RUM) > 0) {
                var _ = items.carriedRemove(p, KARAMJA_RUM, 1, false, true);
            }
        }
        if (karamja && carries(p, KARAMJA_RUM)) {
            var _ = items.carriedRemove(p, KARAMJA_RUM, 1, false, true);
        }
        if (carries(p, PLAGUE_SAMPLE)) {
            Items.message(p, "the plague sample is too delicate...");
            Items.message(p, "it disintegrates in the crossing");
            while (countUnnoted(p, PLAGUE_SAMPLE) > 0) {
                var _ = items.carriedRemove(p, PLAGUE_SAMPLE, 1, false, true);
            }
        }
        int[] to = switch (spellIndex) {
            case VARROCK_TELEPORT -> new int[] {120, 504};
            case LUMBRIDGE_TELEPORT -> new int[] {120, 648};
            case FALADOR_TELEPORT -> new int[] {312, 552};
            case CAMELOT_TELEPORT -> new int[] {456, 456};
            case ARDOUGNE_TELEPORT -> new int[] {588, 621};
            case WATCHTOWER_TELEPORT -> new int[] {493, 3525};
            default -> null;
        };
        if (to != null) {
            actions.movement.walking.teleport(p, to[0], to[1], true);
        }
        finalizeSpell(p, spell, null, true);
    }

    /** {@code CarriedItems.hasCatalogID(id)}: an unnoted one in the inventory, else, on a tab world, worn (CarriedItems.java:46-64). */
    private boolean carries(Player p, int id) {
        if (countUnnoted(p, id) > 0) {
            return true;
        }
        return world.config.custom().wantEquipmentTab() && Items.equipmentSlotOf(p, id) != -1;
    }

    // ---- on an inventory item ----

    /**
     * {@code CAST_ON_INVENTORY_ITEM} (SpellHandler.java:490-517): an item spell, or with runecraft Curse and
     * Enfeeble, on the slot's item; a note does nothing; the plugins may take it ({@code SpellInv}, with
     * the slot, the item's id and the spell's {@code Spells} name), else {@code handleItemCast}
     * (SpellHandler.java:760-814), then a worn item is taken off.
     */
    private void itemCast(Player p, SpellDef spell, int spellIndex, int invIndex) {
        boolean runecraft = world.config.custom().wantRunecraft();
        if (spell.type() != 3 && !(runecraft && (spellIndex == CURSE || spellIndex == ENFEEBLE))) {
            return;
        }
        Item item = invIndex >= 0 && invIndex < p.inventory.size() ? p.inventory.get(invIndex) : null;
        if (item == null) {
            actions.resetPath(p);
            return;
        }
        if (item.noted) {
            Items.message(p, "Nothing interesting happens");
            return;
        }
        if (triggers.get().handle(Trigger.SPELL_INV, p, invIndex, item.id, SPELLS[spellIndex])) {
            return;
        }
        switch (spellIndex) {
            case ENCHANT_LVL1_AMULET -> enchant(p, item, spell, 0);
            case CURSE, ENFEEBLE -> buffTalisman(p, item, spell);
            case LOW_LEVEL_ALCHEMY -> alchemy(p, item, spell, 0.4D);
            case ENCHANT_LVL2_AMULET -> enchant(p, item, spell, 1);
            case SUPERHEAT_ITEM -> superheat(p, item, spell);
            case ENCHANT_LVL3_AMULET -> enchant(p, item, spell, 2);
            case HIGH_LEVEL_ALCHEMY -> alchemy(p, item, spell, 0.6D);
            case ENCHANT_LVL4_AMULET -> enchant(p, item, spell, 3);
            case ENCHANT_LVL5_AMULET -> enchant(p, item, spell, 4);
            default -> {}
        }
        // SpellHandler.java:811-813: a worn item the cast leaves is taken off, the client told; one the cast took is no
        // longer equipped, so unequipItem refuses it (Equipment.java:167-170).
        if (item.wielded) {
            var _ = items.unequip(p, item, world.config.custom().wantEquipmentTab() ? Items.Source.EQUIPMENT : Items.Source.INVENTORY,
                    true, false);
        }
    }

    /**
     * {@code enchantTier*Jewelry} (SpellHandler.java:816-1030): the tier's amulet, or on a tab world its crown
     * and rings too; the runes, then that very item for its enchanted one. The dragonstone tier checks the
     * item before the runes as the others do, and makes nothing it names of a ring (item 0).
     */
    private void enchant(Player p, Item item, SpellDef spell, int tier) {
        int[] from = ENCHANT_FROM[tier];
        int which = -1;
        for (int i = 0; i < from.length; i++) {
            if (item.id == from[i] && (i == 0 || world.config.custom().wantEquipmentTab())) {
                which = i;
                break;
            }
        }
        if (which == -1) {
            boolean tab = world.config.custom().wantEquipmentTab();
            String what = switch (tier) {
                case 0 -> tab ? " rings/amulets or opal rings" : "amulets";
                default -> tab ? "rings and amulets" : "amulets";
            };
            quest(p, "This spell can only be used on unenchanted " + ENCHANT_GEM[tier] + " " + what);
            return;
        }
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        if (!p.inventory.contains(item)) {
            return;
        }
        items.inventoryRemoveWhole(p, item, true);
        var _ = items.inventoryAdd(p, ENCHANT_TO[tier][which], 1, false, true);
        finalizeSpell(p, spell, "You succesfully enchant the " + ENCHANT_TYPE[tier][which], true);
    }

    /**
     * {@code buffTalisman} (SpellHandler.java:853-907): a talisman, the runes, then the last unnoted talisman
     * of its kind cursed or enfeebled.
     */
    private void buffTalisman(Player p, Item item, SpellDef spell) {
        int talismanIndex = -1;
        for (int i = 0; i < TALISMANS.length; i++) {
            if (item.id == TALISMANS[i]) {
                talismanIndex = i;
                break;
            }
        }
        if (talismanIndex == -1 || item.noted) {
            Items.message(p, "Nothing interesting happens");
            return;
        }
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        int last = Items.lastIndexById(p, item.id, false);
        if (last == -1) {
            return;
        }
        Item talisman = p.inventory.get(last);
        int becomes;
        if (spell.name().equalsIgnoreCase("curse")) {
            becomes = CURSED_AIR_TALISMAN + talismanIndex;
        } else if (spell.name().equalsIgnoreCase("enfeeble")) {
            becomes = ENFEEBLED_AIR_TALISMAN + talismanIndex;
        } else {
            return;
        }
        items.inventoryRemoveWhole(p, talisman, true);
        var _ = items.inventoryAdd(p, becomes, 1, false, true);
        finalizeSpell(p, spell, "You successfully cast " + spell.name() + " on the " + items.def(talisman.id).name(), true);
    }

    /**
     * {@code lowLevelAlchemy} and {@code highLevelAlchemy} (SpellHandler.java:1032-1108): not coins or notes;
     * the runes; Ana keeps her barrel and the caster the experience; else the item's whole amount taken
     * from the last of its id and coins for {@code share} of its price each.
     */
    private void alchemy(Player p, Item item, SpellDef spell, double share) {
        if (item.id == COINS) {
            quest(p, "That's already made of gold!");
            return;
        }
        if (world.config.custom().wantOpenpkPoints()) {
            throw new UnsupportedOperationException("OpenPK points' alchemy exceptions are not modelled");
        }
        if (item.noted) {
            Items.message(p, "You can't alch noted items");
            return;
        }
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        if (item.id == ANA_IN_A_BARREL) {
            Items.message(p, "@gre@Ana: Don't you start casting spells on me!");
            finalizeSpell(p, spell, null, true);
            return;
        }
        if (!items.carriedRemove(p, item.id, item.amount, false, true)) {
            return;
        }
        int value = (int) (items.def(item.id).defaultPrice() * share * item.amount);
        // Upstream reads no answer here either (SpellHandler.java:1066, :1105).
        var _ = items.inventoryAdd(p, COINS, value, false, true);
        finalizeSpell(p, spell, "Alchemy spell successful", true);
    }

    /**
     * {@code superheatItem} (SpellHandler.java:1110-1160): an ore but coal; its smelt's other ores carried
     * (iron without the coal for steel smelts as iron), the smithing level; the runes; then the ore, each
     * other ore (half the coal with the smithing cape) for the bar and its smithing experience.
     */
    private void superheat(Player p, Item item, SpellDef spell) {
        java.util.Map<Integer, SmeltingDef> smelting = world.image.definitions().itemSmelting();
        SmeltingDef def = smelting.get(item.id);
        if (def == null || item.id == COAL) {
            quest(p, "This spell can only be used on ore");
            return;
        }
        for (OreRequirement req : def.reqOres()) {
            if (countUnnoted(p, req.oreId()) < req.amount()) {
                if (item.id == IRON_ORE) {
                    def = smelting.get(IRON_SMELT_WITHOUT_COAL);
                    break;
                }
                if (item.id == TIN_ORE || item.id == COPPER_ORE) {
                    quest(p, "You also need some " + (item.id == TIN_ORE ? "copper" : "tin") + " to make bronze");
                    return;
                }
                quest(p, "You need " + req.amount() + " heaps of " + items.def(req.oreId()).name().toLowerCase() + " to smelt "
                        + items.def(item.id).name().toLowerCase().replaceAll("ore", ""));
                return;
            }
        }
        if (p.level[SMITHING] < def.requiredLvl()) {
            quest(p, "You need to be at least level-" + def.requiredLvl() + " smithing to smelt "
                    + items.def(def.barId()).name().toLowerCase().replaceAll("bar", ""));
            return;
        }
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        if (!p.inventory.contains(item)) {
            return;
        }
        items.inventoryRemoveWhole(p, item, true);
        for (OreRequirement req : def.reqOres()) {
            int toUse = req.amount();
            if (req.oreId() == COAL && cape(p, SMITHING_CAPE, "cape-smithing", 25)) {
                toUse = req.amount() / 2;
                Items.message(p, "You heat the ore using half the usual amount of coal");
            }
            for (int i = 0; i < toUse; i++) {
                // Counted above (SpellHandler.java:1153).
                var _ = items.carriedRemove(p, req.oreId(), 1, false, true);
            }
        }
        quest(p, "You make a bar of " + items.def(def.barId()).name().replace("bar", "").toLowerCase());
        var _ = items.inventoryAdd(p, def.barId(), 1, false, true);
        experience.award(p, SMITHING, def.exp(), true, false);
        finalizeSpell(p, spell, null, true);
    }

    // ---- on scenery and on a ground item ----

    /**
     * {@code CAST_ON_SCENERY} (SpellHandler.java:522-536): the object in view on the tile; the plugins may
     * take it ({@code SpellLoc}, with the object and the spell's name), else {@code handleChargeOrb}
     * (SpellHandler.java:1934-1990).
     */
    private void sceneryCast(Player p, SpellDef spell, int spellIndex, int x, int y) {
        WorldObject object = objectInView(p, x, y);
        if (object == null) {
            return;
        }
        if (triggers.get().handle(Trigger.SPELL_LOC, p, object, spell)) {
            return;
        }
        int orb = switch (spellIndex) {
            case CHARGE_AIR_ORB -> orb(p, object, AIR_OBELISK, AIR_ORB, "air");
            case CHARGE_WATER_ORB -> orb(p, object, WATER_OBELISK, WATER_ORB, "water");
            case CHARGE_EARTH_ORB -> orb(p, object, EARTH_OBELISK, EARTH_ORB, "earth");
            case CHARGE_FIRE_ORB -> orb(p, object, FIRE_OBELISK, FIRE_ORB, "fire");
            default -> -1;
        };
        if (orb == -1) {
            return;
        }
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        // Upstream reads no answer here either (SpellHandler.java:1984).
        var _ = items.inventoryAdd(p, orb, 1, false, true);
        items.playSound(p, "spellok");
        quest(p, "You succesfully charge the orb");
        experience.award(p, MAGIC, spell.exp(), true, false);
        p.lastSpellCast = world.wallTime();
    }

    private static int orb(Player p, WorldObject object, int obelisk, int orb, String element) {
        if (object.id() == obelisk) {
            return orb;
        }
        quest(p, "This spell can only be used on " + element + " obelisks");
        return -1;
    }

    /**
     * {@code CAST_ON_GROUND_ITEM} (SpellHandler.java:537-545) and {@code handleItemCast} on a ground item
     * (SpellHandler.java:1162-1333): the item in view; a walk to within four tiles of it, where the spell is
     * tried if the item is still there and in sight. Only Telekinetic Grab acts.
     */
    private void groundItemCast(Player p, SpellDef spell, int spellIndex, int x, int y, int itemId) {
        GroundItem item = fastrsc.server.view.ViewUpdater.visibleGroundItem(world, p, p, itemId, x, y);
        if (item == null) {
            return;
        }
        p.walkToAction = new WalkToAction.ToPoint(p, item.x, item.y, 4) {
            @Override
            protected void run() {
                actions.resetPath(player);
                if (!canCast(player) || fastrsc.server.view.ViewUpdater.visibleGroundItem(world, player, player, item.id, item.x, item.y) == null
                        || item.removed) {
                    return;
                }
                if (!actions.movement.reach.path(player.x, player.y, item.x, item.y)) {
                    quest(player, "I can't see the object from here");
                    actions.resetPath(player);
                    return;
                }
                actions.resetAllExceptDueling(player);
                if (spellIndex == TELEKINETIC_GRAB) {
                    telekineticGrab(player, spell, item);
                }
            }
        };
    }

    /** Telekinetic Grab (SpellHandler.java:1176-1330). */
    private void telekineticGrab(Player p, SpellDef spell, GroundItem item) {
        if (fastrsc.server.view.ViewUpdater.itemInvisibleTo(world, item, p)) {
            return;
        }
        for (int[] gem : LEGENDS_GEMS) {
            if (item.id == gem[0] && item.x == gem[1] && item.y == gem[2]) {
                return;
            }
        }
        if (item.id == PRESENT) {
            return;
        }
        if (contains(UNGRABBABLE, item.id)) {
            quest(p, "I can't use telekinetic grab on this object");
            return;
        }
        if (item.x >= 490 && item.x <= 500 && item.y >= 1408 && item.y <= 1415) {
            Items.message(p, "You can't cast this spell within the vicinity of the party hall");
            return;
        }
        if ((item.x == 490 || item.x == 495) && (item.y == 3520 || item.y == 3525)) {
            quest(p, "I can't see the object from here");
            return;
        }
        if (item.id == A_BLUE_WIZARDS_HAT) {
            Items.message(p, "The spell fizzles as the magical hat resists your spell.");
            return;
        }
        if (item.id == GERTRUDES_CAT) {
            Items.message(p, "I can't use telekinetic grab on the cat");
            return;
        }
        if (item.id == ANA_IN_A_BARREL) {
            Items.message(p, "I can't use telekinetic grab on Ana");
            return;
        }
        if (item.id == COINS && item.x == 358 && item.y == 3626) {
            Items.message(p, "The coins turn to dust in your inventory...");
            return;
        }
        if (item.x >= 97 && item.x <= 106 && item.y >= 1428 && item.y <= 1440) {
            Items.message(p, "Telekinetic grab cannot be used in here");
            return;
        }
        if (world.config.events().miceToMeetYouEvent() && item.x >= 114 && item.x <= 115 && item.y >= 532 && item.y <= 535 && item.id == PUMPKIN) {
            // SpellHandler.java:1273-1278. The delay(3) between the lines waits for nothing: the walk's action runs on
            // the game thread, which has no plugin task to pause (Functions.java:160-166, PluginTask.java:28-30).
            Items.message(p, "A strange power prevents you from telegrabbing the pumpkin.");
            Items.message(p, "@yel@Death: Do NOT cast magic on my belongings!!");
            return;
        }
        boolean belongs = item.belongsTo(world, p);
        if (fastrsc.server.npc.NpcAi.inWilderness(item.x, item.y) && !belongs && item.playerKill && p.ironMan >= 1 && p.ironMan <= 4) {
            Items.message(p, "You're an Ironman, so you can't loot items from players.");
            return;
        }
        if (!belongs && p.ironMan >= 1 && p.ironMan <= 4) {
            Items.message(p, "You're an Ironman, so you can't take items that other players have dropped.");
            return;
        }
        if (!belongs && item.transferIronman) {
            Items.message(p, "That belongs to a Transfer Ironman player.");
            return;
        }
        // SpellHandler.java:1299-1303.
        if (Items.isCert(item.id) && p.cache.containsKey("cert_optout") && item.owner != 0 && !belongs) {
            Items.message(p, "You have opted out of taking certs that other players have dropped.");
            return;
        }
        if (item.removed) {
            return;
        }
        if (!checkAndRemoveRunes(p, spell, null)) {
            return;
        }
        if (world.feed != null) {
            world.feed.bubble(p, item.x, item.y, true);
        }
        p.send(new Outbound.TeleBubble(true, item.x - p.x, item.y - p.y));
        for (Player other : fastrsc.server.view.ViewUpdater.playersInView(world, p.x, p.y)) {
            other.send(new Outbound.TeleBubble(true, item.x - other.x, item.y - other.y));
        }
        world.unregisterItem(item);
        finalizeSpell(p, spell, "Spell successful", true);
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, p, null, p.username + " telegrabbed " + items.def(item.id).name() + " x"
                + item.amount + " from (" + item.x + ", " + item.y + ") while standing at (" + p.x + ", " + p.y + ")");
        // Upstream reads no answer here either (SpellHandler.java:1328).
        var _ = items.inventoryAdd(p, item.id, item.amount, item.noted, true);
        world.took(p, item);
    }

    // ---- on a player or an NPC ----

    /**
     * Lucien's refusal of a spell from a player without the Pendant of Armadyl, paced as Jagex's server paces it, a
     * deliberate deviation (design §2, U175): the talk's interaction out of combat and his first line, his second three
     * ticks on, "You decide you don't want to attack Lucien really" three after that and "He is your friend" two after
     * that, both game messages; the caster busy until the last, and staying. Upstream's handler calls {@code npcsay},
     * whose waits return at once off a plugin task, then {@code mes}, which throws there (SpellHandler.java:592-599,
     * Functions.java:160-163, :196-197, PluginTask.java:28-30): the packet fails and the caster is asked to leave once
     * any fight ends (PayloadProcessorManager.java:166-168). Its code, had it run, means quest messages three ticks apart.
     */
    private void lucienRefuses(Player p, Npc n) {
        if (!p.inCombat()) {
            Actions.setInteractions(n, p, Npc.Interaction.NPC_TALK_TO);
        }
        if (!n.removed) {
            n.chat = Mob.ChatLine.said("I'm sure you don't want to attack me really", p);
        }
        p.busy = true;
        // A player's event counts down first in the tick it is added, after the packets (PlayerTick.processTick), so a
        // countdown of 4 runs three ticks on.
        world.events.add(new GameEvent(p, "Lucien's refusal", GameEvent.Dedup.ALLOW_MULTIPLE, 4) {
            private int step;

            @Override
            protected void run() {
                switch (step++) {
                    case 0 -> {
                        if (!n.removed) {
                            n.chat = Mob.ChatLine.said("I am your friend", p);
                        }
                        setDelayTicks(3);
                    }
                    case 1 -> {
                        Items.message(p, "You decide you don't want to attack Lucien really");
                        setDelayTicks(2);
                    }
                    default -> {
                        stop();
                        Items.message(p, "He is your friend");
                        // No script's: a script started in the cast's tick keeps the player (D-menu-cancel-keeps-busy).
                        world.free(p, 0);
                    }
                }
            }
        });
    }

    /**
     * {@code checkCastOnPlayer} (SpellHandler.java:557-575): a duel with no magic refuses; within spell range the
     * walk stops; the plugins may block ({@code SpellPlayer}, with the target and the spell's name).
     */
    private boolean checkCastOnPlayer(Player p, Player target, int spellIndex) {
        if (p.duel.active && p.duel.options[fastrsc.server.model.player.Duel.NO_MAGIC]) {
            Items.message(p, "Magic cannot be used during this duel!");
            return true;
        }
        if (p.withinRange(target, world.config.game().spellRangeDistance())) {
            actions.resetPath(p);
        }
        return triggers.get().handle(Trigger.SPELL_PLAYER, p, target, SPELLS[spellIndex]);
    }

    /**
     * {@code checkCastOnNpc} (SpellHandler.java:577-622): Delrith turns the spell away, and Lucien after Temple of Ikov
     * or without the pendant; within spell range the walk stops; the interaction is set and the plugins may block.
     */
    private boolean checkCastOnNpc(Player p, Npc n, SpellDef spell) {
        if (n.id == DELRITH) {
            Items.message(p, "Delrith can not be attacked without the Silverlight sword");
            return true;
        }
        if (n.id == LUCIEN_EDGE) {
            int stage = p.quests.getOrDefault(TEMPLE_OF_IKOV, 0);
            if (stage == -1 || stage == -2) {
                Items.message(p, "You have already completed this quest");
                return true;
            }
            if (!items.hasEquipped(p, PENDANT_OF_ARMADYL)) {
                lucienRefuses(p, n);
                return true;
            }
        }
        if (p.withinRange(n, world.config.game().spellRangeDistance())) {
            actions.resetPath(p);
        }
        if (n.id == CHRONOZON && spell.name().contains("blast")) {
            // Family Crest: each element's blast marked for Chronozon's death (SpellHandler.java:607-616).
            Items.message(p, "chronozon weakens");
            p.attributes.put("chronoz_" + spell.name().split(" ")[0].toLowerCase(), true);
        }
        Actions.setInteractions(n, p, Npc.Interaction.NPC_CAST_SPELL);
        return triggers.get().handle(Trigger.SPELL_NPC, p, n);
    }

    /**
     * {@code handleMobCast} (SpellHandler.java:1335-1812): a clear shot; at a player in a PvP zone, neither
     * side within its reattack immunity; then a walk to within four tiles with the shot open, where the
     * spell is cast: the dragons breathe, the runes go, the spell's own effect lands.
     */
    private void mobCast(Player p, Mob target, int spellIndex, SpellDef def) {
        // In a duel, a player other than the opponent is passed over (SpellHandler.java:1336-1341).
        if (p.duel.active && target instanceof Player other && !p.duel.recipient.username.toLowerCase().equals(other.username.toLowerCase())) {
            return;
        }
        if (!actions.movement.reach.path(p.x, p.y, target.x, target.y)) {
            quest(p, "I can't get a clear shot from here");
            actions.resetPath(p);
            return;
        }
        if (target instanceof Player other) {
            boolean pkZone = Interactions.wildernessLevel(p.x, p.y) > 0 || world.config.retro().usesPkMode();
            if (pkZone && !other.canBeReattacked(world)) {
                actions.resetPath(p);
                // The caster's own attack timer goes with it (Mob.java:1141-1143).
                p.ranAwayTimer = 0;
                return;
            }
            if (pkZone && !p.canBeReattacked(world)) {
                actions.resetPath(p);
                return;
            }
        }
        if (!p.withinRange(target, world.config.game().spellRangeDistance()) && p.inCombat()) {
            return;
        }
        if (world.config.retro().blockUseMagicInCombat() && p.inCombat()) {
            Items.message(p, "You cannot do that whilst fighting!");
            return;
        }
        actions.following.set(p, target, 1, true, false);
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, target, 4, false, WalkToAction.Type.ATTACKMAGIC) {
            @Override
            protected void run() {
                if (!actions.movement.reach.path(player.x, player.y, target.x, target.y)) {
                    quest(player, "I can't get a clear shot from here");
                    actions.resetPath(player);
                    return;
                }
                actions.following.reset(player);
                actions.resetPath(player);
                SpellDef spell = spellDef(spellIndex);
                if (!canCast(player) || Combat.hits(target) <= 0) {
                    actions.resetPath(player);
                    return;
                }
                if (!checkAttack.check(player, target, true)) {
                    if (target instanceof Player) {
                        actions.resetPath(player);
                        return;
                    }
                    boolean fightingBack = player.inCombat() && contains(FIGHT_BACK, ((Npc) target).id);
                    if (!fightingBack) {
                        Items.message(player, "I can't attack that");
                        actions.resetPath(player);
                        return;
                    }
                }
                List<SpellDef.RuneCost> necessaryRunes;
                try {
                    necessaryRunes = checkSpellRunes(player, spell, true);
                } catch (MissingRunes e) {
                    actions.resetPath(player);
                    return;
                }
                boolean capeActivated = necessaryRunes == null;
                boolean chase = true;
                if (target instanceof Npc n) {
                    combat.breatheAtShooter(player, n);
                    if (contains(KOLODIONS_AND_BATTLE_MAGES, n.id) && inMageArena(player)) {
                        // The arena's own fight reads the mark (SpellHandler.java:1458-1463).
                        chase = false;
                        player.attributes.put("maged_kolodion", true);
                    }
                }
                actions.resetAllExceptDueling(player);
                cast(player, target, spellIndex, spell, capeActivated, chase);
            }
        };
    }

    /** The spell's own part of the cast (SpellHandler.java:1471-1810). */
    private void cast(Player p, Mob target, int spellIndex, SpellDef spell, boolean capeActivated, boolean chase) {
        switch (spellIndex) {
            case CONFUSE, WEAKEN, CURSE, VULNERABILITY, ENFEEBLE, STUN -> statCurse(p, target, spellIndex, spell, capeActivated, chase);
            case CRUMBLE_UNDEAD -> crumbleUndead(p, target, spell, capeActivated, chase);
            case IBAN_BLAST -> ibanBlast(p, target, spell, capeActivated, chase);
            case CLAWS_OF_GUTHIX, SARADOMIN_STRIKE, FLAMES_OF_ZAMORAK -> godSpell(p, target, spellIndex, spell, capeActivated, chase);
            default -> {
                if (!checkAndRemoveRunes(p, spell, capeActivated)) {
                    return;
                }
                if (target instanceof Npc n && n.id == SALARIN_THE_TWISTED
                        && (spellIndex == WIND_STRIKE || spellIndex == WATER_STRIKE || spellIndex == EARTH_STRIKE || spellIndex == FIRE_STRIKE)) {
                    salarinStrike(p, n, spellIndex);
                    return;
                }
                double max = MODERN_DAMAGE[spellIndex];
                // The chaos gauntlets of Family Crest add to a bolt (SpellHandler.java:1795-1800).
                if (items.hasEquipped(p, GAUNTLETS_OF_CHAOS)) {
                    if (CacheRead.getInt(p, "famcrest_gauntlets") == GAUNTLETS_CHAOS && spell.name().contains("bolt")) {
                        max += CHAOS_BOLT_BONUS;
                    }
                }
                int damage = spellDamage(world.streams.stream("magic-damage", p.usernameHash), spellIndex, max);
                combat.castDebug(p, spell.name(), damage, target);
                combat.projectiles.fire(p, target, damage, 1, chase);
                p.killType = KILL_MAGIC;
                finalizeSpell(p, spell, "", true);
            }
        }
    }

    /**
     * A strike at Salarin the Twisted (SpellHandler.java:1743-1790): a fixed first hit, his shout, then a
     * second of U[0, n) a tick later on the caster's own tick, drawn now; the cast timer set with no sound
     * and no experience.
     */
    private void salarinStrike(Player p, Npc n, int spellIndex) {
        int firstDamage;
        int bound;
        switch (spellIndex) {
            case FIRE_STRIKE -> {
                firstDamage = 12;
                bound = 5;
            }
            case EARTH_STRIKE -> {
                firstDamage = 11;
                bound = 4;
            }
            case WATER_STRIKE -> {
                firstDamage = 10;
                bound = 3;
            }
            default -> {
                firstDamage = 9;
                bound = 2;
            }
        }
        int second = world.streams.stream("magic-damage", p.usernameHash).nextInt(bound);
        n.chat = Mob.ChatLine.said("Aaarrgh my head", p);
        combat.projectiles.fire(p, n, firstDamage, 1, true);
        // A MiniEvent of the caster's, one tick of milliseconds (MiniEvent.java:12-14).
        world.events.add(new GameEvent(p, "Salarin the Twisted Strike", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
            @Override
            protected void run() {
                n.level[Combat.HITS_SKILL] = Math.max(0, n.level[Combat.HITS_SKILL] - second);
                n.damageUpdate = second;
                if (n.level[Combat.HITS_SKILL] <= 0) {
                    combat.deaths.killed(n, p);
                }
                stop();
            }
        });
        quest(p, "Cast spell successfully");
        p.lastSpellCast = world.wallTime();
    }

    /**
     * The stat curses (SpellHandler.java:1548-1608): the stat lowered by a twentieth or a tenth, rounded up,
     * fixed as the spell is cast and set as it lands; refused while the stat is down already.
     */
    private void statCurse(Player p, Mob target, int spellIndex, SpellDef spell, boolean capeActivated, boolean chase) {
        double lowersBy;
        int stat;
        String message;
        switch (spellIndex) {
            case CONFUSE -> {
                lowersBy = 0.05;
                stat = ATTACK;
                message = "Your attack has been reduced by a confuse spell!";
            }
            case WEAKEN -> {
                lowersBy = 0.05;
                stat = STRENGTH;
                message = "Your strength has been reduced by a weaken spell!";
            }
            case CURSE -> {
                lowersBy = 0.05;
                stat = DEFENSE;
                message = "Your defense has been reduced by a curse spell!";
            }
            case VULNERABILITY -> {
                lowersBy = 0.10;
                stat = DEFENSE;
                message = "Your defense has been reduced by a vulnerability spell!";
            }
            case ENFEEBLE -> {
                lowersBy = 0.10;
                stat = STRENGTH;
                message = "Your strength has been reduced by an enfeeble spell!";
            }
            default -> {
                lowersBy = 0.10;
                stat = ATTACK;
                message = "Your attack has been reduced by a stun spell!";
            }
        }
        int level = level(target, stat);
        int lowerBy = (int) Math.ceil(level * lowersBy);
        int newStat = level - lowerBy;
        if (level < maxLevel(target, stat)) {
            quest(p, "Your opponent already has weakened " + SKILL_NAMES[stat]);
            return;
        }
        if (!checkAndRemoveRunes(p, spell, capeActivated)) {
            return;
        }
        combat.projectiles.fireEffect(p, target, "CustomProjectileEvent (stat curse)", 1, chase, () -> {
            setLevel(target, stat, newStat);
            if (target instanceof Player victim) {
                Items.message(victim, message);
            }
        });
        finalizeSpell(p, spell, "", true);
    }

    /** {@code Skills.getSkill(stat).getLongName().toLowerCase()} for the combat stats a curse lowers. */
    private static final String[] SKILL_NAMES = {"attack", "defense", "strength"};

    /**
     * Crumble Undead (SpellHandler.java:1610-1628): not at a player; at a skeleton, zombie or ghost by name;
     * the damage drawn before the runes are checked, so a cast refused for its runes still draws.
     */
    private void crumbleUndead(Player p, Mob target, SpellDef spell, boolean capeActivated, boolean chase) {
        if (target instanceof Player) {
            Items.message(p, "You can not use this spell on a Player");
            return;
        }
        String name = ((Npc) target).def.name().toLowerCase();
        if (!(name.contains("skeleton") || name.contains("zombie") || name.contains("ghost"))) {
            quest(p, "This spell can only be used on skeletons, zombies and ghosts");
            return;
        }
        int damage = spellDamage(world.streams.stream("magic-damage", p.usernameHash), CRUMBLE_UNDEAD, CRUMBLE_UNDEAD_MAX);
        if (!checkAndRemoveRunes(p, spell, capeActivated)) {
            return;
        }
        combat.projectiles.fire(p, target, damage, 1, chase);
        finalizeSpell(p, spell, "", true);
    }

    /**
     * Iban Blast (SpellHandler.java:1630-1653): Underground Pass done, the staff of Iban wielded and charged;
     * a charge spent; up to 15 damage, a projectile of Iban's kind.
     */
    private void ibanBlast(Player p, Mob target, SpellDef spell, boolean capeActivated, boolean chase) {
        if (p.quests.getOrDefault(UNDERGROUND_PASS, 0) != -1) {
            Items.message(p, "you need to complete underground pass quest to cast this spell");
            return;
        }
        if (!items.hasEquipped(p, STAFF_OF_IBAN)) {
            Items.message(p, "you need the staff of iban to cast this spell");
            return;
        }
        String key = spell.name() + "_casts";
        if (p.cache.containsKey(key) && casts(p, key) < 1) {
            Items.message(p, "you need to recharge the staff of iban");
            Items.message(p, "at iban's temple");
            return;
        }
        if (!checkAndRemoveRunes(p, spell, capeActivated)) {
            return;
        }
        if (p.cache.containsKey(key)) {
            p.cache.put(key, casts(p, key) - 1);
        }
        combat.projectiles.fire(p, target, magicDamage(p, IBAN_BLAST_MAX), 4, chase);
        finalizeSpell(p, spell, "", true);
    }

    /**
     * The god spells (SpellHandler.java:1655-1720): the god's staff wielded; outside the Mage Arena only
     * once learnt; in it, each cast counted towards the hundred; the object and drain where nothing stands
     * on the target's tile; 18 at most, 25 charged in a god cape.
     */
    private void godSpell(Player p, Mob target, int spellIndex, SpellDef spell, boolean capeActivated, boolean chase) {
        int staff = spellIndex == CLAWS_OF_GUTHIX ? STAFF_OF_GUTHIX : spellIndex == SARADOMIN_STRIKE ? STAFF_OF_SARADOMIN : STAFF_OF_ZAMORAK;
        if (!items.hasEquipped(p, staff)) {
            String god = spellIndex == CLAWS_OF_GUTHIX ? "guthix" : spellIndex == SARADOMIN_STRIKE ? "saradomin" : "zamorak";
            Items.message(p, "you must weild the staff of " + god + " to cast this spell");
            return;
        }
        if (world.config.custom().wantOpenpkPoints()) {
            throw new UnsupportedOperationException("OpenPK points' god spell levels are not modelled");
        }
        String key = spell.name() + "_casts";
        if (!inMageArena(p) && !learnt(p, spell.name())) {
            Items.message(p, "this spell can only be used in the mage arena");
            Items.message(p, "You must learn this spell first, you need "
                    + (p.cache.containsKey(key) ? String.valueOf(100 - casts(p, key)) : "100") + " more casts in the mage arena");
            return;
        }
        if (!checkAndRemoveRunes(p, spell, capeActivated)) {
            return;
        }
        if (inMageArena(p)) {
            if (p.cache.containsKey(key)) {
                int casts = casts(p, key);
                p.cache.put(key, casts + 1);
                if (casts == 99) {
                    Items.message(p, "Well done .. you can now use the " + spell.name() + " outside the arena");
                }
            } else {
                p.cache.put(key, 1);
            }
        }
        boolean giveExp = true;
        if (sceneryOnTile(target.x, target.y) == null) {
            if (world.config.client().wantBuggedClawsXp() && spellIndex == CLAWS_OF_GUTHIX && level(target, DEFENSE) < maxLevel(target, DEFENSE)) {
                giveExp = false;
            }
            godSpellObject(p, target, spellIndex);
        }
        int godSpellMax = p.chargeEvent != null && wearsGodCape(p) ? 25 : 18;
        combat.projectiles.fire(p, target, magicDamage(p, godSpellMax), 1, chase);
        finalizeSpell(p, spell, "", giveExp);
    }

    /**
     * {@code godSpellObject} (SpellHandler.java:643-700): the spell's object on the target's tile for two
     * ticks; then, but for Charge, the stat it drains: Claws of Guthix defense and Flames of Zamorak magic by
     * one and a twentieth, only when not drained already (a player told so), Saradomin strike prayer by one
     * always.
     */
    private void godSpellObject(Player p, Mob target, int spellIndex) {
        int objectId = switch (spellIndex) {
            case CLAWS_OF_GUTHIX -> CLAWS_OBJECT;
            case SARADOMIN_STRIKE -> SARADOMIN_OBJECT;
            case FLAMES_OF_ZAMORAK -> FLAMES_OBJECT;
            default -> CHARGE_OBJECT;
        };
        WorldObject o = world.sceneryChanges.register(new SceneryLoc(objectId, target.x, target.y, 0, 0));
        // ObjectRemover: a GameTickEvent of two ticks.
        world.events.add(new fastrsc.server.event.WorldEvent("Object Remover", 2, () -> world.sceneryChanges.unregister(o)));
        if (spellIndex == CHARGE) {
            return;
        }
        int stat = spellIndex == CLAWS_OF_GUTHIX ? DEFENSE : spellIndex == SARADOMIN_STRIKE ? PRAYER : MAGIC;
        if (target instanceof Npc && stat != DEFENSE) {
            if (stat == PRAYER) {
                // An NPC's prayer, which nothing reads, and whose setLevel resyncs nothing (Skills.java:114-121).
                return;
            }
            // An NPC's magic is its minimum level over a maximum of 0 (Skills.java:45-47, :330-341): never weakened
            // by that test, set to 0, and only the restoration's resync shows (Skills.java:114-117).
            world.npcStatSet.accept((Npc) target);
            return;
        }
        int level = level(target, stat);
        int lowerBy = stat == PRAYER ? 1 : 1 + (int) (level * 0.05);
        if (stat != PRAYER) {
            if (level < maxLevel(target, stat)) {
                quest(p, "Your opponent already has weakened " + (stat == DEFENSE ? "defense" : "magic"));
                return;
            }
            if (target instanceof Player victim) {
                Items.message(victim, "Your " + (stat == DEFENSE ? "defence" : "magic") + " has been reduced by the spell!");
            }
        }
        setLevel(target, stat, level - lowerBy);
    }

    /** {@code mob.getRegion().getGameObject(tile, player)}: scenery on the tile, in its region (Region.java:194-210). */
    private WorldObject sceneryOnTile(int x, int y) {
        for (WorldObject o : world.regions.objects(fastrsc.server.model.Regions.regionOf(x, y))) {
            if (o.type() == 0 && o.x() == x && o.y() == y) {
                return o;
            }
        }
        return null;
    }

    private boolean wearsGodCape(Player p) {
        for (int cape : GOD_CAPES) {
            if (items.hasEquipped(p, cape)) {
                return true;
            }
        }
        return false;
    }

    private static int level(Mob m, int stat) {
        return m instanceof Player p ? p.level[stat] : ((Npc) m).level[stat];
    }

    private static int maxLevel(Mob m, int stat) {
        return m instanceof Player p ? p.maxLevel[stat] : ((Npc) m).maxLevel[stat];
    }

    /** {@code Skills.setLevel(stat, level)} (Skills.java:106-122): a player's sent, an NPC's restoration resynced. */
    private void setLevel(Mob m, int stat, int level) {
        if (m instanceof Player p) {
            Experience.setLevel(world, p, stat, level);
            return;
        }
        Npc n = (Npc) m;
        n.level[stat] = Math.max(level, 0);
        if (stat != HITS) {
            world.npcStatSet.accept(n);
        }
    }

    /** {@code CombatFormula.calculateMagicDamage} (CombatFormula.java:58-62): U[0, floor(max)]. */
    private int magicDamage(Player p, double max) {
        return world.streams.stream("magic-damage", p.usernameHash).nextInt((int) Math.floor(max) + 1);
    }

    /**
     * An elemental spell's or Crumble Undead's damage, one draw on {@code magic}. A maximum that is a whole number is
     * Jagex's: a real U[0, max + 1/2) floored, U[0, 2 max] halved, so the maximum comes up half as often as each lower
     * value, a deliberate deviation (design §2, U203). Upstream draws U[0, floor(max)] (CombatFormula.java:58-62), whose
     * comment guesses that powers ending in 5 were meant to hit their maximum more often; for a maximum ending in .5 the
     * two are the same, and that draw is kept. Fire blast's maximum comes up as often as the others in Jagex's
     * recordings, as a power of 85 would, so it keeps upstream's draw too.
     */
    static int spellDamage(fastrsc.server.rng.Stream magic, int spellIndex, double max) {
        if (max == Math.floor(max) && spellIndex != FIRE_BLAST) {
            return magic.nextInt(2 * (int) max + 1) / 2;
        }
        return magic.nextInt((int) Math.floor(max) + 1);
    }

    private static boolean contains(int[] a, int v) {
        for (int x : a) {
            if (x == v) {
                return true;
            }
        }
        return false;
    }
}

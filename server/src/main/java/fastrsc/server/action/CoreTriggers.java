package fastrsc.server.action;

import fastrsc.server.combat.Combat;
import fastrsc.server.event.PluginEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Items;
import java.util.Map;

/**
 * The triggers whose default handler is core, run as upstream runs them when no plugin blocks: the
 * default's action queued as its plugin event. A trigger a plugin might block, by the plugins' own
 * tests, needs content and is logged, as {@link Triggers#none} does with every other trigger. The
 * engine's own plugin classes (the test fixtures) block as theirs do. What the server runs without the
 * content module.
 */
public final class CoreTriggers implements Triggers {

    /**
     * Every NPC an {@code AttackNpcTrigger} plugin's block names (GnomeNpcs, VampireSlayer, PkBot,
     * WitchesHouse, LostCity, the Legends Quest NPCs, GrandTree, DemonSlayer, WatchTowerGorad,
     * WeaponMaster, TempleOfIkov, TouristTrap, Necromancer, Zamorak, MageArena, HerosQuest), whatever
     * its other conditions: the tutorial's chicken is left out, since CombatInstructor never blocks it.
     */
    private static final int[] ATTACK_BLOCKED = {
        35, 37, 96, 139, 140, 216, 244, 259, 358, 364, 473, 550, 561, 663, 668, 669, 670, 683, 690, 692, 702, 713, 757, 758, 759, 760, 761,
        762, 766, 767, 769, 772, 789, 790, 791, 816,
    };

    /**
     * Every NPC a {@code PlayerRangeNpcTrigger} plugin's block names, whatever its other conditions (the
     * Legends Quest NPCs, TempleOfIkov, GnomeNpcs, HerosQuest, DemonSlayer, Necromancer, TouristTrap,
     * Zamorak).
     */
    private static final int[] RANGE_BLOCKED = {
        35, 139, 140, 259, 358, 361, 364, 595, 597, 598, 599, 600, 602, 603, 604, 605, 606, 607, 608, 663, 668, 669, 670, 690, 692,
        702, 761, 762, 766, 767, 769, 772,
    };

    /**
     * Every NPC a {@code SpellNpcTrigger} plugin's block names, whatever its other conditions (PkBot,
     * MageArena, GnomeNpcs, HerosQuest, TempleOfIkov, ShiloVillageNazastarool, TouristTrap, the Legends
     * Quest NPCs, SalarinTheTwistedMageAI, Necromancer, Zamorak); CombatInstructor's tutorial block as
     * {@link #attackBlocked} takes it.
     */
    private static final int[] SPELL_BLOCKED = {
        139, 140, 259, 358, 361, 567, 595, 597, 598, 599, 600, 602, 603, 604, 605, 606, 607, 608, 613, 614, 615, 663, 668, 669, 670,
        690, 692, 702, 713, 757, 758, 759, 760, 761, 762, 766, 767, 769, 772, 789, 790, 791, 816,
    };

    /** Every NPC an {@code EscapeNpcTrigger} plugin's block names (ShiloVillageNazastarool, the Legends Quest NPCs). */
    private static final int[] ESCAPE_BLOCKED = {613, 614, 615, 663, 761, 762, 766, 769};

    /** {@code ItemId.SLAVES_ROBE_BOTTOM}, {@code SLAVES_ROBE_TOP}; {@code Quests.TOURIST_TRAP}. */
    private static final int SLAVES_ROBE_BOTTOM = 1022;
    private static final int SLAVES_ROBE_TOP = 1023;
    private static final int TOURIST_TRAP = 43;
    /** {@code ItemId.SLEEPING_BAG}, {@code DRAGONSTONE_RING}, {@code DRAGONSTONE_CROWN}. */
    private static final int SLEEPING_BAG = 1263;
    private static final int DRAGONSTONE_RING = 543;
    private static final int DRAGONSTONE_CROWN = 1508;
    /** {@code ItemId.KITTEN}. */
    private static final int KITTEN = 1096;
    /** {@code ItemId.BAD_OR_UNFERMENTED_WINE}. */
    private static final int UNFERMENTED_WINE = 180;
    /** {@code LegendsQuestDarkMetalGate.DARK_METAL_GATE}. */
    private static final int DARK_METAL_GATE = 1165;

    /**
     * The items a {@code UseObjTrigger} plugin's block uses on a ground item: Eak's and Firemaking's tinderbox,
     * Gertrude's cat's milk, sardine and kittens, the Clock Tower's bucket of water, PotFlour's pot.
     */
    private static final int[] USE_OBJ_BLOCKED = {166, 22, 1094, 1095, 50, 135};
    /**
     * Every NPC a {@code KillNpcTrigger} plugin's block names, whatever its other conditions (ABoneToPick,
     * BioHazard, CombatInstructor, DemonSlayer, DragonSlayer, FamilyCrest, FightArena, GrandTree,
     * HazeelCult, HerosQuest, the Legends Quest NPCs, LostCity, MageArena, MerlinsCrystal, Necromancer,
     * PeterSkippin, PkBot, ShieldOfArrav, ShiloVillageNazastarool, TempleOfIkov, TheHolyGrail, TouristTrap,
     * TreeGnomeVillage, the Underground Pass NPCs, VampireSlayer, WatchTowerGorad, WitchesHouse,
     * WitchesPotion).
     */
    private static final int[] KILL_BLOCKED = {
        25, 29, 35, 96, 177, 178, 179, 180, 181, 182, 192, 196, 216, 244, 245, 246, 247, 259, 276, 315, 358, 361, 364, 383, 384,
        386, 388, 401, 410, 427, 473, 495, 561, 568, 613, 614, 615, 632, 633, 641, 645, 646, 647, 658, 663, 669, 683, 713, 757,
        758, 759, 760, 761, 762, 769, 816, 822, 827, 828,
    };

    /**
     * Every item a {@code TakeObjTrigger} plugin's block names wherever it lies, whatever its other
     * conditions (SwampToads, SeaSlug, Death, GertrudesCat, TheRestlessGhost, GnomeBall, DwarfCannon,
     * MageArena, Tourist_Trap_Mechanism, TempleOfIkov, MurderMystery, ShantayPassNpcs, UndergroundPassOrbs,
     * ClockTower, WatchTowerMechanism, HerosQuest, UndergroundPassKardiaTheWitch, ThessaliasClothes,
     * IronMan, TeaSeller, PotFlour).
     */
    private static final int[] TAKE_BLOCKED = {
        23, 27, 422, 557, 583, 723, 725, 727, 728, 729, 730, 769, 895, 981, 991, 992, 993, 994, 1003, 1037, 1039, 1046, 1087, 1093,
        1099, 1152, 1153, 1154, 1156, 1204, 1205, 1213, 1214, 1215, 1285, 1289, 1290, 1291, 1292, 1293, 1294, 1295, 1296, 1297,
        1298, 1486, 1487, 1516, 1554, 1555, 1556, 1557, 1558, 1559,
    };

    /**
     * Each item a {@code TakeObjTrigger} plugin's block names on one tile, as {id, x, y} (WitchesHouse,
     * LegendsQuestViyeldi, TheHolyGrail, LegendsQuestGameObjects, ShiloVillageUtils, WeaponMaster, Zamorak).
     */
    private static final int[][] TAKE_BLOCKED_AT = {
        {539, 351, 491}, {1264, 426, 3708}, {746, 418, 1924}, {894, 471, 3722}, {163, 474, 3730}, {162, 471, 3734}, {161, 466, 3739},
        {164, 460, 3737}, {892, 464, 3730}, {893, 469, 3728}, {10, 358, 3626}, {59, 105, 1476}, {59, 107, 1476}, {501, 333, 434},
        {246, 333, 434},
    };

    /**
     * Every item a {@code DropObjTrigger} plugin's block names, whatever its other conditions
     * (CombatOdyssey, WitchesHouse, GertrudesCat, KittenToCat, ShiloVillageUtils, MerlinsCrystal,
     * Tourist_Trap_Mechanism, LegendsQuestOnDrop, DigsiteMiscs); GnomeBar's and GnomeRestaurant's never block.
     */
    private static final int[] DROP_BLOCKED = {
        319, 604, 835, 852, 958, 959, 960, 961, 962, 972, 973, 974, 976, 977, 1039, 1095, 1096, 1161, 1176, 1178, 1180, 1189, 1219,
        1220, 1221, 1222, 1231, 1232, 1267, 1286, 1287, 1553,
    };

    /**
     * Every item a {@code UsePlayerTrigger} plugin's block names, whatever its other conditions
     * (ArravInvUseOnPlayer, ChristmasCracker, Present, GnomeBall, Fluffs, HalloweenCracker, EakTheMouse,
     * CombatOdyssey).
     */
    private static final int[] USE_PLAYER_BLOCKED = {48, 53, 54, 61, 575, 582, 585, 980, 981, 1093, 1330, 1495, 1553};

    private final GameWorld world;
    private final Combat combat;
    private final Items items;
    private final Map<String, Content.Native> natives;
    private final Triggers rest;

    public CoreTriggers(GameWorld world, Combat combat, Items items, Map<String, Content.Native> natives) {
        this.world = world;
        this.combat = combat;
        this.items = items;
        this.natives = natives;
        this.rest = Triggers.none(world);
    }

    @Override
    public boolean handle(Trigger trigger, Player player, Object... data) {
        boolean nativeBlocked = false;
        for (Map.Entry<String, Content.Native> e : natives.entrySet()) {
            if (e.getValue().block(trigger, player, data)) {
                nativeBlocked = true;
                String simple = e.getKey().substring(e.getKey().lastIndexOf('.') + 1);
                world.events.add(new PluginEvent(player, simple + ".on" + name(trigger), () -> e.getValue().run(trigger, player, data)));
            }
        }
        if (nativeBlocked) {
            return true;
        }
        if (trigger == Trigger.WEAR_OBJ) {
            // WearObjTrigger: only the default handler has it (Default.java:403-411).
            Item item = (Item) data[2];
            Items.Source from = (Items.Source) data[3];
            world.events.add(new PluginEvent(player, "Default.onWearObj", () -> items.equip(player, item, from, true, true)));
            return false;
        }
        if (trigger == Trigger.REMOVE_OBJ) {
            Item item = (Item) data[2];
            Items.Source to = (Items.Source) data[3];
            // RemoveObjTrigger: Tourist Trap blocks the slave robes in its cave (Tourist_Trap_Mechanism.java:38-41).
            if ((item.id == SLAVES_ROBE_BOTTOM || item.id == SLAVES_ROBE_TOP) && player.inBounds(49, 3600, 95, 3647)
                    && player.quests.getOrDefault(TOURIST_TRAP, 0) != -1) {
                throw new fastrsc.server.Unreachable("RemoveObjTrigger: Tourist_Trap_Mechanism is content's, which every jar ships and which takes this trigger");
            }
            world.events.add(new PluginEvent(player, "Default.onRemoveObj", () -> items.unequip(player, item, to, true, true)));
            return false;
        }
        if (trigger == Trigger.ATTACK_NPC) {
            Npc npc = (Npc) data[0];
            if (!attackBlocked(player, npc)) {
                // Default.onAttackNpc (Default.java:248-256).
                world.events.add(new PluginEvent(player, "Default.onAttackNpc", () -> combat.startCombat(player, npc)));
                return false;
            }
        }
        if (trigger == Trigger.ATTACK_PLAYER) {
            // No plugin but the default blocks AttackPlayerTrigger.
            Player victim = (Player) data[0];
            world.events.add(new PluginEvent(player, "Default.onAttackPlayer", () -> onAttackPlayer(player, victim)));
            return false;
        }
        if (trigger == Trigger.ESCAPE_NPC && !contains(ESCAPE_BLOCKED, ((Npc) data[0]).id)) {
            // Default.onEscapeNpc does nothing (Default.java:354-356).
            world.events.add(new PluginEvent(player, "Default.onEscapeNpc", () -> {}));
            return false;
        }
        if (trigger == Trigger.TIMED_EVENT) {
            // TimedEventTrigger: ABoneToPick blocks only with its event on (ABoneToPick.java:605-620).
            if (world.config.events().aBoneToPick()) {
                throw new fastrsc.server.Unreachable("TimedEventTrigger: ABoneToPick is content's, which every jar ships and which takes this trigger");
            }
            // Default.onTimedEvent does nothing (Default.java:414-416).
            world.events.add(new PluginEvent(player, "Default.onTimedEvent", () -> {}));
            return false;
        }
        if (trigger == Trigger.CAT_GROWTH) {
            // CatGrowthTrigger: KittenToCat blocks while a kitten is carried (KittenToCat.java:195-197).
            if (player.inventory.stream().anyMatch(i -> i.id == KITTEN)) {
                throw new fastrsc.server.Unreachable("CatGrowthTrigger: KittenToCat is content's, which every jar ships and which takes this trigger");
            }
            // Default.onCatGrowth does nothing (Default.java:118-120).
            world.events.add(new PluginEvent(player, "Default.onCatGrowth", () -> {}));
            return false;
        }
        if (trigger == Trigger.WINE_FERMENT) {
            // WineFermentTrigger: WineFermentation blocks while unfermented wine is carried (WineFermentation.java:33-36).
            if (player.inventory.stream().anyMatch(i -> i.id == UNFERMENTED_WINE)) {
                throw new fastrsc.server.Unreachable("WineFermentTrigger: WineFermentation is content's, which every jar ships and which takes this trigger");
            }
            // Default.onWineFerment does nothing (Default.java:128-130).
            world.events.add(new PluginEvent(player, "Default.onWineFerment", () -> {}));
            return false;
        }
        if (trigger == Trigger.PLAYER_RANGE_NPC && !contains(RANGE_BLOCKED, ((Npc) data[0]).id)) {
            // Default.onPlayerRangeNpc does nothing (Default.java:374-376).
            world.events.add(new PluginEvent(player, "Default.onPlayerRangeNpc", () -> {}));
            return false;
        }
        if (trigger == Trigger.PLAYER_RANGE_PLAYER) {
            // RangePlayer blocks only in PK mode (RangePlayer.java:12-14, AttackPlayer.java:11-28).
            if (world.config.retro().usesPkMode()) {
                throw new fastrsc.server.Unreachable("PlayerRangePlayerTrigger: RangePlayer's PK mode tests are content's, which every jar ships and which takes this trigger");
            }
            // Default.onPlayerRangePlayer does nothing (Default.java:364-366).
            world.events.add(new PluginEvent(player, "Default.onPlayerRangePlayer", () -> {}));
            return false;
        }
        if (trigger == Trigger.SPELL_NPC && !contains(SPELL_BLOCKED, ((Npc) data[0]).id) && !player.cache.containsKey("tutorial")) {
            // Default.onSpellNpc does nothing (Default.java:334-336).
            world.events.add(new PluginEvent(player, "Default.onSpellNpc", () -> {}));
            return false;
        }
        if (trigger == Trigger.TAKE_OBJ && !takeBlocked((GroundItem) data[0])) {
            GroundItem item = (GroundItem) data[0];
            // Default.onTakeObj (Default.java:212-215); the last tile clicked it clears is set only under player_blocking 2.
            world.events.add(new PluginEvent(player, "Default.onTakeObj", () -> items.groundItemTake(player, item)));
            return false;
        }
        if (trigger == Trigger.KILL_NPC && !killBlocked(player, (Npc) data[0])) {
            // Default.onKillNpc does nothing (Default.java:274-276).
            world.events.add(new PluginEvent(player, "Default.onKillNpc", () -> {}));
            return false;
        }
        if (trigger == Trigger.DROP_OBJ && !contains(DROP_BLOCKED, ((Item) data[1]).id)) {
            int index = (Integer) data[0];
            Item item = (Item) data[1];
            boolean fromInventory = (Boolean) data[2];
            // Default.onDropObj (Default.java:148-154): DropObject.batchDrop, whose later passes wait a tick each.
            world.events.add(new PluginEvent(player, "Default.onDropObj", () -> {
                if (!items.dropObject(player, index, item, fromInventory)) {
                    throw new fastrsc.server.Unreachable("a batched drop of several items (DropObject.java:97-101) is content's, which every jar ships and which takes this trigger");
                }
            }));
            return false;
        }
        if (trigger == Trigger.USE_OBJ && !contains(USE_OBJ_BLOCKED, ((Item) data[1]).id)) {
            // Default.onUseObj (Default.java:171-174).
            world.events.add(new PluginEvent(player, "Default.onUseObj", () -> fastrsc.server.combat.Combat.message(player,
                    "Nothing interesting happens")));
            return false;
        }
        if (trigger == Trigger.SPELL_INV) {
            int itemId = (Integer) data[1];
            // EnchantDragonstoneJewellery takes the fifth enchantment of a dragonstone ring or crown on a tab world (EnchantDragonstoneJewellery.java:15-17).
            if (world.config.custom().wantEquipmentTab() && (itemId == DRAGONSTONE_RING || itemId == DRAGONSTONE_CROWN)
                    && "ENCHANT_LVL5_AMULET".equals(data[2])) {
                return rest.handle(trigger, player, data);
            }
            // Default.onSpellInv does nothing (Default.java:314-316).
            world.events.add(new PluginEvent(player, "Default.onSpellInv", () -> {}));
            return false;
        }
        if (trigger == Trigger.SPELL_PLAYER) {
            // MagePlayer blocks only in PK mode (MagePlayer.java, AttackPlayer.java:11-28).
            if (world.config.retro().usesPkMode()) {
                return rest.handle(trigger, player, data);
            }
            // Default.onSpellPlayer does nothing (Default.java:324-326).
            world.events.add(new PluginEvent(player, "Default.onSpellPlayer", () -> {}));
            return false;
        }
        if (trigger == Trigger.SPELL_LOC) {
            // LegendsQuestDarkMetalGate takes its gate (LegendsQuestDarkMetalGate.java).
            if (((fastrsc.server.model.WorldObject) data[0]).id() == DARK_METAL_GATE) {
                return rest.handle(trigger, player, data);
            }
            // Default.onSpellLoc does nothing (Default.java:344-346).
            world.events.add(new PluginEvent(player, "Default.onSpellLoc", () -> {}));
            return false;
        }
        if (trigger == Trigger.USE_PLAYER && !contains(USE_PLAYER_BLOCKED, ((Item) data[1]).id)) {
            // Default.onUsePlayer (Default.java:192-194).
            world.events.add(new PluginEvent(player, "Default.onUsePlayer",
                    () -> player.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, "Nothing interesting happens"))));
            return false;
        }
        if (trigger == Trigger.OP_INV && ((Item) data[1]).id == SLEEPING_BAG) {
            // Sleeping is the one OpInvTrigger plugin that blocks the bag (Sleeping.java:47-50); what it runs is
            // core (Sleeping.java:39-45), so it stands in here until the registry takes OpInv.
            world.events.add(new PluginEvent(player, "Sleeping.onOpInv", () -> {
                world.sleep.enterSleep(player);
                world.sleep.startSleepEvent(player, false);
            }));
            return true;
        }
        return rest.handle(trigger, player, data);
    }

    /** The trigger's name as upstream spells it: {@code WEAR_OBJ} is {@code WearObj}. */
    static String name(Trigger t) {
        StringBuilder s = new StringBuilder();
        for (String part : t.name().split("_")) {
            s.append(part.charAt(0)).append(part.substring(1).toLowerCase());
        }
        return s.toString();
    }

    /** {@code Default.onAttackPlayer} (Default.java:223-240): Kolodion guards the Mage Arena's floor. */
    private void onAttackPlayer(Player player, Player victim) {
        if (victim.inBounds(220, 107, 224, 111)) {
            player.send(new fastrsc.server.protocol.Outbound.ServerMessage(0, 0, "Here kolodion protects all from your attack"));
            player.face(victim.x, victim.y);
            return;
        }
        if (world.config.retro().usesPkMode()) {
            throw new fastrsc.server.Unreachable("PK mode's bank and guard tests (AttackPlayer.attackPrevented) are content's, which every jar ships and which takes this trigger");
        }
        combat.startCombat(player, victim);
    }

    private static boolean takeBlocked(GroundItem item) {
        if (contains(TAKE_BLOCKED, item.id)) {
            return true;
        }
        for (int[] t : TAKE_BLOCKED_AT) {
            if (item.id == t[0] && item.x == t[1] && item.y == t[2]) {
                return true;
            }
        }
        return false;
    }

    /** CombatOdyssey blocks a kill of its current task's NPCs, a task the player's cache names (CombatOdyssey.java:320-326, :836-847). */
    private boolean killBlocked(Player p, Npc npc) {
        if (world.config.custom().wantCombatOdyssey() && p.cache.containsKey("combat_odyssey")) {
            return true;
        }
        return contains(KILL_BLOCKED, npc.id);
    }

    private static boolean contains(int[] a, int v) {
        for (int x : a) {
            if (x == v) {
                return true;
            }
        }
        return false;
    }

    /** CombatInstructor blocks for a player on the tutorial (CombatInstructor.java:122-132). */
    private static boolean attackBlocked(Player p, Npc npc) {
        if (p.cache.containsKey("tutorial")) {
            return true;
        }
        for (int id : ATTACK_BLOCKED) {
            if (npc.id == id) {
                return true;
            }
        }
        return false;
    }
}

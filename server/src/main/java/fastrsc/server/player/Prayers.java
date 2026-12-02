package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.defs.PrayerDef;

/**
 * The prayers: {@code PrayerHandler} (handlers/PrayerHandler.java) for 60 PRAYER_ACTIVATED and 254
 * PRAYER_DEACTIVATED, {@code Prayers.setPrayer} (model/entity/player/Prayers.java), and the drain
 * {@code PrayerDrainEvent} runs every tick (event/rsc/impl/PrayerDrainEvent.java).
 */
public final class Prayers {

    public static final int THICK_SKIN = 0;
    public static final int BURST_OF_STRENGTH = 1;
    public static final int CLARITY_OF_THOUGHT = 2;
    public static final int ROCK_SKIN = 3;
    public static final int SUPERHUMAN_STRENGTH = 4;
    public static final int IMPROVED_REFLEXES = 5;
    public static final int PROTECT_ITEMS = 8;
    public static final int STEEL_SKIN = 9;
    public static final int ULTIMATE_STRENGTH = 10;
    public static final int INCREDIBLE_REFLEXES = 11;
    public static final int PROTECT_FROM_MISSILES = 13;
    /** {@code Skill.PRAYER}. */
    private static final int PRAYER = 5;
    /** {@code IronmanMode.Ultimate}. */
    private static final int ULTIMATE_IRON_MAN = 2;

    private Prayers() {}

    /** {@code PrayerHandler.process} (PrayerHandler.java:73-115). */
    static void handle(GameWorld world, Player p, boolean activate, int prayerId) {
        if (prayerId < THICK_SKIN || prayerId > PROTECT_FROM_MISSILES) {
            return;
        }
        if (world.config.retro().lacksPrayers()) {
            Experience.message(p, "World does not feature prayers!");
            return;
        }
        if (p.duel.active && p.duel.options[fastrsc.server.model.player.Duel.NO_PRAYER]) {
            Experience.message(p, "Prayers cannot be used during this duel!");
            return;
        }
        if (prayerId == PROTECT_ITEMS && p.ironMan == ULTIMATE_IRON_MAN) {
            Experience.message(p, "Ultimate Ironmen cannot protect items.");
            return;
        }
        if (activate) {
            PrayerDef def = world.image.definitions().prayers().get(prayerId);
            if (p.maxLevel[PRAYER] < def.reqLevel()) {
                Experience.message(p, "Your prayer ability is not high enough to use this prayer");
                return;
            }
            if (p.level[PRAYER] <= 0) {
                Experience.message(p, "You have run out of prayer points. Return to a church to recharge");
                return;
            }
            activate(p, prayerId);
        } else {
            deactivate(p, prayerId, true);
        }
    }

    /** {@code activatePrayer} (PrayerHandler.java:16-65): the other two of its kind off, unsent, then it on and sent. */
    private static void activate(Player p, int id) {
        if (p.prayers[id]) {
            return;
        }
        switch (id) {
            case THICK_SKIN -> off(p, ROCK_SKIN, STEEL_SKIN);
            case BURST_OF_STRENGTH -> off(p, SUPERHUMAN_STRENGTH, ULTIMATE_STRENGTH);
            case CLARITY_OF_THOUGHT -> off(p, IMPROVED_REFLEXES, INCREDIBLE_REFLEXES);
            case ROCK_SKIN -> off(p, THICK_SKIN, STEEL_SKIN);
            case SUPERHUMAN_STRENGTH -> off(p, BURST_OF_STRENGTH, ULTIMATE_STRENGTH);
            case IMPROVED_REFLEXES -> off(p, CLARITY_OF_THOUGHT, INCREDIBLE_REFLEXES);
            case STEEL_SKIN -> off(p, THICK_SKIN, ROCK_SKIN);
            case ULTIMATE_STRENGTH -> off(p, BURST_OF_STRENGTH, SUPERHUMAN_STRENGTH);
            case INCREDIBLE_REFLEXES -> off(p, CLARITY_OF_THOUGHT, IMPROVED_REFLEXES);
            default -> {}
        }
        set(p, id, true, true);
    }

    private static void off(Player p, int a, int b) {
        deactivate(p, a, false);
        deactivate(p, b, false);
    }

    private static void deactivate(Player p, int id, boolean update) {
        if (!p.prayers[id]) {
            return;
        }
        set(p, id, false, update);
    }

    /** {@code Prayers.setPrayer}: the flag, then all fourteen sent when asked. */
    static void set(Player p, int id, boolean on, boolean update) {
        p.prayers[id] = on;
        if (update) {
            p.send(new Outbound.PrayersActive(p.prayers.clone()));
        }
    }

    /** {@code Prayers.resetPrayers}: every one off, then all sent. */
    static void reset(Player p) {
        java.util.Arrays.fill(p.prayers, false);
        p.send(new Outbound.PrayersActive(p.prayers.clone()));
    }

    /**
     * {@code PrayerDrainEvent.run} (PrayerDrainEvent.java:23-60), every tick from the one a prayer is put on: the active
     * prayers' drain rates added to the count, and a point lost for each time it passes 300 + 10 times the prayer bonus,
     * the rest kept. At none left every prayer goes off before the level drops to 0, and the count starts again.
     *
     * <p>Jagex's drain, a deliberate deviation (design §2, U200). Upstream takes {@code ceil(rate * 120 / (300 * (1 +
     * (bonus - 1) / 32)))} 120ths a tick (:41), and every level set, its own drops among them, starts the 120ths again at
     * the new level (Skills.java:118-121): a point every {@code ceil(120 / that)} ticks, 5 at rate 60 and bonus 1 where
     * Jagex's take 5.17, 2 at rate 190 where Jagex's take 1.63. Jagex's count is carried across prayers put off and on,
     * other prayers added, the bonus changing, potions, altars and deaths; only the login and running out start it at 0.
     */
    static void drain(GameWorld world, Player p) {
        int totalDrainRate = 0;
        for (int i = THICK_SKIN; i <= PROTECT_FROM_MISSILES; i++) {
            if (p.prayers[i]) {
                totalDrainRate += world.image.definitions().prayers().get(i).drainRate();
            }
        }
        if (totalDrainRate == 0) {
            return;
        }
        int point = 300 + 10 * prayerPoints(world, p);
        p.prayerDrain += totalDrainRate;
        int lost = 0;
        while (p.prayerDrain > point) {
            p.prayerDrain -= point;
            lost++;
        }
        if (lost == 0) {
            return;
        }
        int level = p.level[PRAYER] - lost;
        if (level > 0) {
            Experience.setLevel(world, p, PRAYER, level);
        } else {
            p.prayerDrain = 0;
            reset(p);
            Experience.message(p, "You have run out of prayer points. Return to a church to recharge");
            Experience.setLevel(world, p, PRAYER, 0);
        }
    }

    /** {@code Player.getPrayerPoints}: the worn prayer bonus, at least 1 (Player.java:1646-1649, Equipment.java:773-877). */
    private static int prayerPoints(GameWorld world, Player p) {
        int prayer = 1;
        if (world.config.custom().wantEquipmentTab()) {
            for (Item i : p.equipment) {
                if (i != null) {
                    prayer += world.image.definitions().item(i.id).prayerBonus();
                }
            }
        } else {
            for (Item i : p.inventory) {
                if (i.wielded) {
                    prayer += world.image.definitions().item(i.id).prayerBonus();
                }
            }
        }
        return Math.max(prayer, 1);
    }
}

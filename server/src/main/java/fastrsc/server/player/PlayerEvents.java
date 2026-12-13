package fastrsc.server.player;

import fastrsc.server.event.GameEvent;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;

/**
 * The events a player carries while online, and the timeouts its update checks. {@code setLoggedIn}
 * starts the prayer drain and the stat restoration as the login is answered, before the join (reference
 * Player.java:2077-2092, LoginRequest.java:139-140), so they run from the join tick on; the logout save's
 * success stops them all (reference PlayerSaveRequest.java:63-65).
 */
public final class PlayerEvents {

    /**
     * The activity time-out: a player with no packet read for this long is asked to leave once any fight ends
     * (GameStateUpdater.java:116-118).
     */
    public static final long CLIENT_TIMEOUT_MS = 30_000;
    /**
     * The authentic confs' {@code game_tick} and {@code idle_timer} (preservation.conf:15, :19), and Jagex's movement
     * counts at them.
     */
    private static final int JAGEX_TICK = 640;
    private static final int JAGEX_IDLE_LIMIT = 300000;
    private static final int JAGEX_WARNING_TICKS = 500;
    private static final int JAGEX_TIME_OUT_TICKS = 600;
    /** On every other world, the time-out a minute after the warning (GameStateUpdater.java:121). */
    private static final int TIME_OUT_AFTER_WARNING_MS = 60000;

    private PlayerEvents() {}

    /**
     * A world's movement timer as its players meet it: whether a fight's ticks count towards the time-out, and the ticks
     * from the warning to the time-out of a player who does not move.
     */
    public record IdleTimer(boolean countsFights, int timeOutTicks) {}

    /** The movement timer of a world at {@code gameTick} ms a tick and an {@code idle_timer} of {@code idleLimit} ms. */
    public static IdleTimer idleTimer(int gameTick, int idleLimit) {
        if (jagexCount(gameTick, idleLimit)) {
            return new IdleTimer(false, JAGEX_TIME_OUT_TICKS - JAGEX_WARNING_TICKS);
        }
        // Game time moves a tick at a time, so each limit is met on the first tick at or past it.
        int warned = (idleLimit + gameTick - 1) / gameTick;
        return new IdleTimer(true, (idleLimit + TIME_OUT_AFTER_WARNING_MS + gameTick - 1) / gameTick - warned);
    }

    private static boolean jagexCount(int gameTick, int idleLimit) {
        return gameTick == JAGEX_TICK && idleLimit == JAGEX_IDLE_LIMIT;
    }

    /** {@code Player.setLoggedIn(true)}. */
    public static void loggedIn(GameWorld world, Player p, SkillTable skills, fastrsc.server.combat.Poison poison) {
        p.currentLogin = world.gameTime();
        if (p.cache.containsKey("poisoned")) {
            poison.start(p);
            fastrsc.server.combat.Poison.setPower(p, CacheRead.getInt(p, "poisoned"));
        }
        if (!world.config.retro().lacksPrayers()) {
            p.prayerDrain = 0;
            world.events.add(new PrayerDrain(world, p));
        }
        p.statRestore = new PlayerStatRestore(world, p, skills);
        world.events.add(p.statRestore);
    }

    /** The reads of {@link #loggedIn} that throw on what the character holds, made before its login is answered. */
    public static void validateLogin(Player p) {
        if (p.cache.containsKey("poisoned")) {
            var _ = CacheRead.getInt(p, "poisoned");
        }
    }

    /** The reads of {@link #registered} that throw on what the character holds, made before its admission publishes it. */
    public static void validate(Player p) {
        if (p.cache.containsKey("skull_remaining")) {
            var _ = CacheRead.getLong(p, "skull_remaining");
        }
        if (p.cache.containsKey("charge_remaining")) {
            var _ = CacheRead.getLong(p, "charge_remaining");
        }
    }

    /**
     * What {@code World.registerPlayer} starts, before {@code sendLogin}'s packets (ActionSender.java:2066-2068):
     * a skull or charge carried over, for the time its key saved (World.java:686-694).
     */
    public static void registered(GameWorld world, Player p) {
        if (p.cache.containsKey("skull_remaining")) {
            long l = CacheRead.getLong(p, "skull_remaining");
            if (l > 0) {
                Skulls.addSkull(world, p, l);
            }
        }
        if (p.cache.containsKey("charge_remaining")) {
            long l = CacheRead.getLong(p, "charge_remaining");
            if (l > 0) {
                Magic.addCharge(world, p, l);
            }
        }
    }

    /**
     * What the join's "Login Player" event starts after {@code sendLogin}: the desert heat for a player
     * without elevated privileges where broken mechanics are fixed (LoginRequest.java:148, Player.java:4274-4281).
     */
    public static void joined(GameWorld world, Player p, fastrsc.server.combat.Combat combat, Items items) {
        if (world.config.game().wantFixedBrokenMechanics() && !p.hasElevatedPrivileges()) {
            world.events.add(new DesertHeat(world, p, combat, items));
        }
    }

    /**
     * {@code DesertHeatEvent} (event/rsc/impl/DesertHeatEvent.java), every tick of the player's own. In the
     * desert a counter from the worn gear's delay counts down, the water carried evaporating as it starts;
     * at zero the heat takes a mouthful from a water skin, or U[1, 10] hits. Out of it, the counter and the
     * thirst line are forgotten. The counter the cache may carry is taken out of it; the save never puts one
     * back, as it looks for the event under an attribute nothing sets (PlayerService.java:436-440).
     */
    private static final class DesertHeat extends GameEvent {

        /** {@code ItemId}: the water skins from full to empty, the water containers and the desert clothes. */
        private static final int[] WATER_SKINS = {1016, 1082, 1083, 1084, 1085};
        private static final int JUG_OF_WATER = 141;
        private static final int JUG = 140;
        private static final int BOWL_OF_WATER = 342;
        private static final int BOWL = 341;
        private static final int BUCKET_OF_WATER = 50;
        private static final int BUCKET = 21;
        private static final int DESERT_SHIRT = 1020;
        private static final int DESERT_ROBE = 1019;
        private static final int DESERT_BOOTS = 990;
        /** {@code Equipment.EquipmentSlot}. */
        private static final int LARGE_HELMET = 0;
        private static final int PLATE_BODY = 1;
        private static final int PLATE_LEGS = 2;
        private static final int MEDIUM_HELMET = 5;
        private static final int CHAIN_BODY = 6;
        private static final int SKIRT = 7;
        private static final int GLOVES = 8;
        private static final int BOOTS = 9;

        private final GameWorld world;
        private final fastrsc.server.combat.Combat combat;
        private final Items items;
        private boolean messaged;
        private int counter = Integer.MIN_VALUE;

        DesertHeat(GameWorld world, Player owner, fastrsc.server.combat.Combat combat, Items items) {
            super(owner, "DesertHeatEvent", Dedup.ONE_PER_MOB, 0);
            this.world = world;
            this.combat = combat;
            this.items = items;
            if (owner.cache.containsKey("desert_heat_counter")) {
                counter = (int) CacheRead.getLong(owner, "desert_heat_counter");
                owner.cache.remove("desert_heat_counter");
            }
        }

        /** {@code doDesertHeat} (DesertHeatEvent.java:35-52). */
        @Override
        protected void run() {
            Player p = player();
            if (inDesert(p)) {
                if (counter == Integer.MIN_VALUE) {
                    counter = heatDelay(p);
                    evaporate(p);
                }
                counter--;
                if (counter <= 0) {
                    heatStroke(p);
                    counter = heatDelay(p);
                }
            } else if (counter != Integer.MIN_VALUE) {
                counter = Integer.MIN_VALUE;
                messaged = false;
            }
        }

        /** {@code inDesert} (DesertHeatEvent.java:54-82): the desert's box, less the pass, the dunes and the camps. */
        private static boolean inDesert(Player p) {
            if (!p.inBounds(48, 721, 189, 815)) {
                return false;
            }
            if (p.inBounds(59, 721, 67, 732)) {
                return false;
            } else if (p.y <= 722 && p.x <= 82) {
                return false;
            } else if (p.inBounds(80, 799, 91, 812)) {
                return false;
            } else {
                return !(p.x >= 160 && p.y >= 784);
            }
        }

        /**
         * {@code calculateHeatDelay} (DesertHeatEvent.java:84-130): 140 ticks, more for the desert clothes, less
         * for any other armour on the chest, legs, feet, hands and head.
         */
        private int heatDelay(Player p) {
            int delay = 140;
            fastrsc.server.model.player.Item item = worn(p, PLATE_BODY, CHAIN_BODY);
            if (item != null) {
                if (item.id == DESERT_SHIRT) {
                    delay += 20;
                } else if (armour(item)) {
                    delay -= 40;
                }
            }
            item = worn(p, PLATE_LEGS, SKIRT);
            if (item != null) {
                if (item.id == DESERT_ROBE) {
                    delay += 20;
                } else if (armour(item)) {
                    delay -= 30;
                }
            }
            item = worn(p, BOOTS, BOOTS);
            if (item != null) {
                if (item.id == DESERT_BOOTS) {
                    delay += 10;
                } else if (armour(item)) {
                    delay -= 10;
                }
            }
            item = worn(p, GLOVES, GLOVES);
            if (item != null && armour(item)) {
                delay -= 10;
            }
            item = worn(p, LARGE_HELMET, MEDIUM_HELMET);
            if (item != null && armour(item)) {
                delay -= 10;
            }
            return delay;
        }

        private boolean armour(fastrsc.server.model.player.Item item) {
            return items.def(item.id).armourBonus() > 0;
        }

        /**
         * {@code Player.getEquippedChest} and the rest (Player.java:4283-4392): on a tab world the first slot, else
         * the second; without the tab, the first wielded wearable item worn in either.
         */
        private fastrsc.server.model.player.Item worn(Player p, int first, int second) {
            if (world.config.custom().wantEquipmentTab()) {
                return p.equipment[first] != null ? p.equipment[first] : p.equipment[second];
            }
            for (fastrsc.server.model.player.Item i : p.inventory) {
                if (i.wielded) {
                    var def = items.def(i.id);
                    if (def.isWearable() && (def.wornItemIndex() == first || def.wornItemIndex() == second)) {
                        return i;
                    }
                }
            }
            return null;
        }

        /** {@code doHeatStroke} (DesertHeatEvent.java:133-159): a water skin drunk a mouthful, or thirst. */
        private void heatStroke(Player p) {
            boolean drank = false;
            for (int i = WATER_SKINS.length - 2; i >= 0; i--) {
                if (items.carriedRemove(p, WATER_SKINS[i], 1, false, true)) {
                    var _ = items.inventoryAdd(p, WATER_SKINS[i + 1], 1, false, true);
                    drank = true;
                    break;
                }
            }
            if (!drank) {
                if (!messaged) {
                    Items.message(p, "You start dying of thirst while you're in the desert.");
                    messaged = true;
                }
                int damage = world.streams.stream("desert-heat", p.usernameHash).nextInt(10);
                combat.damage(p, damage + 1);
                return;
            }
            messaged = false;
        }

        /** {@code doEvaporate} (DesertHeatEvent.java:161-199): every jug, bowl and bucket of water emptied. */
        private void evaporate(Player p) {
            int jugs = empty(p, JUG_OF_WATER, JUG);
            int bowls = empty(p, BOWL_OF_WATER, BOWL);
            int buckets = empty(p, BUCKET_OF_WATER, BUCKET);
            if (jugs > 1) {
                Items.message(p, "The water in your jugs evaporates in the desert heat.");
            } else if (jugs > 0) {
                Items.message(p, "The water in your jug evaporates in the desert heat.");
            }
            if (bowls > 1) {
                Items.message(p, "The water in your bowls evaporates in the desert heat.");
            } else if (bowls > 0) {
                Items.message(p, "The water in your bowl evaporates in the desert heat.");
            }
            if (buckets > 1) {
                Items.message(p, "The water in your buckets evaporates in the desert heat.");
            } else if (buckets > 0) {
                Items.message(p, "The water in your bucket evaporates in the desert heat.");
            }
            if (jugs > 0 || bowls > 0 || buckets > 0) {
                items.entry().sendInventory(p);
            }
        }

        private int empty(Player p, int full, int emptied) {
            int n = 0;
            while (items.carriedRemove(p, full, 1, false, false)) {
                n++;
                var _ = items.inventoryAdd(p, emptied, 1, false, false);
            }
            return n;
        }
    }

    /** {@code PrayerDrainEvent} (event/rsc/impl/PrayerDrainEvent.java), every tick of the player's own. */
    private static final class PrayerDrain extends GameEvent {

        private final GameWorld world;

        PrayerDrain(GameWorld world, Player owner) {
            super(owner, "PrayerDrainEvent", Dedup.ALLOW_MULTIPLE, 1);
            this.world = world;
        }

        @Override
        protected void run() {
            Player p = player();
            if (p.removed) {
                stop();
                return;
            }
            Prayers.drain(world, p);
        }
    }

    /**
     * {@code GameStateUpdater.updateTimeouts} (reference GameStateUpdater.java:101-139), at the end of the
     * player's update: the autosave, custom quests' timed event, the client-activity timeout, the idle
     * warning and the movement time-out, all on game time.
     */
    public static void updateTimeouts(GameWorld world, Player p, java.util.function.Consumer<Player> save, fastrsc.server.action.Triggers triggers) {
        if (p.removed) {
            return;
        }
        long now = world.gameTime();
        var game = world.config.game();
        if (now - p.lastSaveTime >= game.autoSave() && p.loggedIn) {
            Walking.incrementActivity(world, p, 5, triggers);
            save.accept(p);
            p.lastSaveTime = now;
        }
        if (world.config.custom().wantCustomQuests() && now - p.lastTimedEvent >= world.config.custom().timedEventInterval()
                && p.loggedIn) {
            // The view updates go on around it with the epoch standing: a trigger runs its plugins' blocks and queues their
            // events, which run in a later tick's events phase, and neither changes what a viewer is shown.
            triggers.handle(fastrsc.server.action.Triggers.Trigger.TIMED_EVENT, p);
            p.lastTimedEvent = now;
        }
        if (now - p.lastClientActivity >= CLIENT_TIMEOUT_MS) {
            p.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, fastrsc.server.persist.LoginHistory.End.CLIENT_TIMEOUT, null);
        }
        int timeoutLimit = game.idleTimer();
        // On a world at Jagex's tick and limit (640 ms, 5 minutes) the movement timer is Jagex's, a
        // deliberate deviation (design §2, U202): a count of ticks out of combat since the last move, the warning at 500
        // and the time-out at 600. Every other world compares game time since the last move, fights and all, with the
        // limit and a minute more.
        if (p.lastMoved != p.stillSince) {
            p.stillSince = p.lastMoved;
            p.stillTicks = 0;
        } else if (!p.inCombat()) {
            p.stillTicks++;
        }
        boolean counted = jagexCount(world.gameTick, timeoutLimit);
        if (p.warnedToMove) {
            // The movement time-out: forced, so it does not wait out a fight; only a duel's fight keeps it off
            // (GameStateUpdater.java:121-127).
            boolean timedOut = counted ? p.stillTicks >= JAGEX_TIME_OUT_TICKS : now - p.lastMoved >= timeoutLimit + TIME_OUT_AFTER_WARNING_MS;
            if (timedOut && p.loggedIn && !p.hasElevatedPrivileges() && !(p.inCombat() && p.duel.active)) {
                p.unregister(Player.Force.FORCED, fastrsc.server.persist.LoginHistory.End.IDLE, null);
            } else if (p.hasMoved) {
                p.warnedToMove = false;
            }
        } else if (timeoutLimit > 0 && !p.isMod()
                && (counted ? p.stillTicks >= JAGEX_WARNING_TICKS : now - p.lastMoved >= timeoutLimit)) {
            Items.message(p, "@cya@You have been standing here for " + (timeoutLimit / 60000) + " mins! Please move to a new area");
            p.warnedToMove = true;
        }
    }
}

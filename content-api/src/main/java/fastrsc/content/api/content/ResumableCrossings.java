package fastrsc.content.api.content;

import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.runtime.Script;
import java.util.Set;

/**
 * The crossings a shutdown's forced logout can save a player part-way through (World.java:451, UnregisterRequest.java:44),
 * on a tile with no step off and nothing in reach a click can carry: each records in the player's cache, before each of
 * its waits, which crossing it is and the step after the wait, and clears it as it ends. The record is saved with the rest
 * of the cache; at the next login the same crossing runs on from that step, the branch its roll chose included, with no
 * check or roll again. Nothing is inferred from the tile: a player without the record is never moved.
 * A deliberate deviation (design §2, D-resumable-crossings).
 *
 * <p>The record is {@code <crossing>:<step>}, and {@code <crossing>:<step>:<x>,<y>} for a crossing whose later steps act
 * on the scenery it started from, the place one of the tiles that scenery stands on.
 */
public final class ResumableCrossings {

    private ResumableCrossings() {}

    /** The player-cache key that holds the record. */
    public static final String KEY = fastrsc.server.model.player.PlayerCache.RESUMABLE_CROSSING;

    private static final Set<Point> NO_PLACES = Set.of();

    /**
     * Every crossing that can be resumed: its record's name, the last step it can resume at, and the places its record may
     * hold, none for a crossing whose record holds no place. Each crossing's first step is 0, the one its plugin runs as the
     * crossing starts.
     */
    public enum Crossing {
        /** The King Black Dragon's lava stones toward the dungeon, past the roll (AgilityShortcuts.java:689-700). */
        LAVA_TO_DUNGEON("lava_to_dungeon", 4, NO_PLACES),
        /** The lava stones toward the King Black Dragon, past the roll (AgilityShortcuts.java:726-738). */
        LAVA_TO_KING_BLACK_DRAGON("lava_to_kbd", 4, NO_PLACES),
        /** The Wilderness course's ledge, past the roll (WildernessAgilityCourse.java:149-162). */
        WILDERNESS_LEDGE("wilderness_ledge", 5, NO_PLACES),
        /** The Grand Tree pilot's flight to Karamja from its take-off (GnomeGlider.java:88-91). */
        GLIDER_TO_KARAMJA("glider_to_karamja", 1, NO_PLACES),
        /** To Varrock (GnomeGlider.java:102-105). */
        GLIDER_TO_VARROCK("glider_to_varrock", 1, NO_PLACES),
        /** To Al Kharid (GnomeGlider.java:116-119). */
        GLIDER_TO_AL_KHARID("glider_to_al_kharid", 1, NO_PLACES),
        /** To White Wolf Mountain (GnomeGlider.java:130-133). */
        GLIDER_TO_WHITE_WOLF_MOUNTAIN("glider_to_white_wolf_mountain", 1, NO_PLACES),
        /** The Grand Tree quest's flight that crashes in south Karamja, its pilot's lines and the jogre (GnomeGlider.java:158-178). */
        GLIDER_CRASH_IN_KARAMJA("glider_crash_in_karamja", 9, NO_PLACES),
        /** A Karamja, Al Kharid or White Wolf Mountain pilot's flight back to the Gnome Stronghold (GnomeGlider.java:57-59). */
        GLIDER_TO_STRONGHOLD("glider_to_stronghold", 1, NO_PLACES),
        /** The raft made of the smashed table, past the waterfall (ShiloVillageObjects.java:469-527). */
        SHILO_RAFT("shilo_raft", 12, NO_PLACES),
        /** The fissure without the rope, down to its floor (ShiloVillageUtils.java:37-55, :66-69). */
        SHILO_FISSURE_FALL("shilo_fissure_fall", 7, NO_PLACES),
        /** The Bervirius tomb's handholds when their roll fails, back to the tomb's floor (ShiloVillageObjects.java:229-239). */
        BERVIRIUS_HANDHOLDS_FALL("bervirius_handholds_fall", 3, NO_PLACES),
        /** The Shilo Village bridge fence's jump when its roll fails, through the river (AgilityShortcuts.java:122-139). */
        SHILO_BRIDGE_FALL("shilo_bridge_fall", 7, NO_PLACES),
        /**
         * Underground Pass's trap grill, into the pit and out (UndergroundPassPuzzle.java:59-76): its place the grill's, one
         * of the 17 trap grills, {@code 782}, of SceneryLocs.json.
         */
        UNDERGROUND_PASS_GRILL_TRAP("underground_pass_grill_trap", 4, Set.of(
                Point.location(680, 3445), Point.location(680, 3449), Point.location(680, 3451), Point.location(680, 3453),
                Point.location(682, 3445), Point.location(682, 3451), Point.location(682, 3453), Point.location(684, 3445),
                Point.location(684, 3447), Point.location(684, 3451), Point.location(684, 3453), Point.location(686, 3445),
                Point.location(686, 3447), Point.location(688, 3445), Point.location(688, 3447), Point.location(688, 3449),
                Point.location(688, 3451))),
        /** Underground Pass's south-west passage, which swings down (UndergroundPassOrbs.java:112-127). */
        UNDERGROUND_PASS_SWINGING_PASSAGE("underground_pass_swinging_passage", 3, NO_PLACES);

        private final String name;
        private final int lastStep;
        private final Set<Point> places;

        Crossing(String name, int lastStep, Set<Point> places) {
            this.name = name;
            this.lastStep = lastStep;
            this.places = places;
        }

        /** Its name in the record. */
        public String recordName() {
            return name;
        }

        /** The last step it can be resumed at. */
        public int lastStep() {
            return lastStep;
        }

        /** Whether its record holds a place. */
        public boolean holdsPlace() {
            return !places.isEmpty();
        }

        /** The places its record may hold. */
        public Set<Point> places() {
            return places;
        }

        static Crossing named(String name) {
            for (Crossing c : values()) {
                if (c.name.equals(name)) {
                    return c;
                }
            }
            return null;
        }
    }

    /** A plugin that runs crossings of its own from a step: the registry starts it at a login whose record names one. */
    public interface Resumer {
        /** The crossings it runs. */
        Crossing[] crossings();

        /** {@code crossing} run on from {@code step} in {@code script}; {@code place} the record's, null for none. */
        void resume(Script script, Player player, Crossing crossing, int step, Point place);
    }

    /** A record read back: its crossing, its step, and its place or null. */
    public record Saved(Crossing crossing, int step, Point place) {}

    /** A save from now on resumes {@code crossing} at {@code step}. */
    public static void reached(Player player, Crossing crossing, int step) {
        if (crossing.holdsPlace()) {
            throw new IllegalArgumentException(crossing.name + " holds a place");
        }
        player.getCache().store(KEY, crossing.name + ":" + step);
    }

    /**
     * A save from now on resumes {@code crossing} at {@code step} with {@code place}; one at a place its record may not hold,
     * a scenery the world placed elsewhere, resumes nothing.
     */
    public static void reached(Player player, Crossing crossing, int step, Point place) {
        if (!crossing.holdsPlace()) {
            throw new IllegalArgumentException(crossing.name + " holds no place");
        }
        if (!crossing.places.contains(place)) {
            crossed(player);
            return;
        }
        player.getCache().store(KEY, crossing.name + ":" + step + ":" + place.getX() + "," + place.getY());
    }

    /** The crossing is over: nothing to resume. */
    public static void crossed(Player player) {
        player.getCache().remove(KEY);
    }

    /**
     * The record {@code value} names: null for one malformed, of no crossing, at a step its crossing cannot resume at, or
     * with a place its crossing does not hold, or without one it does.
     */
    public static Saved parse(Object value) {
        if (!(value instanceof String s)) {
            return null;
        }
        String[] parts = s.split(":", -1);
        if (parts.length < 2 || parts.length > 3) {
            return null;
        }
        Crossing c = Crossing.named(parts[0]);
        if (c == null || c.holdsPlace() != (parts.length == 3)) {
            return null;
        }
        int step;
        Point place = null;
        try {
            step = Integer.parseInt(parts[1]);
            if (parts.length == 3) {
                String[] xy = parts[2].split(",", -1);
                if (xy.length != 2) {
                    return null;
                }
                int x = Integer.parseInt(xy[0]);
                int y = Integer.parseInt(xy[1]);
                place = c.places.stream().filter(p -> p.getX() == x && p.getY() == y).findFirst().orElse(null);
                if (place == null) {
                    return null;
                }
            }
        } catch (NumberFormatException e) {
            return null;
        }
        if (step < 1 || step > c.lastStep) {
            return null;
        }
        return new Saved(c, step, place);
    }
}

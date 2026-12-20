package openrsc.nav.engine;

import java.util.List;
import openrsc.bot.api.Nullable;
import openrsc.gamedata.geometry.Area;
import openrsc.gamedata.geometry.Point;
import openrsc.gamedata.geometry.Rect;

/**
 * The search an {@link Engine}'s plans price their legs with: from a tile to each bank, from each bank to a goal, and
 * from a tile straight to a goal, each under {@link Terms}. Per-bank answers are index-aligned with
 * {@link Engine#bankTiles}.
 *
 * <p>A leg's weight is what legs are chosen by: its time plus the danger charge and each hop's cost. Weights and
 * times are deci-ticks; an unreachable leg has both {@code Long.MAX_VALUE}. Of two legs of equal weight the quicker
 * is the lighter.
 *
 * <p>An implementation is safe for concurrent use.
 */
public interface LegSearch {

    /** Makes an engine's search once the engine is built, its banks and transports there to read. */
    @FunctionalInterface
    interface Factory {
        LegSearch create(Engine engine);
    }

    /**
     * Who a leg is priced for: the transports, in registry order, they may take, what each costs them, and their
     * danger class. Its arrays are the ones it was made with: never write them.
     */
    interface Terms {
        boolean[] canUse();

        int[] costs();

        Engine.DangerClass dangerClass();
    }

    /**
     * A leg priced, its weight and time, which legs are chosen by; its {@link #steps} carry what the leg is quoted
     * at.
     */
    interface Priced {
        long weight();

        long time();
    }

    /**
     * One step of a leg, in travel order: the tile it reaches, and how. A hop names its transport, in registry order,
     * with the tile it is taken from and the tile it lands on, which can lie a tile or two off {@code at}. A seam
     * crossing names the span the walk may cross by. Any other link is a waypoint of the search's own, no step of a
     * route.
     *
     * @param transport the hop's transport, or {@link #NONE}
     * @param entry the hop's entry tile; null for no hop
     * @param landing the hop's landing tile; null for no hop
     * @param span the seam crossing's span; null for no crossing
     */
    record Link(
            Point at,
            int transport,
            @Nullable Point entry,
            @Nullable Point landing,
            @Nullable Rect span) {
        public static final int NONE = -1;

        /** A waypoint at {@code at}: neither a hop nor a crossing. */
        public static Link waypoint(Point at) {
            return new Link(at, NONE, null, null, null);
        }

        public boolean hop() {
            return transport >= 0;
        }
    }

    /**
     * The terms of {@code canUse} at {@code costs} under {@code danger}, which keeps all three. {@code from}, when not
     * null, is terms of the same danger these differ from in a few transports, which an implementation may start from.
     */
    Terms terms(boolean[] canUse, int[] costs, Engine.DangerClass danger, @Nullable Terms from);

    /**
     * The tile of {@code area} a route from {@code from} enters it by: {@code from} itself inside it, else the one
     * cheapest to reach. Null when {@code area} has no tile to stand on.
     */
    @Nullable
    Point entryTile(Point from, Area area, Terms terms);

    /** From {@code from} to each bank. */
    Priced[] fromTile(Point from, Terms terms);

    /** From each bank to {@code goal}. */
    Priced[] toGoal(Point goal, Terms terms);

    /** From {@code from} straight to {@code goal}; null when nothing reaches it. */
    @Nullable
    Priced direct(Point from, Point goal, Terms terms);

    /**
     * A leg's links and its own weight and time, read off its route: what a plan quotes once it has chosen the leg.
     * The first link is a waypoint at or near the start, or a hop taken from the start tile itself. A leg to a bank
     * ends on the bank's tile, and a leg from a bank starts on it. A local walk has none.
     */
    record Steps(List<Link> links, long weight, long time) {}

    /** The steps of {@code leg}, which this search priced and which is reachable. */
    Steps steps(Priced leg);

    /**
     * The time to report for {@code direct}, a leg {@link #direct} priced, once a plan has chosen it, its steps
     * quoted at {@code quoted}: that, unless an implementation walks it otherwise.
     */
    default long reportedTime(Priced direct, long quoted) {
        return quoted;
    }
}

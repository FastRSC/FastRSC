package openrsc.nav.walkfile;

import java.util.List;
import java.util.function.BooleanSupplier;
import openrsc.bot.api.Nullable;
import openrsc.gamedata.geometry.Area;
import openrsc.gamedata.geometry.Dest;
import openrsc.nav.PlanRequest;
import openrsc.nav.Planner;

/**
 * Which questions a planner over a {@link WalkFile} leaves to the Java planner, read off the question alone, and why. The
 * file holds base costs only and arrivals as rectangles, so such a planner takes no destination but an {@link Area} or a
 * {@link Dest.AnyOf} of them, and no policy that prices a transport or a bank stop
 * ({@link openrsc.nav.engine.Engine#priced}); it takes a plan to a loadout. Each method answers the first reason that
 * applies, in the order it lists them, or null for a question such a planner may take.
 */
public final class WalkerScope {

    /** Why a question is the Java planner's. */
    public enum Reason {
        PRICED,
        TARGETABLE
    }

    private WalkerScope() {}

    /** Why {@link Planner#plan} of {@code request} is left: its destination, then {@code priced}. */
    public static @Nullable Reason plan(PlanRequest request, BooleanSupplier priced) {
        if (!searched(request.dest())) {
            return Reason.TARGETABLE;
        }
        return priced.getAsBoolean() ? Reason.PRICED : null;
    }

    /** Why every destination of an estimate is left, under a policy that is {@code priced} or not. */
    public static @Nullable Reason estimates(boolean priced) {
        return priced ? Reason.PRICED : null;
    }

    /** Why the estimate of {@code dest} is left, under a policy {@link #estimates} keeps. */
    public static @Nullable Reason estimate(Dest dest) {
        return searched(dest) ? null : Reason.TARGETABLE;
    }

    /** Why {@link Planner#nearest} is left: {@code priced}, then a live goal. */
    public static @Nullable Reason nearest(List<? extends Dest> live, BooleanSupplier priced) {
        if (priced.getAsBoolean()) {
            return Reason.PRICED;
        }
        for (Dest d : live) {
            if (!searched(d)) {
                return Reason.TARGETABLE;
            }
        }
        return null;
    }

    /** Whether such a planner searches into {@code dest}: an {@link Area}, or a {@link Dest.AnyOf} of them. */
    public static boolean searched(Dest dest) {
        return dest instanceof Area || dest instanceof Dest.AnyOf;
    }
}

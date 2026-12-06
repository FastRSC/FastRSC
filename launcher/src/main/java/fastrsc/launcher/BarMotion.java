package fastrsc.launcher;

/**
 * What a slim progress bar ({@link Bar}: the splash's, the window's install bar) draws, apart from drawing it.
 *
 * <p>A measured task (an install: its downloads, checks and unpacking) moves the bar from empty to full. The fill drawn
 * follows the fraction reported through two smoothing stages of {@link #SMOOTHING_MS} each, so a download that arrives
 * in bursts moves it at an even pace; within a task it never goes back, and it ends on the fraction reported.
 *
 * <p>An unmeasured wait (the release read, the website read) leaves the bar as it is. Only once the wait has lasted
 * {@link #MOVING_AFTER_MS}, and the fill has caught up, does a part pass along the track, each pass entering at the left
 * and leaving at the right; a task begun meanwhile shows its fill once the pass under way has left. Consecutive waits are
 * one wait.
 *
 * <p>Times are the wall clock's milliseconds, so a launcher handed over to goes on with its predecessor's wait, and its
 * passes in step with the predecessor's.
 */
final class BarMotion {

    static final long MOVING_AFTER_MS = 400;
    static final double SMOOTHING_MS = 160;
    /** One pass of the moving part across the track. */
    static final long PASS_MS = 1400;
    static final long NONE = Long.MIN_VALUE;
    private static final double SETTLED = 0.0005;

    private double target;
    private double eased;
    private double drawn;
    private boolean measuring;
    private boolean shown;
    private boolean hiding;
    private long waitingSince;
    private long movingSince = NONE;
    private long holdUntil = NONE;
    private long settledAt;
    private long stepped;

    /** A bar shown at {@code fill} (0 to 1) at {@code now}, settled there, waiting since {@code waitingSince}. */
    BarMotion(double fill, long waitingSince, long now) {
        target = eased = drawn = clamp(fill);
        this.waitingSince = Math.min(waitingSince, now);
        settledAt = this.waitingSince;
        stepped = now;
        shown = true;
    }

    /** A bar drawn not at all until a task or a wait. */
    static BarMotion hidden(long now) {
        BarMotion m = new BarMotion(0, now, now);
        m.waitingSince = NONE;
        m.shown = false;
        return m;
    }

    /** A measured task begun at {@code now}: the bar shown, empty, once a pass under way has left. */
    synchronized void task(long now) {
        step(now);
        if (moving(now)) {
            long passes = (now - movingSince + PASS_MS - 1) / PASS_MS;
            holdUntil = movingSince + passes * PASS_MS;
        } else {
            movingSince = NONE;
            holdUntil = NONE;
        }
        measuring = true;
        shown = true;
        hiding = false;
        waitingSince = NONE;
        target = eased = drawn = 0;
        settledAt = now;
    }

    /** The task's {@code fraction} done (0 to 1); less than reported before is ignored. */
    synchronized void measured(double fraction) {
        if (measuring) {
            target = Math.max(target, clamp(fraction));
        }
    }

    /** An unmeasured wait from {@code now}, the bar shown, unless one is already going on. */
    synchronized void waiting(long now) {
        step(now);
        if (measuring || waitingSince == NONE) {
            waitingSince = now;
            movingSince = NONE;
        }
        holdUntil = NONE;
        measuring = false;
        shown = true;
        hiding = false;
    }

    /** The wait under way counted from {@code now} instead, unless the bar already moves: from when it is first seen. */
    synchronized void waitFrom(long now) {
        step(now);
        if (!measuring && waitingSince != NONE && movingSince == NONE) {
            waitingSince = now;
        }
    }

    /** Nothing more to show: the bar goes once its fill has caught up. */
    synchronized void idle(long now) {
        step(now);
        measuring = false;
        waitingSince = NONE;
        movingSince = NONE;
        holdUntil = NONE;
        hiding = true;
    }

    /** The fill drawn at {@code now}, 0 to 1. */
    synchronized double fill(long now) {
        step(now);
        return drawn;
    }

    /** The fill reported: where {@link #fill} is going. */
    synchronized double target() {
        return target;
    }

    /** When the current wait began, or {@link #NONE}. */
    synchronized long waitingSince() {
        return waitingSince;
    }

    /** Whether anything is drawn at {@code now}. */
    synchronized boolean shown(long now) {
        step(now);
        return shown;
    }

    /** Whether a part passes along the track at {@code now} in place of the fill. */
    synchronized boolean moving(long now) {
        step(now);
        return now < holdUntil || !measuring && movingSince != NONE && now >= movingSince;
    }

    /** How far the moving part's pass is at {@code now}, 0 to 1. */
    synchronized double pass(long now) {
        return movingSince == NONE ? 0 : Math.floorMod(now - movingSince, PASS_MS) / (double) PASS_MS;
    }

    /** Whether nothing drawn changes from {@code now} until the next call that changes the bar. */
    synchronized boolean still(long now) {
        step(now);
        if (!shown) {
            return true;
        }
        if (moving(now) || drawn != target || hiding) {
            return false;
        }
        return measuring || waitingSince == NONE;
    }

    private void step(long now) {
        if (now <= stepped) {
            return;
        }
        long from = Math.max(stepped, holdUntil);
        stepped = now;
        if (now > from) {
            double k = 1 - Math.exp(-(now - from) / SMOOTHING_MS);
            boolean was = drawn == target;
            eased += (target - eased) * k;
            drawn += (eased - drawn) * k;
            if (target - drawn < SETTLED) {
                eased = drawn = target;
                if (!was) {
                    settledAt = now;
                }
            }
        }
        if (hiding && drawn == target) {
            shown = false;
            hiding = false;
        }
        if (!measuring && waitingSince != NONE && movingSince == NONE && drawn == target && now >= waitingSince + MOVING_AFTER_MS) {
            movingSince = Math.max(waitingSince + MOVING_AFTER_MS, settledAt);
        }
    }

    private static double clamp(double f) {
        return Double.isNaN(f) ? 0 : Math.max(0, Math.min(1, f));
    }
}

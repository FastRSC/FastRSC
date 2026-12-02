package fastrsc.server;

/**
 * A branch no caller takes: a guard inside a built member, or a seam's default before the boot sets it. It is no gap, so
 * its message names the invariant that keeps it from being reached and starts {@link #PREFIX}. Should one be reached
 * all the same, it goes where a refusal of the port goes ({@link NotBuilt#contain}): it stops the tick in tests and
 * replays, and live only its action fails, logged and counted apart from the gaps.
 */
public final class Unreachable extends UnsupportedOperationException {
    private static final long serialVersionUID = 1L;

    public static final String PREFIX = "unreachable: ";

    /** @param invariant why no caller gets here, e.g. "no content sets an NPC's experience" */
    public Unreachable(String invariant) {
        super(PREFIX + invariant);
    }
}

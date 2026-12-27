package fastrsc.server.social;

import java.util.ArrayList;
import java.util.List;

/**
 * A login of a name on this world, from before its claim reads the name's socials until it joins: every change to them
 * this world applies meanwhile, with its place on the bus. The claim reads the stored ones with every change after them on
 * the bus up to its head; the player makes the kept ones past that once it has joined.
 * A deliberate deviation (design §2, D-socials-every-realm).
 */
public final class Keeping {

    /** How long a login's kept changes wait for its join: past the client's socket timeout, that login is not coming. */
    public static final long KEEPING_MS = 60_000;

    /** When the login's claim was asked, wall time in ms. */
    public final long sinceMs;
    public final List<Kept> changes = new ArrayList<>();

    public Keeping(long sinceMs) {
        this.sinceMs = sinceMs;
    }

    /** A change at {@code at} on the bus. */
    public record Kept(long at, Notice.SocialChange change) {}
}

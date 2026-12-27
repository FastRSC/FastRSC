package fastrsc.server.social;

/**
 * A player's friends, ignores and four stored privacy settings as the bus orders the changes to them, beside the lists the
 * player plays with, which make its own changes at once: what its saves store, each of its own changes made once the bus
 * hands it back, in the bus's order with every other session's. A deliberate deviation (design §2, D-socials-every-realm).
 */
public final class Ordered {

    public final fastrsc.server.persist.Socials socials;
    /** The place on the bus of the last change they hold: every change of the name up to it and none after. */
    public long at;

    public Ordered(fastrsc.server.persist.Socials socials, long at) {
        this.socials = socials;
        this.at = at;
    }
}

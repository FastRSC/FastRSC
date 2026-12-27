package fastrsc.server.persist;

/**
 * Where a row's friends, ignores and privacy settings stand among the changes to them that the bus orders
 * (D-socials-every-realm).
 */
public sealed interface SocialsAt {

    /** No bus orders them: a save writes them as they differ from the stored ones. */
    SocialsAt UNORDERED = new Unordered();
    /** A save writes none of them. */
    SocialsAt KEPT = new Kept();

    record Unordered() implements SocialsAt {}

    /**
     * They hold every change to the name's socials up to this place on the bus and none after: a save writes them over
     * stored ones of an earlier place only.
     */
    record At(long at) implements SocialsAt {}

    record Kept() implements SocialsAt {}
}

package fastrsc.backbone.bus;

/**
 * One message between worlds: its sender, its destination, a kind the receiver dispatches on, and a body that is all
 * data.
 *
 * @param id the bus's order, assigned when the message is written; 0 before
 * @param from the sending world's number
 * @param instance the sending world's instance
 * @param to the receiving world's number, {@link #EVERY_WORLD}, or {@link #ALL_WORLDS}
 * @param kind what the body is; 0 is the bus's own world-down
 * @param key for a keyed message, what the bus keeps for worlds that join later; null for none
 */
public record Message(long id, int from, long instance, int to, int kind, byte[] body, Key key) {

    /** {@code to} for every world of the deployment but the sender. */
    public static final int EVERY_WORLD = 0;
    /**
     * {@code to} for every world of the deployment, the sender too: a sender that applies its own messages in the bus's
     * order, among every other world's, reads them back.
     */
    public static final int ALL_WORLDS = -1;
    /** The bus's own kind: a world declared down. */
    static final int WORLD_DOWN = 0;

    /**
     * A keyed message: the bus keeps the latest per (kind, key, scope), and a world that joins reads them before it follows
     * the bus. A message with a lower epoch than the one kept changes nothing; a retire removes what is kept.
     *
     * @param scope a second part of the key: a presence's realm, 0 for any other
     */
    public record Key(long key, int scope, long epoch, boolean retire) {}

    /** A message to post: the bus fills in the id and the sender. */
    public static Message of(int to, int kind, byte[] body) {
        if (kind == WORLD_DOWN) {
            throw new IllegalArgumentException("kind 0 is the bus's own");
        }
        return new Message(0, 0, 0, to, kind, body, null);
    }

    /** This message keyed: kept for worlds that join later under {@code key} and {@code scope} at {@code epoch}, or retiring it. */
    public Message keyed(long key, int scope, long epoch, boolean retire) {
        return new Message(id, from, instance, to, kind, body, new Key(key, scope, epoch, retire));
    }

    Message sent(long id, int from, long instance) {
        return new Message(id, from, instance, to, kind, body, key);
    }

    /** Whether the world {@code world} receives this message. */
    boolean reaches(int world) {
        return to == ALL_WORLDS || from != world && (to == EVERY_WORLD || to == world);
    }
}

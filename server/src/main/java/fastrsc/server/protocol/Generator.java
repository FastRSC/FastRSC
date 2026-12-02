package fastrsc.server.protocol;

/**
 * A family's encoding of the engine's messages, upstream's {@code PayloadGenerator}
 * (net/rsc/generators/PayloadGenerator.java): stateless, one for every client of the family.
 */
public interface Generator {

    /** {@link #opcode}'s answer for a friend list the family sends as one update per friend, each its own packet. */
    int EACH = -2;

    /**
     * The opcode {@code p} goes out as; -1 when the family's map has none, and the client is sent nothing
     * (ActionSender.java:93-111); {@link #EACH} for a {@link Outbound.FriendList} sent as its updates.
     */
    int opcode(Outbound p);

    /**
     * The generator a {@link Outbound.ServerMessage}'s payload is kept under ({@link Outbox.Kept}): this one, or one
     * every generator of the family shares when the family makes one a client, all writing a message alike.
     */
    default Generator messageWriter() {
        return this;
    }

    /** Writes {@code p}'s payload into {@code o}, its frame begun; false when the client is sent nothing for it after all. */
    boolean write(Outbound p, Outbox o);

    /**
     * {@code p}'s frames into {@code o}: its one frame, a friend list's updates for {@link #EACH}, nothing where the family
     * maps none. A family whose {@code ActionSender} sends it another packet first overrides it.
     */
    default void send(Outbound p, Outbox o) {
        int opcode = opcode(p);
        if (opcode == EACH) {
            for (Outbound.FriendUpdate u : ((Outbound.FriendList) p).friends()) {
                send(u, o);
            }
            return;
        }
        if (opcode < 0) {
            return;
        }
        o.begin(opcode);
        if (write(p, o)) {
            o.end();
        } else {
            o.cancel();
        }
    }
}

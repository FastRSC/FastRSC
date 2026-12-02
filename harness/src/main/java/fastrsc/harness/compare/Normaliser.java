package fastrsc.harness.compare;

import fastrsc.harness.wire.Frame;

/**
 * A difference the client cannot see, removed from both sides before frames are compared. None exist
 * yet: each one lands with its reason and a test (design §4).
 */
public interface Normaliser {

    /** Why the client cannot see the difference. */
    String reason();

    boolean appliesTo(FrameContext c);

    /** Rewrites {@code f} in place; called on both sides. */
    void normalise(Frame f);

    enum Part {
        PRE,
        IN_TICK
    }

    record FrameContext(String world, int conn, int clientVersion, int opcode, Part part) {}
}

package fastrsc.content.api.util;

/**
 * The reference's {@code PidShuffler} (reference util/PidShuffler.java), one per world: a view of the engine's order
 * ({@code PidOrder}), which shuffles on the world's {@code pid-shuffle} stream as the reference's does.
 */
public class PidShuffler {

    private final fastrsc.server.model.GameWorld world;

    public PidShuffler(fastrsc.server.model.GameWorld world) {
        this.world = world;
    }

    /** Reference PidShuffler.java:32-38: a Fisher-Yates over every slot. */
    public void shuffle() {
        world.pid.shuffle(world.streams);
    }

    public int[] getPidProcessingOrder() {
        return world.pid.order();
    }
}

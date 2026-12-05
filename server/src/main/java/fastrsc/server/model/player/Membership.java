package fastrsc.server.model.player;

/**
 * A player's place in its world, one for each character a login loads (docs/item-integrity.md §15.4): loaded, in the
 * world, gone. Only the world's lifecycle moves it ({@code GameServer.admit}, {@code GameServer.depart}), and only
 * forward. The event store files the player's events under it: a loaded player's never run, since a player's events run
 * in its own tick; a gone player's are stopped and no new one is taken, so nothing can fire against it.
 */
public final class Membership {

    /** Where the player is. */
    public enum State {
        /** Read and answered, its join not yet made: plain data, in no structure of the world. */
        LOADED,
        /** Published to every structure of the world. */
        IN_WORLD,
        /** Out of every structure, for good: its departure, or an admission that did not happen. */
        GONE
    }

    private State state = State.LOADED;

    public State state() {
        return state;
    }

    /** Whether the player may own an event: loaded or in the world. */
    public boolean live() {
        return state != State.GONE;
    }

    public boolean inWorld() {
        return state == State.IN_WORLD;
    }

    /** Published to the world: from loaded only. */
    public void admitted() {
        if (state != State.LOADED) {
            throw new IllegalStateException("admitted from " + state);
        }
        state = State.IN_WORLD;
    }

    /** Out of the world for good. */
    public void ended() {
        state = State.GONE;
    }
}

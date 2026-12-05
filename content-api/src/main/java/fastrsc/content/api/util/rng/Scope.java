package fastrsc.content.api.util.rng;

/** The reference's {@code Scope} (util/rng/Scope.java): open from {@link Rng#scope} to its close, nested as made. */
public final class Scope implements AutoCloseable {

    private final fastrsc.server.rng.Stream outer;

    Scope(fastrsc.server.rng.Stream outer) {
        this.outer = outer;
    }

    @Override
    public void close() {
        fastrsc.content.runtime.Detached.leaveScope(outer);
    }
}

package fastrsc.backbone.bus;

import java.sql.Connection;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/** The bus of a world on its own: no other world reads it, so nothing posted is kept and nothing arrives. */
public final class NoBus implements Endpoint.Bus {

    private final Endpoint.Mode mode;

    public NoBus(Endpoint.Mode mode) {
        this.mode = mode;
    }

    @Override
    public Endpoint join(int world, long instance) {
        return new Endpoint() {
            private final Snapshot joined = new Snapshot(0, List.of());

            @Override
            public int world() {
                return world;
            }

            @Override
            public long instance() {
                return instance;
            }

            @Override
            public Mode mode() {
                return mode;
            }

            @Override
            public Snapshot joined() {
                return joined;
            }

            @Override
            public void post(Message m) {}

            @Override
            public boolean postWithin(Connection c, Message m) {
                return true;
            }

            @Override
            public List<Delivery> arrived() {
                return List.of();
            }

            @Override
            public CompletableFuture<Void> flush() {
                return CompletableFuture.completedFuture(null);
            }

            @Override
            public CompletableFuture<Void> catchUp() {
                return CompletableFuture.completedFuture(null);
            }

            @Override
            public boolean fenced() {
                return false;
            }

            @Override
            public void close() {}
        };
    }

    /** No world reads it: an import into a world on its own reaches the world at its next boot. */
    @Override
    public boolean announceWithin(Connection c, Message m) {
        return true;
    }

    @Override
    public void announce(Message m) {}

    @Override
    public void close() {}
}

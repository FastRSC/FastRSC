package fastrsc.backbone.embed;

import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import java.io.ByteArrayOutputStream;
import java.sql.Connection;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * A world's endpoint as a lockstep host sees it: everything the world posts, kept in order until the host takes it, a
 * message written inside a store's transaction among them.
 */
final class PostedTap implements Endpoint {

    private final Endpoint inner;
    private final List<Message> posted = new ArrayList<>();

    PostedTap(Endpoint inner) {
        this.inner = inner;
    }

    @Override
    public int world() {
        return inner.world();
    }

    @Override
    public long instance() {
        return inner.instance();
    }

    @Override
    public Mode mode() {
        return inner.mode();
    }

    @Override
    public Snapshot joined() {
        return inner.joined();
    }

    @Override
    public void post(Message m) {
        synchronized (posted) {
            posted.add(m);
        }
        inner.post(m);
    }

    @Override
    public void hold(Message m) {
        synchronized (posted) {
            posted.add(m);
        }
        inner.hold(m);
    }

    @Override
    public void postAheadOfHeld(Message m) {
        synchronized (posted) {
            posted.add(m);
        }
        inner.postAheadOfHeld(m);
    }

    @Override
    public void release() {
        inner.release();
    }

    @Override
    public long backlog() {
        return inner.backlog();
    }

    @Override
    public boolean postWithin(Connection c, Message m) throws SQLException {
        boolean written = inner.postWithin(c, m);
        if (written) {
            synchronized (posted) {
                posted.add(m);
            }
        }
        return written;
    }

    @Override
    public List<Delivery> arrived() {
        return inner.arrived();
    }

    @Override
    public CompletableFuture<Void> flush() {
        return inner.flush();
    }

    @Override
    public CompletableFuture<Void> catchUp() {
        return inner.catchUp();
    }

    @Override
    public void log(java.util.function.Consumer<String> log) {
        inner.log(log);
    }

    @Override
    public boolean fenced() {
        return inner.fenced();
    }

    @Override
    public long readThrough() {
        return inner.readThrough();
    }

    @Override
    public void close() {
        inner.close();
    }

    /**
     * What was posted since the last take, in order: a uvarint count, then per message its addressee (0 every world),
     * kind, whether it is keyed and if so its key (zigzag), epoch (zigzag) and retire flag, then its body
     * (uvarint length, bytes). The bus's ids and the sender are left out: the sender is this world.
     */
    byte[] take() {
        List<Message> batch;
        synchronized (posted) {
            batch = List.copyOf(posted);
            posted.clear();
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        uvarint(out, batch.size());
        for (Message m : batch) {
            uvarint(out, m.to());
            uvarint(out, m.kind());
            out.write(m.key() != null ? 1 : 0);
            if (m.key() != null) {
                uvarint(out, zigzag(m.key().key()));
                uvarint(out, zigzag(m.key().epoch()));
                out.write(m.key().retire() ? 1 : 0);
            }
            uvarint(out, m.body().length);
            out.writeBytes(m.body());
        }
        return out.toByteArray();
    }

    private static long zigzag(long v) {
        return (v << 1) ^ (v >> 63);
    }

    private static void uvarint(ByteArrayOutputStream out, long v) {
        while ((v & ~0x7FL) != 0) {
            out.write((int) ((v & 0x7F) | 0x80));
            v >>>= 7;
        }
        out.write((int) v);
    }
}

package fastrsc.server.feed;

import fastrsc.map.FeedWorld;
import fastrsc.map.MapHub;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import openrsc.livemap.live.WorldWire;

/**
 * A world's feed read in process for the JVM's map hub (docs/2026-11-24-world-map.md §7.3): on a thread of its own, each
 * of the feed's binary frames applied to the world's rows ({@link FeedWorld}) and published to the hub, and the players
 * the hub's viewers inspect watched. A frame that does not read drops the world's rows and reads the feed afresh, from
 * a full snapshot.
 */
public final class MapFeed implements AutoCloseable {

    private final WorldFeed feed;
    private final FeedWorld world;
    private final MapHub hub;
    private final Consumer<String> log;
    private final Thread thread;
    private volatile boolean closing;
    private volatile WorldFeed.Reader reader;

    /** Reads {@code feed}, world {@code number}'s, into {@code hub} from now on. */
    public MapFeed(WorldFeed feed, int number, MapHub hub, Consumer<String> log) {
        this.feed = feed;
        this.world = new FeedWorld(number, false);
        this.hub = hub;
        this.log = log;
        this.reader = feed.subscribe();
        world.askWith(keys -> feed.watch(reader, keys.stream().mapToInt(Long::intValue).toArray()));
        hub.attach(world);
        this.thread = Thread.ofPlatform().name("world " + number + " : map").daemon().start(this::run);
    }

    private void run() {
        WorldWire.Decoder decoder = new WorldWire.Decoder();
        while (!closing) {
            byte[] f;
            try {
                f = reader.poll(1, TimeUnit.SECONDS);
            } catch (InterruptedException e) {
                return;
            }
            if (f == null) {
                continue;
            }
            try {
                int[] at = {0};
                long len = varint(f, at);
                if (at[0] + len != f.length) {
                    throw new FeedWorld.BadFrame("a frame of " + (f.length - at[0]) + " bytes says " + len);
                }
                WorldWire.Frame frame = decoder.decode(f, at[0], (int) len);
                // Each link's frame wakes its shard once every few links, as the game thread's flush does.
                fastrsc.server.net.SocketTransport.holdWakes();
                try {
                    hub.publish(world, world.apply(frame, System.currentTimeMillis()));
                } finally {
                    fastrsc.server.net.SocketTransport.wakeHeld();
                }
            } catch (RuntimeException e) {
                log.accept("world map: a feed frame failed; reading the feed afresh: " + e);
                hub.publish(world, world.lost());
                decoder = new WorldWire.Decoder();
                feed.unsubscribe(reader);
                reader = feed.subscribe();
                feed.watch(reader, world.watched().stream().mapToInt(Long::intValue).toArray());
            }
        }
    }

    private static long varint(byte[] b, int[] at) {
        long v = 0;
        for (int shift = 0; ; shift += 7) {
            if (at[0] >= b.length || shift > 35) {
                throw new FeedWorld.BadFrame("a frame's length does not read");
            }
            byte c = b[at[0]++];
            v |= (long) (c & 0x7F) << shift;
            if (c >= 0) {
                return v;
            }
        }
    }

    @Override
    public void close() {
        closing = true;
        thread.interrupt();
        try {
            thread.join(5_000);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        feed.unsubscribe(reader);
    }
}

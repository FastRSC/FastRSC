package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

/**
 * A bot link's send queue (docs/bot-transport.md §3.8), its writer never started so that what the world writes waits: a
 * channel past a socket's 4 MiB is dropped as lost and the link plays on; a link past
 * {@code bot_transport_queue_kib_per_player} a channel, never less than 4 MiB, is dropped with every channel.
 * A deliberate deviation (design §2, D-bot-transport).
 */
class BotLinkQueueTest {

    private static final int CHUNK = 64 * 1024;

    private final List<String> lines = new CopyOnWriteArrayList<>();
    private BotTransport transport;
    private BotTransport.World world;
    private volatile boolean closed;

    private BotLink link(int kibPerPlayer) {
        BotSettings s = new BotSettings(true, 0, 256, 32, 600, 10, 1000, 4, 2, 4, 50, 15, kibPerPlayer, List.of(), true, 1, 20, false, 1000);
        transport = new BotTransport(s, "test");
        world = transport.attach(new TestHooks(lines::add) {
            public int world() {
                return 1;
            }

            public byte[] configFrame() {
                return new byte[0];
            }

            public void reattach(Connection c, Consumer<Boolean> done) {
                done.accept(false);
            }
        }, e -> {}, () -> 0);
        return new BotLink(transport, new BotLink.Pipe() {
            public int read(byte[] buf, int off, int len) {
                return -1;
            }

            public void write(byte[] b, int len) {}

            public void flush() {}

            public void close() {
                closed = true;
            }
        }, "127.0.0.1", false, false);
    }

    @AfterEach
    void close() {
        transport.close();
    }

    /** {@code n} channels opened on {@code l} and joined. */
    private List<BotChannel> open(BotLink l, int n) {
        List<BotChannel> out = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            BotChannel c = new BotChannel(world, i, l, i, "bot" + i, new byte[32], 10010);
            l.put(i, c);
            l.openSent();
            c.write(new byte[] {0x40});
            c.joined(true);
            out.add(c);
        }
        return out;
    }

    private static void write(BotChannel c, long bytes) {
        for (long at = 0; at < bytes; at += CHUNK) {
            c.write(new byte[(int) Math.min(CHUNK, bytes - at)]);
        }
    }

    /** The frames waiting on {@code l}: each DATA frame's channel, or a control frame as minus one less its type. */
    private List<long[]> frames(BotLink l) throws Exception {
        ByteArrayInputStream in = new ByteArrayInputStream(l.pendingBytes(world));
        List<long[]> out = new ArrayList<>();
        for (BotWire.Frame f; (f = BotWire.read(in, Integer.MAX_VALUE)) != null;) {
            out.add(f.data() ? new long[] {f.channel(), f.payload().length}
                    : new long[] {-1 - f.type(), f.type() == BotWire.CLOSED ? new BotWire.In(f.payload()).uv() : -1,
                            f.type() == BotWire.CLOSED ? f.payload()[f.payload().length - 1] : -1});
        }
        return out;
    }

    /** Until the pipe is closed and every one of {@code cs} detached, or 5 s. */
    private void awaitLost(List<BotChannel> cs) throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while ((!closed || cs.stream().anyMatch(c -> c.state != BotChannel.State.DETACHED)) && System.nanoTime() < deadline) {
            Thread.sleep(10);
        }
    }

    @Test
    void a_channel_past_four_mib_is_dropped_as_lost_and_the_link_plays_on() throws Exception {
        BotLink l = link(64);
        List<BotChannel> cs = open(l, 100);
        write(cs.get(7), SocketTransport.MAX_QUEUED);
        write(cs.get(8), CHUNK);
        assertTrue(l.has(7), "4 MiB is within a channel's bound");
        cs.get(7).write(new byte[1]);
        assertFalse(l.has(7), "a byte past it drops the channel");
        assertEquals(BotChannel.State.DETACHED, cs.get(7).state, "as a lost one: its player held for a reattach");
        assertTrue(lines.stream().anyMatch(x -> x.contains("channel 7: " + (SocketTransport.MAX_QUEUED + 1) + " bytes queued")), lines.toString());
        List<long[]> frames = frames(l);
        assertTrue(frames.stream().noneMatch(f -> f[0] == 7), "nothing it had waiting is written");
        long[] last = frames.getLast();
        assertEquals(List.of(-1L - BotWire.CLOSED, 7L, (long) BotWire.LINK_RULES), List.of(last[0], last[1], last[2]), "CLOSED, link rules");
        assertTrue(frames.stream().anyMatch(f -> f[0] == 8), "the other channels' bytes stay");
        cs.get(7).write(new byte[CHUNK]);
        write(cs.get(9), CHUNK);
        assertFalse(closed);
        assertEquals(99, l.channels());
        assertTrue(l.queuePeak() > SocketTransport.MAX_QUEUED, "the peak holds what waited before the drop: " + l.queuePeak());
    }

    @Test
    void a_link_past_its_channels_worth_is_dropped_with_every_channel() throws Exception {
        BotLink l = link(64);
        List<BotChannel> cs = open(l, 100);
        long bound = 100L * 64 * 1024;
        for (BotChannel c : cs) {
            write(c, bound / 100 - 64);
        }
        assertFalse(closed, "6.25 MiB over 100 channels, each 64 KiB, is within the link's bound");
        for (BotChannel c : cs) {
            c.write(new byte[64]);
        }
        awaitLost(cs);
        assertTrue(closed, "past it the link goes");
        assertEquals(0, l.channels());
        for (BotChannel c : cs) {
            assertEquals(BotChannel.State.DETACHED, c.state, "every channel as lost");
        }
        assertTrue(l.queuePeak() > bound);
    }

    @Test
    void a_link_of_few_channels_may_queue_four_mib() throws Exception {
        BotLink l = link(64);
        List<BotChannel> cs = open(l, 2);
        write(cs.get(0), 2L << 20);
        write(cs.get(1), (2L << 20) - CHUNK);
        assertFalse(closed, "4 MiB less a chunk over two channels: the floor, past their 128 KiB");
        assertEquals(2, l.channels());
        write(cs.get(1), CHUNK);
        awaitLost(cs);
        assertTrue(closed, "past 4 MiB with the frames' heads, the link goes");
        assertEquals(BotChannel.State.DETACHED, cs.get(0).state);
        assertEquals(BotChannel.State.DETACHED, cs.get(1).state);
    }
}

// SPDX-License-Identifier: MIT
package openrsc.botlink;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/** Raw channels: the server's bytes handed to a receiver as they come, framed bytes sent as they are, across a reattach. */
class RawChannelTest {

    private static final String SESSION = FakeBotServer.SESSION;

    private static BotLink.Options options() {
        return BotLink.Options.defaults("launcher/1").openTimeout(Duration.ofSeconds(10));
    }

    /** A 235 client's open: no limits. */
    private static BotLink.OpenRequest open(String name) {
        return new BotLink.OpenRequest(1002, 235, name, 7L, new byte[0]);
    }

    /** Collects what a receiver is handed. */
    private static final class Collect implements Channel.Receiver {
        final ByteArrayOutputStream got = new ByteArrayOutputStream();
        final List<String> events = new CopyOnWriteArrayList<>();

        @Override
        public synchronized void data(byte[] b, int off, int n) {
            got.write(b, off, n);
            events.add("data " + n);
            notifyAll();
        }

        synchronized byte[] await(int n) throws InterruptedException {
            long end = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
            while (got.size() < n && System.nanoTime() < end) {
                wait(100);
            }
            return got.toByteArray();
        }
    }

    /** Answers every OPEN OK with a frame of DATA in the same write, as a login's first packets follow its answer. */
    private static void openAndGreet(FakeBotServer s) {
        s.onFrame = (c, f) -> {
            if (!f.data() && f.type() == Wire.OPEN) {
                FakeBotServer.Open o = FakeBotServer.Open.of(f);
                ByteArrayOutputStream b = new ByteArrayOutputStream();
                b.writeBytes(new Wire.Out().uv(o.channel()).u8(0).u8(0).uv(0).control(Wire.OPENED));
                b.writeBytes(Wire.frame(Wire.dataHead(o.channel()), new byte[] {3, 25, 1, 2}));
                c.send(b.toByteArray());
            }
        };
    }

    @Test
    void a_raw_channel_hands_the_servers_bytes_on_and_sends_its_own_as_they_are() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
            openAndGreet(s);
            FakeBotServer.Conn c = s.next();
            Collect r = new Collect();
            Channel ch = link.open(open("Ray"), r);
            assertTrue(ch.raw());
            assertEquals(0, ch.code(), "the 235 family's success");
            assertArrayEquals(new byte[] {3, 25, 1, 2}, r.await(4), "the DATA that came with OPENED is the receiver's");
            assertThrows(IllegalStateException.class, ch::in);
            c.take();

            c.data(ch.id(), new byte[] {9, 8});
            assertArrayEquals(new byte[] {3, 25, 1, 2, 9, 8}, r.await(6));

            byte[] frames = {2, (byte) 235, 0, 1, 67};
            ch.send(frames, 2, 3);
            ch.send(frames, 0, 2);
            Wire.Reader.Frame data = c.take();
            assertTrue(data.data());
            assertArrayEquals(new byte[] {0, 1, 67, 2, (byte) 235}, data.payload(), "as written, in one DATA");
            assertEquals(Wire.BATCH, c.take().type());

            ch.close();
            assertThrows(IOException.class, () -> ch.send(frames, 0, 1));
            assertEquals(Wire.CLOSE, c.take().type());
        }
    }

    @Test
    void a_managed_raw_channel_keeps_its_receiver_across_a_reattach() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 1)) {
            s.holdS = 1;
            openAndGreet(s);
            Collect r = new Collect();
            LinkedBlockingQueue<Channel> reattached = new LinkedBlockingQueue<>();
            CompletableFuture<Channel.End> ended = new CompletableFuture<>();
            LinkPool.Managed m = pool.openManaged(open("Ray"), r, new LinkPool.Managed.Listener() {
                @Override
                public void lost() {
                    r.events.add("lost");
                }

                @Override
                public void reattached(Channel c) {
                    r.events.add("reattached");
                    reattached.add(c);
                }

                @Override
                public void ended(Channel.End why, IOException error) {
                    ended.complete(why);
                }
            });
            FakeBotServer.Conn first = s.next();
            r.await(4);
            Channel before = m.current();
            first.drop();

            FakeBotServer.Conn second = s.next();
            Channel after = reattached.poll(10, TimeUnit.SECONDS);
            assertNotSame(before, after);
            assertTrue(after.raw());
            assertArrayEquals(
                    new byte[] {3, 25, 1, 2, 3, 25, 1, 2}, r.await(8), "the login state again, to the same receiver");
            assertEquals(List.of("data 4", "lost"), r.events.subList(0, 2), String.valueOf(r.events));
            assertEquals(4, r.events.size(), "lost heard before the new channel's bytes: " + r.events);
            assertEquals("Ray", FakeBotServer.Open.of(second.take()).username());

            assertTrue(m.send(new byte[] {1, 67}, 0, 2));
            assertArrayEquals(new byte[] {1, 67}, second.take().payload());

            second.closed(after.id(), Wire.CLOSED_BY_SERVER);
            assertEquals(Channel.End.CLOSED_BY_SERVER, ended.get(5, TimeUnit.SECONDS));
            assertFalse(m.send(new byte[] {1}, 0, 1), "dropped once ended");
        }
    }
}

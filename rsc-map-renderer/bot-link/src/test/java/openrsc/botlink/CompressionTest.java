// SPDX-License-Identifier: MIT
package openrsc.botlink;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.URI;
import java.time.Duration;
import java.util.Locale;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/** A link's zstd: offered by HELLO, the server's stream decoded, and the guards against a server's stream. */
class CompressionTest {

    private static final String SESSION = FakeBotServer.SESSION;

    private static BotLink.Options options(BotLink.Compression c) {
        return BotLink.Options.defaults("test/1")
                .openTimeout(Duration.ofSeconds(10))
                .compression(c);
    }

    private static Channel openOne(FakeBotServer s, BotLink link) throws IOException {
        s.onFrame = (c, f) -> {
            if (!f.data() && f.type() == Wire.OPEN) {
                c.opened(FakeBotServer.Open.of(f).channel(), 0, 64, 0);
            }
        };
        return link.open(new BotLink.OpenRequest(1002, 10010, "Alice", 42L, new byte[0]));
    }

    private static void roundTrip(boolean webSocket) throws Exception {
        try (FakeBotServer s = new FakeBotServer(webSocket);
                BotLink link = BotLink.connect(s.uri(), SESSION, options(BotLink.Compression.ON))) {
            FakeBotServer.Conn c = s.next();
            assertEquals(Wire.ZSTD, c.capabilities, "HELLO offers zstd");
            assertEquals(Wire.ZSTD_WINDOW_LOG, c.offeredWindowLog);
            assertEquals(Wire.ZSTD, link.welcome().capabilities() & Wire.ZSTD, "granted");
            assertArrayEquals(new byte[] {0, 4, 19, 7}, link.welcome().configs(), "WELCOME read plain");
            Channel ch = openOne(s, link);
            assertEquals(64, ch.code());

            // Far more than one decoded chunk, in one compressed piece: handed on a chunk at a time, in order.
            ByteArrayOutputStream sent = new ByteArrayOutputStream();
            for (int i = 0; i < 6; i++) {
                byte[] view = new byte[60_000];
                for (int j = 0; j < view.length; j++) {
                    view[j] = (byte) (j * 31 / 17 + i);
                }
                c.data(0, view);
                sent.writeBytes(view);
            }
            c.batch(1);
            assertArrayEquals(sent.toByteArray(), ch.in().readNBytes(sent.size()), "the channel's bytes as sent");

            assertEquals(Wire.OPEN, c.take().type());
            ch.out().write(new byte[] {0, 1, 67});
            ch.out().flush();
            c.batch(2);
            Wire.Reader.Frame data = c.take();
            assertTrue(data.data(), "this side's bytes go uncompressed");
            assertArrayEquals(new byte[] {0, 1, 67}, data.payload());
            assertTrue(link.alive());
        }
    }

    @Test
    void a_granted_link_reads_the_servers_stream_through_zstd() throws Exception {
        roundTrip(false);
    }

    @Test
    void a_granted_link_over_a_websocket_reads_the_servers_stream_through_zstd() throws Exception {
        roundTrip(true);
    }

    @Test
    void auto_offers_nothing_to_loopback_and_reads_it_plain() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options(BotLink.Compression.AUTO))) {
            FakeBotServer.Conn c = s.next();
            assertEquals(0, c.capabilities, "loopback: nothing offered");
            assertEquals(0, link.welcome().capabilities());
            Channel ch = openOne(s, link);
            c.data(0, new byte[] {0, 3, 25, 1});
            assertArrayEquals(new byte[] {0, 3, 25, 1}, ch.in().readNBytes(4));
        }
        assertTrue(
                BotLink.Compression.AUTO.offeredTo(URI.create("wss://example.org/ws/kimchi-1")),
                "a remote host is offered it");
        assertFalse(BotLink.Compression.AUTO.offeredTo(URI.create("ws://localhost:43594/ws/kimchi-1")));
        assertFalse(BotLink.Compression.AUTO.offeredTo(URI.create("tcp://[::1]:43594")));
        assertTrue(BotLink.Compression.ON.offeredTo(URI.create("tcp://127.0.0.1:43594")));
        assertFalse(BotLink.Compression.OFF.offeredTo(URI.create("wss://example.org/ws/kimchi-1")));
    }

    @Test
    void a_server_that_requires_zstd_refuses_a_link_offering_none() throws Exception {
        try (FakeBotServer s = new FakeBotServer()) {
            s.requireZstd = true;
            IOException e = assertThrows(
                    IOException.class, () -> BotLink.connect(s.uri(), SESSION, options(BotLink.Compression.OFF)));
            assertTrue(
                    e instanceof BotLink.LinkError l && l.code() == Wire.ERROR_COMPRESSION_REQUIRED, String.valueOf(e));
        }
    }

    @Test
    void a_stream_asking_for_more_window_than_offered_ends_the_link() throws Exception {
        try (FakeBotServer s = new FakeBotServer()) {
            s.zstdWindowLog = Wire.ZSTD_WINDOW_LOG + 3;
            Throwable t;
            try (BotLink link = BotLink.connect(s.uri(), SESSION, options(BotLink.Compression.ON))) {
                t = link.lost().get(10, TimeUnit.SECONDS);
            } catch (IOException e) {
                t = e;
            }
            String why = t.getMessage() == null ? "" : t.getMessage();
            assertTrue(why.toLowerCase(Locale.ROOT).contains("memory"), String.valueOf(t));
        }
    }

    @Test
    void a_huge_frame_inside_the_stream_ends_the_link_at_its_head() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                BotLink link = BotLink.connect(s.uri(), SESSION, options(BotLink.Compression.ON))) {
            FakeBotServer.Conn c = s.next();
            Channel ch = openOne(s, link);
            // A DATA frame claiming 256 MiB, its zeros compressing to almost nothing: refused at the head, never held.
            ByteArrayOutputStream head = new ByteArrayOutputStream();
            Wire.writeUv(head, Wire.dataHead(ch.id()));
            Wire.writeUv(head, 256L << 20);
            c.send(head.toByteArray());
            byte[] zeros = new byte[1 << 20];
            for (int i = 0; i < 256 && link.alive(); i++) {
                try {
                    c.send(zeros);
                } catch (IOException e) {
                    break;
                }
            }
            Throwable t = link.lost().get(10, TimeUnit.SECONDS);
            assertTrue(t instanceof Wire.ProtocolException && t.getMessage().contains("past"), String.valueOf(t));
            assertEquals(Channel.End.LINK_LOST, ch.ended().get(5, TimeUnit.SECONDS));
        }
    }

    @Test
    void zstd_granted_unasked_ends_the_link() throws Exception {
        try (FakeBotServer s = new FakeBotServer()) {
            s.zstdWindowLog = Wire.ZSTD_WINDOW_LOG;
            s.forceGrant = true;
            IOException e = assertThrows(
                    IOException.class, () -> BotLink.connect(s.uri(), SESSION, options(BotLink.Compression.OFF)));
            assertTrue(e.getMessage().contains("not offered"), String.valueOf(e));
        }
    }
}

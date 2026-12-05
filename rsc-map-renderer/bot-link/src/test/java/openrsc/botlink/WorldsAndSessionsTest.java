// SPDX-License-Identifier: MIT
package openrsc.botlink;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;

/** One link serving a JVM's worlds, signed in by its session: the opens it refuses and the links the server refuses. */
class WorldsAndSessionsTest {

    private static final String SESSION = FakeBotServer.SESSION;

    private static BotLink.Options options() {
        return BotLink.Options.defaults("test/1").openTimeout(Duration.ofSeconds(10));
    }

    private static BotLink.OpenRequest open(int world, String name) {
        return new BotLink.OpenRequest(world, 10010, name, 0L, new byte[0]);
    }

    /** Opens on the JVM's worlds as the server would: another user's name NOT_YOURS, a world not run NO_WORLD. */
    private static void asAJvm(FakeBotServer s) {
        s.onFrame = (c, f) -> {
            if (!f.data() && f.type() == Wire.OPEN) {
                FakeBotServer.Open o = FakeBotServer.Open.of(f);
                if (!s.worlds.contains(o.world())) {
                    c.opened(o.channel(), BotLink.Status.NO_WORLD.ordinal(), 24, 0);
                } else if (o.username().startsWith("Other")) {
                    c.opened(o.channel(), BotLink.Status.NOT_YOURS.ordinal(), 3, 0);
                } else {
                    c.opened(o.channel(), 0, 64, 0);
                    c.data(o.channel(), new byte[] {(byte) (o.world() - 1000)});
                    c.batch(o.world());
                }
            }
        };
    }

    @Test
    void one_link_opens_characters_on_every_world_of_its_jvm() throws Exception {
        try (FakeBotServer s = new FakeBotServer()) {
            s.worlds = List.of(1002, 1003);
            asAJvm(s);
            try (BotLink link = BotLink.connect(s.uri(), SESSION, options())) {
                assertEquals(List.of(1002, 1003), link.welcome().worlds());
                Channel a = link.open(open(1002, "Ann"));
                Channel b = link.open(open(1003, "Bea"));
                assertSame(a.link(), b.link());
                assertEquals(2, a.in().read());
                assertEquals(3, b.in().read());
                assertEquals(1, s.conns.size(), "one link for both worlds");

                BotLink.OpenRefused noWorld =
                        assertThrows(BotLink.OpenRefused.class, () -> link.open(open(1009, "Cy")));
                assertEquals(BotLink.Status.NO_WORLD, noWorld.status());
                assertEquals(24, noWorld.code());
                BotLink.OpenRefused notYours =
                        assertThrows(BotLink.OpenRefused.class, () -> link.open(open(1002, "Other1")));
                assertEquals(BotLink.Status.NOT_YOURS, notYours.status());
                assertEquals(3, notYours.code(), "a socket's invalid credentials");
                assertTrue(link.alive(), "a refused open leaves the link up");
                assertEquals(2, link.load());
            }
        }
    }

    @Test
    void a_pool_opens_every_world_on_its_links() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 1)) {
            s.worlds = List.of(1002, 1003);
            asAJvm(s);
            Channel a = pool.open(open(1002, "Ann"));
            Channel b = pool.open(open(1003, "Bea"));
            assertSame(a.link(), b.link());
            assertEquals(1, pool.links());
        }
    }

    @Test
    void a_session_the_server_rejects_is_error_11_and_no_link() throws Exception {
        try (FakeBotServer s = new FakeBotServer()) {
            IOException e =
                    assertThrows(IOException.class, () -> BotLink.connect(s.uri(), "Zyxwvutsrq9876543210", options()));
            assertTrue(e instanceof BotLink.LinkError l && l.code() == Wire.ERROR_SESSION_REJECTED, String.valueOf(e));
            assertTrue(((BotLink.LinkError) e).refusesEveryLink());
        }
    }

    @Test
    void a_server_of_another_protocol_is_error_2() throws Exception {
        try (FakeBotServer s = new FakeBotServer()) {
            s.protocol = 3;
            IOException e = assertThrows(IOException.class, () -> BotLink.connect(s.uri(), SESSION, options()));
            assertTrue(e instanceof BotLink.LinkError l && l.code() == Wire.ERROR_UNSUPPORTED, String.valueOf(e));
            assertTrue(((BotLink.LinkError) e).refusesEveryLink());
        }
    }

    @Test
    void a_session_revoked_while_a_channel_is_held_stops_its_reopens() throws Exception {
        try (FakeBotServer s = new FakeBotServer();
                LinkPool pool = new LinkPool(s.uri(), SESSION, options(), 1)) {
            asAJvm(s);
            CompletableFuture<IOException> ended = new CompletableFuture<>();
            LinkPool.Managed m = pool.openManaged(open(1002, "Ann"), new LinkPool.Managed.Listener() {
                @Override
                public void reattached(Channel c) {
                    ended.completeExceptionally(new AssertionError("reattached with a revoked session"));
                }

                @Override
                public void ended(Channel.End why, IOException error) {
                    ended.complete(error);
                }
            });
            assertNotNull(m.current());
            s.sessions = java.util.Set.of();
            s.next().drop();
            IOException error = ended.get(10, TimeUnit.SECONDS);
            assertTrue(
                    error instanceof BotLink.LinkError l && l.code() == Wire.ERROR_SESSION_REJECTED,
                    String.valueOf(error));
            assertEquals(2, s.conns.size(), "one reconnect, refused, and no more");
        }
    }
}

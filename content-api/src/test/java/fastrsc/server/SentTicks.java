package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * The tick of each of a player's flushes, with its bytes, taken on the game thread as the tick sends them (the outbox's
 * {@code tap}): what a client reads is stamped by the tick that sent it, however late the test's thread sees it.
 */
public final class SentTicks {

    private record Sent(long tick, String text) {}

    private final List<Sent> sent = new ArrayList<>();

    private SentTicks() {}

    /** The flushes of {@code name}'s player from now on. */
    public static SentTicks of(ContentLiveWorld live, String name) throws Exception {
        SentTicks s = new SentTicks();
        live.call(world -> {
            world.onlinePlayer.apply(Logins.usernameToHash(name)).out.tap = (bytes, n) -> {
                synchronized (s.sent) {
                    s.sent.add(new Sent(world.tick(), new String(bytes, 0, n, StandardCharsets.ISO_8859_1)));
                }
            };
            return null;
        });
        return s;
    }

    /** The tick that sent the {@code n}th {@code text}, waiting up to a minute for it. */
    public long tickOf(String text, int n) throws Exception {
        long deadline = System.nanoTime() + 60_000_000_000L;
        while (true) {
            synchronized (sent) {
                int seen = 0;
                for (Sent s : sent) {
                    for (int at = s.text().indexOf(text); at >= 0; at = s.text().indexOf(text, at + 1)) {
                        if (++seen == n) {
                            return s.tick();
                        }
                    }
                }
            }
            assertTrue(System.nanoTime() < deadline, "timed out waiting: " + text + " #" + n);
            Thread.sleep(5);
        }
    }

    /** The tick that sent the first {@code text}. */
    public long tickOf(String text) throws Exception {
        return tickOf(text, 1);
    }
}

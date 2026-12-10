package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.map.MapToken;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestMapLink;
import fastrsc.server.social.MapSession;
import java.io.Writer;
import java.net.ServerSocket;
import java.net.URI;
import java.net.http.HttpClient;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.json.JsonMapper;

/**
 * A website session's end and a change of what its map tokens name reach a running world's map links at once
 * (docs/2026-11-24-world-map.md §7.2): the bus's news, written as the session ends or the user's rank changes, ends the
 * links its tokens signed in within a few ticks, and the world refuses those tokens from then. Needs {@code
 * -Dfastrsc.dataRoot}.
 * A deliberate deviation (design §2, D-map-link).
 */
class MapSessionsEngineTest {

    /** How soon a link ends once the news is written: the bus read once a tick, and the ERROR's way to the page. */
    private static final long PROMPTLY_MS = 5_000;

    private static int freePort() throws Exception {
        try (ServerSocket s = new ServerSocket(0)) {
            return s.getLocalPort();
        }
    }

    private static String token(Deployment.MapTokenKey k, String session, long checkedMs) {
        MapToken t = new MapToken(Fixtures.RADIUM, MapToken.Audience.OWNER, "tester", List.of(), -1, false, false, false, List.of(),
                MapSession.key(session), checkedMs, System.currentTimeMillis() / 1000 + 60);
        return MapToken.sign(t, k.id(), k.secret(), JsonMapper.builder().build());
    }

    private static TestMapLink link(HttpClient http, int port, String token) throws Exception {
        TestMapLink l = new TestMapLink(http, URI.create("ws://127.0.0.1:" + port + "/ws/radium-1"));
        l.hello(token);
        assertEquals(BotWire.WELCOME, l.next().type(), "welcomed");
        return l;
    }

    /** {@code l}'s ERROR code, and that it came within {@link #PROMPTLY_MS} of {@code fromNanos}. */
    private static long ended(TestMapLink l, long fromNanos, String why) throws Exception {
        long code = l.error();
        long ms = (System.nanoTime() - fromNanos) / 1_000_000;
        assertTrue(ms < PROMPTLY_MS, why + ": the link ended " + ms + " ms after");
        return code;
    }

    @Test
    void a_sessions_end_and_a_rank_change_end_its_map_links_at_once(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment");
        }
        int port = freePort();
        HttpClient http = HttpClient.newHttpClient();
        try (Worlds _ = Worlds.boot(Deployed.config(url, root, dir, Map.of("fastrsc_websocket", "true",
                        "fastrsc_websocket_port", Integer.toString(port), "fastrsc_websocket_name", "radium-1"), 1));
                Operator op = Operator.open(config, dir)) {
            Accounts accounts = op.accounts();
            Users users = accounts.users();
            Deployment.MapTokenKey key = op.deployment().mapTokenKey();
            Users.SignedIn in = users.signIn(new Users.Proved("discord", "123456789", "tester", "Tester", ""));

            Accounts.MapSession site = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            String signed = token(key, site.id(), System.currentTimeMillis());
            try (TestMapLink l = link(http, port, signed);
                    TestMapLink other = link(http, port, token(key, "another session", System.currentTimeMillis()))) {
                long at = System.nanoTime();
                accounts.mapLogout(site.id(), "logout");
                assertEquals(BotWire.SESSION_REJECTED, ended(l, at, "a logout"));
                TestMapLink again = new TestMapLink(http, URI.create("ws://127.0.0.1:" + port + "/ws/radium-1"));
                again.hello(signed);
                assertEquals(BotWire.SESSION_REJECTED, again.error(), "its token refused from then");
                again.close();
                other.control(TestMapLink.WATCH, new BotWire.Out(4).uv(1));
                other.frame();
            }

            Accounts.MapSession next = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            try (TestMapLink l = link(http, port, token(key, next.id(), System.currentTimeMillis() - 5_000))) {
                long at = System.nanoTime();
                users.setRank(in.user(), "Moderator", false);
                assertEquals(BotWire.SESSION_REJECTED, ended(l, at, "a rank change"));
            }
            try (TestMapLink l = link(http, port, token(key, next.id(), System.currentTimeMillis()))) {
                long at = System.nanoTime();
                accounts.logoutUser(in.user(), "log out everywhere");
                assertEquals(BotWire.SESSION_REJECTED, ended(l, at, "a logout everywhere"));
            }
        }
    }
}

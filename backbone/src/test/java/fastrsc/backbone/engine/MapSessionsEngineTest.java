package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.embeddedpg.HeldPort;
import fastrsc.map.MapToken;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestMapLink;
import fastrsc.server.social.MapSession;
import java.io.Writer;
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
 * links its tokens signed in, by that news and not by their tokens lapsing, and the world refuses those tokens from then. Needs {@code
 * -Dfastrsc.dataRoot}.
 * A deliberate deviation (design §2, D-map-link).
 */
class MapSessionsEngineTest {

    /** The ERROR of a link whose session ended, and of one whose session changed: the news's, not a lapsed token's. */
    private static final String SIGNED_OUT = BotWire.SESSION_REJECTED + " signed out: ask the website for another token";
    private static final String CHANGED = BotWire.SESSION_REJECTED + " your sign-in changed: ask the website for another token";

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

    @Test
    void a_sessions_end_and_a_rank_change_end_its_map_links_at_once(@TempDir Path dir) throws Exception {
        Path root = Deployed.dataRoot();
        String url = Pg.fresh();
        Path config = dir.resolve("tools.properties");
        try (Writer w = Files.newBufferedWriter(config)) {
            Deployed.properties(url, root, dir, 1).store(w, "the deployment");
        }
        int port = HeldPort.forTheJvm();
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
                accounts.mapLogout(site.id(), "logout");
                assertEquals(SIGNED_OUT, l.errorText(), "a logout");
                TestMapLink again = new TestMapLink(http, URI.create("ws://127.0.0.1:" + port + "/ws/radium-1"));
                again.hello(signed);
                assertEquals(BotWire.SESSION_REJECTED, again.error(), "its token refused from then");
                again.close();
                other.control(TestMapLink.WATCH, new BotWire.Out(4).uv(1));
                other.frame();
            }

            Accounts.MapSession next = accounts.userLogin(in.user(), in.login(), "10.0.0.1", "", Accounts.MapPolicy.of(true));
            try (TestMapLink l = link(http, port, token(key, next.id(), System.currentTimeMillis() - 5_000))) {
                users.setRank(in.user(), "Moderator", false);
                assertEquals(CHANGED, l.errorText(), "a rank change");
            }
            try (TestMapLink l = link(http, port, token(key, next.id(), System.currentTimeMillis()))) {
                accounts.logoutUser(in.user(), "log out everywhere");
                assertEquals(SIGNED_OUT, l.errorText(), "a logout everywhere");
            }
        }
    }
}

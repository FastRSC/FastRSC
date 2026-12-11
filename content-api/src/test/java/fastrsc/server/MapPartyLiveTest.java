package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.map.MapToken;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.TestMapLink;
import java.net.ServerSocket;
import java.net.URI;
import java.net.http.HttpClient;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.json.JsonMapper;

/**
 * A party made, joined and left as the map's page sends it (docs/2026-12-09-map-client.md §13.4): each command the bytes
 * of the page's golden fixture (web/frontend/src/world/play/commands.golden.json), the leader's from its custom client,
 * the member's through the session the map started. A deliberate deviation (design §2, D-map-control).
 */
class MapPartyLiveTest {

    private static final Path GOLDEN = Path.of("..", "web", "frontend", "src", "world", "play", "commands.golden.json");
    private static final byte[] KEY = "k".repeat(32).getBytes(StandardCharsets.US_ASCII);

    private static int freePort() throws Exception {
        try (ServerSocket s = new ServerSocket(0)) {
            return s.getLocalPort();
        }
    }

    /** The bytes of the fixture's case of that name. */
    private static byte[] golden(String name) throws Exception {
        String json = Files.readString(GOLDEN);
        Matcher m = Pattern.compile("\"name\": \"" + Pattern.quote(name) + "\",.*?\"hex\": \"([0-9a-f]+)\"", Pattern.DOTALL).matcher(json);
        assertTrue(m.find(), "the fixture's case " + name);
        return HexFormat.of().parseHex(m.group(1));
    }

    @Test
    void a_member_the_map_plays_accepts_the_leaders_invitation_and_leaves(@TempDir Path dir) throws Exception {
        int endpoint = freePort();
        Map<String, String> overrides = Map.of("fastrsc_websocket", "true", "fastrsc_websocket_port", Integer.toString(endpoint),
                "fastrsc_websocket_name", "content-1", "bot_transport_port", Integer.toString(freePort()), "enforce_custom_client_version",
                "false", "want_parties", "true");
        List<String> key = List.of("INSERT INTO map_token_keys (secret) VALUES (decode('" + HexFormat.of().formatHex(KEY) + "', 'hex'))");
        try (ContentLiveWorld live = ContentLiveWorld.bootAfter(dir, "uranium.conf", overrides, key,
                new ContentLiveWorld.Character("Leader", 10, 120, 648), new ContentLiveWorld.Character("Partner", 0, 121, 648));
                ContentLiveWorld.Client leader = live.logIn("Leader")) {
            long now = System.currentTimeMillis();
            String token = MapToken.sign(new MapToken("world", MapToken.Audience.OWNER, "partner-user", List.of("Partner"), -1, false,
                    false, false, List.of(), List.of("Partner"), "s-one", now, now / 1000 + 100), 1, KEY, JsonMapper.builder().build());
            try (TestMapLink l = new TestMapLink(HttpClient.newHttpClient(), URI.create("ws://127.0.0.1:" + endpoint + "/ws/content-1"))) {
                l.hello(token);
                assertEquals(BotWire.WELCOME, l.next().type());
                l.controlOf(0, 1, "Partner");
                TestMapLink.Controlled granted = l.controlled();
                assertEquals(0, granted.state(), "the map's session of Partner: " + granted);
                ContentLiveWorld.waitFor(() -> live.of("Partner", p -> true) != null, "Partner in the world");
                live.ticks(2);

                leader.sendTogether(golden("party create: the name and tag, which the create option reads none of"));
                ContentLiveWorld.waitFor(() -> live.of("Leader", p -> p.party != null), "the leader's party made");
                leader.sendTogether(golden("party invite by name"));
                ContentLiveWorld.waitFor(() -> live.of("Partner", p -> p.partyInvite != null), "Partner invited");

                l.command(0, golden("party accept"));
                ContentLiveWorld.waitFor(() -> live.call(world -> {
                    Player partner = world.onlinePlayer.apply(Logins.usernameToHash("Partner"));
                    Player lead = world.onlinePlayer.apply(Logins.usernameToHash("Leader"));
                    return partner.party != null && partner.party == lead.party;
                }), "Partner in the leader's party");
                assertEquals(2, (int) live.of("Leader", p -> p.party.members.size()));

                l.command(0, golden("party leave: the command"));
                ContentLiveWorld.waitFor(() -> live.of("Partner", p -> p.party == null), "Partner out of the party");
                assertEquals(1, (int) live.of("Leader", p -> p.party.members.size()), "the leader's party left with its leader");
            }
        }
    }
}

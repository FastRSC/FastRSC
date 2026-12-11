package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.map.MapToken;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.CustomPackets;
import fastrsc.server.net.TestMapLink;
import java.net.ServerSocket;
import java.net.URI;
import java.net.http.HttpClient;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import tools.jackson.databind.json.JsonMapper;

/**
 * Play from the map of what content runs (docs/2026-11-24-world-map.md §7.8): a session the map started eats and sleeps,
 * its sleep word entered as its client would. A deliberate deviation (design §2, D-map-control).
 */
class MapPlayContentLiveTest {

    private static final int BREAD = 138;
    private static final int SLEEPING_BAG = 1263;
    private static final byte[] KEY = "k".repeat(32).getBytes(StandardCharsets.US_ASCII);

    private static int freePort() throws Exception {
        try (ServerSocket s = new ServerSocket(0)) {
            return s.getLocalPort();
        }
    }

    private static int slot(Player p, int id) {
        for (int i = 0; i < p.inventory.size(); i++) {
            if (p.inventory.get(i).id == id) {
                return i;
            }
        }
        return -1;
    }

    @Test
    void a_session_the_map_started_eats_and_sleeps(@TempDir Path dir) throws Exception {
        int endpoint = freePort();
        Map<String, String> overrides = Map.of("fastrsc_websocket", "true", "fastrsc_websocket_port", Integer.toString(endpoint),
                "fastrsc_websocket_name", "content-1", "bot_transport_port", Integer.toString(freePort()), "enforce_custom_client_version",
                "false");
        List<String> key = List.of("INSERT INTO map_token_keys (secret) VALUES (decode('" + HexFormat.of().formatHex(KEY) + "', 'hex'))");
        try (ContentLiveWorld live = ContentLiveWorld.bootAfter(dir, "uranium.conf", overrides, key,
                new ContentLiveWorld.Character("Eater", 0, 120, 648))) {
            long now = System.currentTimeMillis();
            String token = MapToken.sign(new MapToken("world", MapToken.Audience.OWNER, "eater-user", List.of("Eater"), -1, false, false,
                    false, List.of(), List.of("Eater"), "s-one", now, now / 1000 + 100), 1, KEY, JsonMapper.builder().build());
            try (TestMapLink l = new TestMapLink(HttpClient.newHttpClient(), URI.create("ws://127.0.0.1:" + endpoint + "/ws/content-1"))) {
                l.hello(token);
                assertEquals(BotWire.WELCOME, l.next().type());
                l.controlOf(0, 1, "Eater");
                TestMapLink.Controlled granted = l.controlled();
                assertEquals(0, granted.id());
                assertEquals(0, granted.state(), "the map's session of Eater: " + granted);
                ContentLiveWorld.waitFor(() -> live.of("Eater", p -> true) != null, "Eater in the world");

                live.of("Eater", p -> {
                    p.inventory.add(new Item(BREAD, 1, false, false));
                    p.inventory.add(new Item(SLEEPING_BAG, 1, false, false));
                    p.level[3] = Math.max(1, p.maxLevel[3] - 3);
                    return null;
                });
                live.ticks(2);
                l.command(0, CustomPackets.of().itemCommand(live.of("Eater", p -> slot(p, BREAD))).bytes());
                ContentLiveWorld.waitFor(() -> live.of("Eater", p -> slot(p, BREAD) < 0), "the bread eaten");

                live.ticks(3);
                l.command(0, CustomPackets.of().itemCommand(live.of("Eater", p -> slot(p, SLEEPING_BAG))).bytes());
                ContentLiveWorld.waitFor(() -> live.of("Eater", p -> p.sleeping && p.sleepword != null), "asleep, a word drawn");
                live.ticks(2);
                l.command(0, CustomPackets.of().sleepword(live.of("Eater", p -> p.sleepword)).bytes());
                ContentLiveWorld.waitFor(() -> live.of("Eater", p -> !p.sleeping), "woken by its word");
            }
        }
    }
}

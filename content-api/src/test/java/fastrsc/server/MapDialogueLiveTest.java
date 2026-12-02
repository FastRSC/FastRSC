package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import fastrsc.server.protocol.ChatCipher;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CopyOnWriteArrayList;
import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The world feed marks where each line over a head came from, on a live Uranium world over sockets: a line typed in
 * public chat (ChatHandler.java:55-73) is not the feed's dialogue, and is the one line its chat carries; Morgan's
 * lines (Functions.java:657-678) and the player's side of the talk (Functions.java:292-312) are dialogue, and none of
 * them is chat. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class MapDialogueLiveTest {

    private static final String TOKEN = "map-dialogue-live-test-token-0123456789";
    /** {@code NpcId.MORGAN}. */
    private static final int MORGAN = 97;
    /** {@code Quests.VAMPIRE_SLAYER}. */
    private static final int VAMPIRE_SLAYER = 14;
    /** The feed's columns and flags ({@code WorldFeed}). */
    private static final int ID = 1;
    private static final int NAME = 4;
    private static final int MSG = 14;
    private static final int FLAGS = 18;
    private static final int DIALOGUE = 8;

    /** A line over a head as the feed's frames left its row: whose, the line, its flags. */
    private record Line(String who, String text, int flags) {}

    @Test
    void theFeedMarksDialogueAndCarriesOnlyTypedLinesAsChat(@TempDir Path dir) throws Exception {
        Path token = Files.writeString(dir.resolve("token"), TOKEN + "\n");
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of("world_feed", "127.0.0.1:0", "world_feed_token_file",
                token.toString()), new ContentLiveWorld.Character("hunter", 10, 120, 648),
                new ContentLiveWorld.Character("seller", 10, 122, 648))) {
            try (ContentLiveWorld.Client hunter = live.logIn("hunter"); ContentLiveWorld.Client seller = live.logIn("seller")) {
                live.of("hunter", p -> {
                    p.setQuestStage(VAMPIRE_SLAYER, 0);
                    return null;
                });
                int[] npc = live.besideNpc("hunter", MORGAN);
                assertNotNull(npc, "Morgan with a free tile beside him");
                live.ticks(3);
                List<Line> lines = new CopyOnWriteArrayList<>();
                List<JSONObject> chat = new CopyOnWriteArrayList<>();
                HttpURLConnection c = (HttpURLConnection) URI.create("http://127.0.0.1:" + live.worldFeedPort() + "/v1/feed?format=ndjson")
                        .toURL().openConnection();
                c.setRequestProperty("Authorization", "Bearer " + TOKEN);
                c.setReadTimeout(15_000);
                Thread reader = Thread.ofVirtual().start(() -> read(c, lines, chat));
                try {
                    live.ticks(2);
                    hunter.send(153, ByteBuffer.allocate(2).putShort((short) npc[0]).array());
                    seller.send(216, ChatCipher.encode("selling lobsters"));
                    ContentLiveWorld.waitFor(() -> hunter.text().contains("We need someone to get rid of him once and for good"),
                            "Morgan's last line");
                    live.ticks(3);
                    ContentLiveWorld.waitFor(() -> lines.stream().anyMatch(l -> l.text().startsWith("We need someone")), "the feed's line");
                } finally {
                    c.disconnect();
                    reader.interrupt();
                }
                Map<String, Integer> flags = new HashMap<>();
                for (Line l : lines) {
                    flags.put(l.who() + ": " + l.text(), l.flags() & DIALOGUE);
                }
                assertEquals(0, flags.get("seller: Selling lobsters"), "typed in public chat: " + flags);
                assertEquals(DIALOGUE, flags.get("hunter: What's the problem?"), "the player's side of the talk: " + flags);
                assertEquals(DIALOGUE, flags.get("npc 97: Please please help us, bold hero"), "Morgan's line: " + flags);
                assertEquals(DIALOGUE, flags.get("npc 97: Our little village has been dreadfully ravaged by an evil vampire"), flags.toString());
                List<String> said = new ArrayList<>();
                for (JSONObject line : chat) {
                    said.add(line.getString("k") + " " + line.getString("f") + " " + line.getString("m"));
                }
                assertEquals(List.of("public seller Selling lobsters"), said, "the chat: the typed line alone");
            }
            String log = live.log();
            assertFalse(log.contains("plugin threw") || log.contains("exception in server tick") || log.contains("world feed: a sample"), log);
        }
    }

    /** Reads the feed's JSON frames, keeping each row as it stands, and records each line over a head when it comes. */
    private static void read(HttpURLConnection c, List<Line> lines, List<JSONObject> chat) {
        Map<String, Map<Long, JSONArray>> rows = new HashMap<>();
        try (BufferedReader in = new BufferedReader(new InputStreamReader(c.getInputStream(), StandardCharsets.UTF_8))) {
            for (String f; (f = in.readLine()) != null; ) {
                JSONObject frame = new JSONObject(f);
                if (!frame.getString("e").equals("tick")) {
                    continue;
                }
                JSONObject d = frame.getJSONObject("d");
                long tick = d.getLong("tick");
                for (String cls : List.of("players", "npcs")) {
                    Map<Long, JSONArray> pool = rows.computeIfAbsent(cls, k -> new HashMap<>());
                    if (d.optBoolean("full")) {
                        pool.clear();
                    }
                    JSONObject delta = d.optJSONObject(cls);
                    if (delta == null) {
                        continue;
                    }
                    List<Long> touched = new ArrayList<>();
                    JSONArray u = delta.optJSONArray("u");
                    for (int i = 0; u != null && i < u.length(); i++) {
                        pool.put(u.getJSONArray(i).getLong(0), u.getJSONArray(i));
                        touched.add(u.getJSONArray(i).getLong(0));
                    }
                    JSONArray p = delta.optJSONArray("p");
                    for (int i = 0; p != null && i < p.length(); i++) {
                        JSONArray patch = p.getJSONArray(i);
                        JSONArray row = pool.get(patch.getLong(0));
                        for (int k = 1; k + 1 < patch.length(); k += 2) {
                            row.put(patch.getInt(k), patch.get(k + 1));
                        }
                        touched.add(patch.getLong(0));
                    }
                    for (long key : touched) {
                        JSONArray row = pool.get(key);
                        if (row.length() > MSG + 1 && !row.isNull(MSG) && row.optLong(MSG + 1) == tick) {
                            String who = cls.equals("players") ? row.getString(NAME) : "npc " + row.getLong(ID);
                            int fl = row.length() > FLAGS && !row.isNull(FLAGS) ? row.getInt(FLAGS) : 0;
                            lines.add(new Line(who, row.getString(MSG), fl));
                        }
                    }
                }
                JSONArray said = d.optJSONArray("chat");
                for (int i = 0; said != null && i < said.length(); i++) {
                    chat.add(said.getJSONObject(i));
                }
            }
        } catch (java.io.IOException e) {
            // The test is done with the feed.
        }
    }
}

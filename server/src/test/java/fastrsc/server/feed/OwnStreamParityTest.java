package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.view.ViewJson;
import fastrsc.server.view.ViewSeed;
import fastrsc.world.spawn.SceneryLoc;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * What an owner's page shows of its characters through their streams (docs/2026-11-24-world-map.md §7.5) against what
 * the owner layer the streams replace showed them: the scenario of that layer's tests, two characters owned, one in
 * Lumbridge beside a player owned by nobody here and one in the wilderness among players near and far, one opted out of
 * the public map, an NPC within its view and one beyond, a ground item its own and one beyond, a tree and a door in its
 * cells and a tree beyond. Each tick's expectations come from the server's own state, as the layer took them: the players
 * each character's view holds with their names and combat levels, the NPCs, items, scenery and boundaries it holds, the
 * lines it was sent over heads and into its chat box, the bubbles, hits, projectiles between mobs it holds and the
 * teleport bubbles it was sent. The streams, one file per view encoding (and 115's words), go to
 * web/frontend/src/world/own/parity/, which the page's parity.test.ts decodes and draws as the page does; a file that
 * differs from what the server writes now is written afresh and the test fails.
 * A deliberate deviation (design §2, D-map-link).
 */
class OwnStreamParityTest {

    static final Path PARITY = Path.of("..", "web", "frontend", "src", "world", "own", "parity");
    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** A family's file and the version its characters' clients are: each view encoding, and 115's words. */
    private record Family(String file, int version) {}

    private static final List<Family> FAMILIES = List.of(new Family("custom", 10010), new Family("r38", 38),
            new Family("r115", 115), new Family("r203", 203), new Family("r235", 235));

    private static final int NPC_ID = 11;
    private static final int COINS = 10;
    private static final int TREE = 1;
    private static final int DOOR = 2;

    @Test
    void theParityStreamsAreWhatTheServerWrites() throws Exception {
        List<String> stale = new ArrayList<>();
        for (Family f : FAMILIES) {
            String json = MAPPER.writerWithDefaultPrettyPrinter().writeValueAsString(scenario(f.version())) + "\n";
            Path file = PARITY.resolve(f.file() + ".json");
            String was = Files.exists(file) ? Files.readString(file) : null;
            if (!json.equals(was)) {
                Files.createDirectories(PARITY);
                Files.writeString(file, json, StandardCharsets.UTF_8);
                stale.add(f.file());
            }
        }
        assertTrue(stale.isEmpty(), "stale parity streams, written afresh: " + stale
                + "; fetch them (tools/checks/gh-check full --fetch web/frontend/src/world/own/parity :server:test --tests "
                + getClass().getName() + ")");
    }

    private static Map<String, Object> scenario(int version) throws IOException {
        TapWorld w = new TapWorld("uranium.conf");
        try {
            Player owner = w.join("Owner", 1, 130, 652, version);
            w.join("Townie", 2, 133, 652, 10010);
            Player wildling = w.join("Wildling", 3, 218, 380, version);
            Player near = w.join("Near", 4, 224, 386, 10010);
            Player far = w.join("Far", 5, 260, 380, 10010);
            w.join("Shy", 6, 220, 380, 10010);
            Npc skeleton = w.npc(1, NPC_ID, 214, 376);
            w.npc(2, NPC_ID, 238, 376);
            w.world.placeItem(COINS, 3, false, wildling, 222, 382);
            w.world.placeItem(COINS, 4, false, null, 262, 384);
            w.world.sceneryChanges.register(new SceneryLoc(TREE, 219, 381, 0, 0));
            w.world.sceneryChanges.register(new SceneryLoc(TREE, 260, 381, 0, 0));
            w.world.sceneryChanges.register(new SceneryLoc(DOOR, 221, 383, 0, 1));
            List<Player> characters = List.of(owner, wildling);
            Map<Player, ByteArrayOutputStream> tapped = new LinkedHashMap<>();
            for (Player c : characters) {
                ByteArrayOutputStream b = new ByteArrayOutputStream();
                c.out.tap = (bytes, n) -> b.write(bytes, 0, n);
                tapped.put(c, b);
            }
            w.update();
            Map<String, Object> out = new LinkedHashMap<>();
            out.put("version", version);
            out.put("family", owner.profile.family().name());
            out.put("npcNames", obj(String.valueOf(NPC_ID), w.world.image.definitions().npc(NPC_ID).name()));
            out.put("absent", obj("npcs", List.of(List.of(238, 376)), "items", List.of(List.of(262, 384, COINS)),
                    "scenery", List.of(List.of(260, 381, TREE))));
            List<Object> seeds = new ArrayList<>();
            for (Player c : characters) {
                seeds.add(Base64.getEncoder().encodeToString(ViewSeed.of(w.world, c, w.state.apply(c))));
            }
            out.put("seeds", seeds);
            out.put("seedExpect", expect(w, characters, List.of()));
            w.cleanup();
            boolean bubbles = Codecs.streamLayout(owner.profile.family()).opcodes()[11] != 255;
            List<Object> ticks = new ArrayList<>();
            for (int t = 1; t <= 4; t++) {
                List<int[]> teleports = new ArrayList<>();
                switch (t) {
                    case 1 -> {
                        near.chat = Mob.ChatLine.typed("hello", null, false);
                        far.chat = Mob.ChatLine.typed("alone", null, false);
                        skeleton.chat = Mob.ChatLine.said("Grr", wildling);
                        near.damageUpdate = 2;
                        near.actionBubble = 10;
                        near.projectile = new Mob.Projectile(skeleton, 1);
                        teleports.add(new int[] {0, 220, 382});
                    }
                    case 2 -> {
                        wildling.chat = Mob.ChatLine.said("Lets go", skeleton);
                        wildling.pluginChat = true;
                        skeleton.projectile = new Mob.Projectile(wildling, 2);
                    }
                    case 3 -> {
                        w.step(near, 224, 400, 4);
                        near.teleporting = true;
                        w.step(far, 230, 380, 6);
                        far.teleporting = true;
                    }
                    case 4 -> {
                        // Far's look follows its coming into view.
                    }
                    default -> throw new IllegalStateException("tick " + t);
                }
                tapped.values().forEach(ByteArrayOutputStream::reset);
                for (int[] b : teleports) {
                    wildling.send(new Outbound.TeleBubble(b[0] == 1, b[1] - wildling.x, b[2] - wildling.y));
                }
                w.update();
                Map<String, Object> tick = new LinkedHashMap<>();
                List<Object> bytes = new ArrayList<>();
                for (ByteArrayOutputStream b : tapped.values()) {
                    bytes.add(Base64.getEncoder().encodeToString(b.toByteArray()));
                }
                tick.put("bytes", bytes);
                List<Object> shownTeleports = new ArrayList<>();
                if (bubbles) {
                    for (int[] b : teleports) {
                        shownTeleports.add(obj("x", b[1], "z", b[2], "kind", b[0]));
                    }
                }
                tick.put("expect", expect(w, characters, shownTeleports));
                ticks.add(tick);
                w.cleanup();
            }
            out.put("ticks", ticks);
            return out;
        } finally {
            w.taps.close();
        }
    }

    /**
     * What the owner layer showed of {@code characters} after the update phase, from the server's state: each one's view
     * as {@link ViewJson} reads it, its mobs' combat levels, and the tick's lines, bubbles, hits and projectiles among
     * the mobs it holds.
     */
    @SuppressWarnings("unchecked")
    private static Map<String, Object> expect(TapWorld w, List<Player> characters, List<Object> teleports) {
        Map<String, Map<String, Object>> players = new LinkedHashMap<>();
        Set<List<Object>> npcs = new LinkedHashSet<>();
        Set<List<Object>> items = new LinkedHashSet<>();
        Set<List<Object>> scenery = new LinkedHashSet<>();
        Set<List<Object>> boundaries = new LinkedHashSet<>();
        List<Object> said = new ArrayList<>();
        List<Object> npcSaid = new ArrayList<>();
        List<Object> box = new ArrayList<>();
        List<Object> actionBubbles = new ArrayList<>();
        List<Object> hits = new ArrayList<>();
        List<Object> shots = new ArrayList<>();
        Set<Object> seenPlayers = new LinkedHashSet<>();
        Set<Object> seenNpcs = new LinkedHashSet<>();
        for (Player c : characters) {
            Map<String, Object> view = ViewJson.of(c);
            List<Player> held = new ArrayList<>(List.of(c));
            for (Map<String, Object> e : (List<Map<String, Object>>) view.get("players")) {
                int index = ((List<Integer>) e.get("at")).getFirst();
                if (e.get("name") != null) {
                    held.add(w.players.stream().filter(p -> p.index == index).findFirst().orElseThrow());
                }
            }
            List<Npc> heldNpcs = new ArrayList<>();
            for (List<Integer> n : (List<List<Integer>>) view.get("npcs")) {
                Npc npc = npcAt(w, n.get(1), n.get(2));
                heldNpcs.add(npc);
                npcs.add(List.of(n.get(1), n.get(2), n.get(4)));
            }
            ((List<List<Integer>>) view.get("items")).forEach(i -> items.add(List.copyOf(i)));
            ((List<List<Integer>>) view.get("scenery")).forEach(s -> scenery.add(List.of(s.get(0), s.get(1), s.get(2))));
            ((List<List<Integer>>) view.get("boundaries")).forEach(b -> boundaries.add(List.copyOf(b)));
            for (Player p : held) {
                players.putIfAbsent(p.username, obj("name", p.username, "x", p.x, "y", p.y, "combat",
                        fastrsc.server.view.ViewUpdater.combatLevel(w.world, p)));
                boolean first = seenPlayers.add(p.username);
                if (p.chat != null) {
                    String text = OwnStreamGoldenTest.shown(c, true, p.chat.message());
                    if (first) {
                        said.add(obj("name", p.username, "text", text));
                    }
                    if (p.chat.recipient() == null) {
                        box.add(obj("kind", "public", "from", p.username, "text", text));
                    } else if (p == c) {
                        box.add(obj("kind", "quest", "from", p.username, "text", text));
                    }
                }
                if (first && p.actionBubble >= 0) {
                    actionBubbles.add(obj("name", p.username, "id", p.actionBubble));
                }
                if (first && p.damageUpdate != Mob.NO_DAMAGE) {
                    hits.add(obj("name", p.username, "dmg", p.damageUpdate, "hp", p.level[3], "max", p.maxLevel[3]));
                }
                if (p.projectile != null && holds(held, heldNpcs, p.projectile.victim())) {
                    shots.add(obj("from", label(p), "to", label(p.projectile.victim()), "sprite", p.projectile.type()));
                }
            }
            for (Npc n : heldNpcs) {
                boolean first = seenNpcs.add(List.of(n.x, n.y));
                if (n.chat != null) {
                    String text = OwnStreamGoldenTest.shown(c, false, n.chat.message());
                    if (first) {
                        npcSaid.add(obj("x", n.x, "y", n.y, "text", text));
                    }
                    if (n.chat.recipient() == c) {
                        box.add(obj("kind", "quest", "from", n.def.name(), "text", text));
                    }
                }
                if (n.projectile != null && c.profile.family() == fastrsc.server.protocol.ClientProfile.Family.CUSTOM
                        && holds(held, heldNpcs, n.projectile.victim())) {
                    shots.add(obj("from", label(n), "to", label(n.projectile.victim()), "sprite", n.projectile.type()));
                }
            }
        }
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("players", List.copyOf(players.values()));
        out.put("npcs", List.copyOf(npcs));
        out.put("items", List.copyOf(items));
        out.put("scenery", List.copyOf(scenery));
        out.put("boundaries", List.copyOf(boundaries));
        out.put("said", said);
        out.put("npcSaid", npcSaid);
        out.put("box", box);
        out.put("bubbles", actionBubbles);
        out.put("hits", hits);
        out.put("shots", shots);
        out.put("teleports", teleports);
        return out;
    }

    /** An object of {@code keysAndValues}' pairs, in their order, as the file holds it. */
    private static Map<String, Object> obj(Object... keysAndValues) {
        Map<String, Object> out = new LinkedHashMap<>();
        for (int i = 0; i < keysAndValues.length; i += 2) {
            out.put((String) keysAndValues[i], keysAndValues[i + 1]);
        }
        return out;
    }

    private static Npc npcAt(TapWorld w, int x, int y) {
        for (Npc n : w.world.npcs) {
            if (n != null && n.x == x && n.y == y) {
                return n;
            }
        }
        throw new AssertionError("no NPC at " + x + "," + y);
    }

    private static boolean holds(List<Player> players, List<Npc> npcs, Mob m) {
        return m instanceof Npc n ? npcs.contains(n) : players.contains((Player) m);
    }

    /** A projectile's end as the page's test names it: a player's name, or {@code npc:<x>,<y>}. */
    private static String label(Mob m) {
        return m instanceof Player p ? p.username : "npc:" + m.x + "," + m.y;
    }
}

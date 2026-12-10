package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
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
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The owner streams' golden files (docs/2026-11-24-world-map.md §7.5), which the page's decoders are tested against
 * (web/frontend/src/world/own/golden.test.ts): per family, a character's seed and a few ticks of what its outbox handed
 * its connection, with its view after each tick and what the tick's updates said. The world is driven as the game
 * thread drives one: players and an NPC moving, speaking and hit, items dropped and taken, scenery and a door changed,
 * a teleport out of view and back. A file that differs from what the server writes now is written afresh and the test
 * fails: the page's test then reads the new one. A deliberate deviation (design §2, D-map-link).
 */
class OwnStreamGoldenTest {

    static final Path GOLDEN = Path.of("..", "web", "frontend", "src", "world", "own", "golden");
    private static final ObjectMapper MAPPER = JsonMapper.builder().build();

    /** A family's file and the version its character's client is. */
    private record Family(String file, int version) {}

    private static final List<Family> FAMILIES = List.of(new Family("custom", 10010), new Family("r38", 38),
            new Family("r69", 69), new Family("r115", 115), new Family("r140", 140), new Family("r177", 177),
            new Family("r196", 196), new Family("r203", 203), new Family("r235", 235));

    private static final int MAN = 11;
    private static final int COINS = 10;

    @Test
    void theGoldenStreamsAreWhatTheServerWrites() throws Exception {
        List<String> stale = new ArrayList<>();
        for (Family f : FAMILIES) {
            String json = MAPPER.writerWithDefaultPrettyPrinter().writeValueAsString(stream(f.version())) + "\n";
            Path file = GOLDEN.resolve(f.file() + ".json");
            String was = Files.exists(file) ? Files.readString(file) : null;
            if (!json.equals(was)) {
                Files.createDirectories(GOLDEN);
                Files.writeString(file, json, StandardCharsets.UTF_8);
                stale.add(f.file());
            }
        }
        assertTrue(stale.isEmpty(), "stale golden streams, written afresh: " + stale
                + "; fetch them (tools/checks/gh-check run --fetch web/frontend/src/world/own/golden :server:test --tests "
                + getClass().getName() + ")");
    }

    /** The scenario's stream for a client of {@code version}. */
    private static Map<String, Object> stream(int version) throws IOException {
        TapWorld w = new TapWorld("uranium.conf");
        try {
            Player owner = w.join("Owner", 1, 120, 648, version);
            Player pal = w.join("Pal", 2, 122, 649, 10010);
            Player wren = w.join("Wren", 3, 118, 650, 203);
            Npc man = w.npc(5, MAN, 124, 648);
            w.world.sceneryChanges.register(new SceneryLoc(1, 123, 650, 0, 0));
            WorldObject rock = w.world.sceneryChanges.register(new SceneryLoc(3, 125, 645, 2, 0));
            WorldObject door = w.world.sceneryChanges.register(new SceneryLoc(2, 121, 652, 0, 1));
            w.world.sceneryChanges.register(new SceneryLoc(1, 117, 649, 1, 1));
            GroundItem coins = w.world.placeItem(COINS, 5, false, null, 121, 649);
            w.world.placeItem(20, 1, false, null, 119, 647);

            ByteArrayOutputStream tapped = new ByteArrayOutputStream();
            owner.out.tap = (b, n) -> tapped.write(b, 0, n);
            w.update();
            Map<String, Object> out = new LinkedHashMap<>();
            out.put("version", version);
            out.put("family", owner.profile.family().name());
            out.put("seed", Base64.getEncoder().encodeToString(ViewSeed.of(w.world, owner)));
            out.put("seedView", ViewJson.of(owner));
            w.cleanup();
            List<Object> ticks = new ArrayList<>();
            for (int t = 1; t <= 7; t++) {
                switch (t) {
                    case 1 -> {
                        w.step(pal, 123, 649, 2);
                        w.step(man, 125, 648, 2);
                        pal.actionBubble = 10;
                    }
                    case 2 -> {
                        pal.chat = Mob.ChatLine.said("Hello there", null);
                        man.chat = Mob.ChatLine.said("Hi friend", null);
                        wren.damageUpdate = 3;
                        wren.setSprite(5);
                    }
                    case 3 -> {
                        w.join("Late", 4, 121, 647, 10010);
                        w.world.placeItem(30, 1, false, null, 120, 650);
                        w.world.sceneryChanges.register(new SceneryLoc(3, 119, 651, 0, 0));
                        w.step(owner, 121, 648, 2);
                    }
                    case 4 -> {
                        w.world.unregisterItem(coins);
                        w.world.sceneryChanges.unregister(rock);
                        w.world.sceneryChanges.unregister(door);
                        w.world.sceneryChanges.register(new SceneryLoc(3, 121, 652, 0, 1));
                    }
                    case 5 -> {
                        w.leave(pal);
                        man.damageUpdate = 2;
                        owner.damageUpdate = 1;
                    }
                    case 6 -> {
                        w.step(owner, 161, 648, 2);
                        owner.teleporting = true;
                    }
                    case 7 -> {
                        w.step(owner, 121, 648, 6);
                        owner.teleporting = true;
                    }
                    default -> throw new IllegalStateException("tick " + t);
                }
                tapped.reset();
                List<Object> events = events(w, owner);
                w.update();
                Map<String, Object> tick = new LinkedHashMap<>();
                tick.put("bytes", Base64.getEncoder().encodeToString(tapped.toByteArray()));
                tick.put("view", ViewJson.of(owner));
                tick.put("events", events);
                ticks.add(tick);
                w.cleanup();
            }
            out.put("ticks", ticks);
            return out;
        } finally {
            w.taps.close();
        }
    }

    /** What the tick's updates say of the mobs set to say it, before the update phase: chat, bubbles, damage. */
    private static List<Object> events(TapWorld w, Player owner) {
        List<Object> out = new ArrayList<>();
        for (Player p : w.players) {
            if (p.chat != null) {
                out.add(List.of("chat", p.index, p.chat.message()));
            }
            if (p.actionBubble >= 0) {
                out.add(List.of("bubble", p.index, p.actionBubble));
            }
            if (p.damageUpdate != Mob.NO_DAMAGE) {
                out.add(List.of("damage", p.index, p.damageUpdate, p.level[3], p.maxLevel[3]));
            }
        }
        for (Npc n : w.npcs) {
            if (n.chat != null) {
                out.add(List.of("npcChat", owner.profile.npcIndex(n.index), n.chat.message()));
            }
            if (n.damageUpdate != Mob.NO_DAMAGE) {
                out.add(List.of("npcDamage", owner.profile.npcIndex(n.index), n.damageUpdate, n.level[Npc.HITS],
                        n.maxLevel[Npc.HITS]));
            }
        }
        return out;
    }
}

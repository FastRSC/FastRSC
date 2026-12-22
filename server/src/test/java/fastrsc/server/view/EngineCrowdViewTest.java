package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * A crowd of 320 players and 320 NPCs about a viewer by the corner of four regions, more than either cap of its view
 * (255 each) takes, for some ticks of steps, fights, teleports, logouts and NPCs gone: what the view holds each tick,
 * in its order, with every mob's state, is {@code engine-crowd-vectors.txt}, which the hosted engine's view
 * (bot-lang-rs/engine's `seen`) is held to as well. Needs {@code -Dfastrsc.dataRoot}.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
class EngineCrowdViewTest {

    private static final int CROWD = 320;
    private static final int TICKS = 6;
    /** The viewer: 4 tiles from the corner of regions (2,13), (2,14), (3,13) and (3,14). */
    private static final int X = 140;
    private static final int Y = 668;
    private static final int NPC_ID = 11;

    @Test
    void the_views_of_a_crowd_past_both_caps_are_the_vectors() throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        WorldImage image = WorldImage.build(dataRoot, config);
        GameWorld world = new GameWorld(config, image, Streams.seeded(1), 0, config.game().gameTick());
        SkillTable skills = SkillTable.of(config);
        Random rng = new Random(6);
        List<Player> players = new ArrayList<>();
        List<Npc> npcs = new ArrayList<>();
        for (int i = 0; i <= CROWD; i++) {
            Player p = new Player("crowd" + i, 1000 + i, skills.count(), 0);
            p.index = i;
            p.loggedIn = true;
            System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
            players.add(p);
        }
        for (int i = 0; i < CROWD; i++) {
            Npc n = new Npc(i, new NpcLoc(NPC_ID, X, Y, X - 3, X + 3, Y - 3, Y + 3), image.definitions().npc(NPC_ID),
                    skills.minLevels());
            world.npcs[i] = n;
            npcs.add(n);
        }
        Player viewer = players.get(0);
        viewer.x = X;
        viewer.y = Y;
        world.regions.moved(viewer);
        // Placed in a shuffled order, across the four regions and a little out of range: last moves not in index order.
        List<fastrsc.server.model.Mob> placing = new ArrayList<>(players.subList(1, players.size()));
        placing.addAll(npcs);
        Collections.shuffle(placing, rng);
        for (fastrsc.server.model.Mob m : placing) {
            m.x = X - 15 + rng.nextInt(30);
            m.y = Y - 15 + rng.nextInt(30);
            moved(world, m);
        }
        ViewUpdater view = new ViewUpdater(world);
        StringBuilder out = new StringBuilder("# engine crowd vectors: EngineCrowdViewTest writes them, bot-lang-rs/engine's seen reads them\n");
        int mostPlayers = 0;
        int mostNpcs = 0;
        for (int tick = 0; tick < TICKS; tick++) {
            if (tick > 0) {
                act(world, players, npcs, rng);
            }
            view.startUpdates();
            view.sendUpdatePackets(viewer);
            viewer.out.take();
            out.append("tick ").append(tick).append('\n');
            for (Player p : players) {
                int flags = (p.loggedIn ? 0 : 64) | (p.inCombat() ? 1 : 0) | (p.teleporting ? 8 : 0) | (p.hasMoved ? 16 : 0);
                out.append("P ").append(p.index).append(' ').append(p.x).append(' ').append(p.y).append(' ')
                        .append(p.lastMove).append(' ').append(flags).append('\n');
            }
            for (Npc n : npcs) {
                if (n.removed) {
                    continue;
                }
                int flags = (n.inCombat() ? 1 : 0) | (n.teleporting ? 8 : 0) | (n.respawning ? 16 : 0);
                out.append("N ").append(n.index).append(' ').append(n.x).append(' ').append(n.y).append(' ')
                        .append(n.lastMove).append(' ').append(flags).append('\n');
            }
            out.append("V players");
            for (Player p : viewer.view.players) {
                out.append(' ').append(p.index);
            }
            out.append("\nV npcs");
            for (int i = 0; i < viewer.view.npcs.size(); i++) {
                out.append(' ').append(viewer.view.npcs.get(i).index);
            }
            out.append('\n');
            mostPlayers = Math.max(mostPlayers, viewer.view.players.size());
            mostNpcs = Math.max(mostNpcs, viewer.view.npcs.size());
            // The cleanup's resets (GameServer's phase 9).
            for (Player p : players) {
                p.hasMoved = false;
                p.teleporting = false;
            }
            for (Npc n : npcs) {
                n.hasMoved = false;
                n.teleporting = false;
            }
        }
        assertEquals(255, mostPlayers, "the players' cap binds");
        assertEquals(255, mostNpcs, "the NPCs' cap binds");
        String want = vectors();
        if (!want.equals(out.toString())) {
            Path written = Path.of("build", "engine-crowd-vectors.txt");
            Files.createDirectories(written.getParent());
            Files.writeString(written, out);
            fail("the views differ from engine-crowd-vectors.txt: these are " + written.toAbsolutePath());
        }
    }

    private static void moved(GameWorld world, fastrsc.server.model.Mob m) {
        if (m instanceof Player p) {
            world.regions.moved(p);
        } else {
            world.regions.moved((Npc) m);
        }
    }

    /**
     * A tick's doings: a tenth of the crowd steps, some teleport a few tiles, some fight in pairs, a few players log out
     * and a few NPCs are gone, a few step back into range.
     */
    private static void act(GameWorld world, List<Player> players, List<Npc> npcs, Random rng) {
        List<fastrsc.server.model.Mob> all = new ArrayList<>(players.subList(1, players.size()));
        all.addAll(npcs);
        for (fastrsc.server.model.Mob m : all) {
            if (m.removed || m instanceof Player p && !p.loggedIn) {
                continue;
            }
            int roll = rng.nextInt(100);
            if (roll < 10) {
                m.x += rng.nextInt(3) - 1;
                m.y += rng.nextInt(3) - 1;
                m.hasMoved = true;
                moved(world, m);
            } else if (roll < 13) {
                m.x = X - 15 + rng.nextInt(30);
                m.y = Y - 15 + rng.nextInt(30);
                m.teleporting = true;
                moved(world, m);
            } else if (roll < 15 && m instanceof Player p) {
                p.loggedIn = false;
            } else if (roll < 16 && m instanceof Npc n) {
                n.removed = true;
                world.regions.remove(n);
            } else if (roll < 21) {
                fastrsc.server.model.Mob with = m instanceof Player
                        ? npcs.get(rng.nextInt(npcs.size()))
                        : players.get(1 + rng.nextInt(players.size() - 1));
                if (m.opponent == null) {
                    m.opponent = with;
                    with.opponent = m;
                    m.sprite = 8;
                    with.sprite = 8;
                } else {
                    m.opponent = null;
                    m.sprite = 0;
                }
            }
        }
    }

    private static String vectors() {
        try (InputStream in = EngineCrowdViewTest.class.getResourceAsStream("/fastrsc/server/view/engine-crowd-vectors.txt")) {
            return in == null ? "" : new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
    }
}

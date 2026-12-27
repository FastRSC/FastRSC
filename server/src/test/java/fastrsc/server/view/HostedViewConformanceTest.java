package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.HostedView;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Random;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * Only the view (docs/self-hosted-bots.md §3.8): a crowd past both caps of a view, with invisible staff among it, steps,
 * teleports, fights, chats, logs out and is gone for 300 ticks about a viewer played once as a custom client's socket and
 * once as a hosted-family channel. Each tick the channel is written its socket twin's view updates as VIEW records and
 * nothing more, and every player and NPC a record names is one its view held. Needs {@code -Dfastrsc.dataRoot}.
 * A deliberate deviation (design §2, D-hosted-family).
 */
class HostedViewConformanceTest {

    private static final int CROWD = 320;
    private static final int TICKS = 300;
    private static final int X = 140;
    private static final int Y = 668;
    private static final int NPC_ID = 11;

    @Test
    void a_hosted_family_channel_is_written_its_socket_twins_view_and_only_what_its_view_held() throws Exception {
        Path dataRoot = TestInputs.dataRoot();
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        WorldImage image = WorldImage.build(dataRoot, config);
        boolean notes = config.bank().wantBankNotes();
        Crowd socket = new Crowd(config, image, false);
        Crowd hosted = new Crowd(config, image, true);
        Set<Integer> invisible = socket.invisible;
        int named = 0;
        for (int tick = 0; tick < TICKS; tick++) {
            byte[] client = socket.tick(tick);
            byte[] records = hosted.tick(tick);
            Outbox want = new Outbox();
            want.plain(Codecs.Framing.CUSTOM, HostedGenerator.of(HostedGenerator.ALL));
            HostedView.write(client, want, HostedGenerator.ALL, hosted.viewer.index, notes);
            assertArrayEquals(want.take(), records, "tick " + tick + ": the socket twin's view updates, as records, and nothing more");

            Set<Integer> players = new HashSet<>();
            for (Player p : hosted.viewer.view.players) {
                players.add(p.index);
            }
            players.add(hosted.viewer.index);
            Set<Integer> npcs = new HashSet<>();
            for (int i = 0; i < hosted.viewer.view.npcs.size(); i++) {
                npcs.add(hosted.viewer.view.npcs.get(i).index);
            }
            for (int[] n : names(records)) {
                Set<Integer> held = n[0] == HostedView.NPCS || n[0] == HostedView.NPC_UPDATES ? npcs : players;
                assertTrue(held.contains(n[1]), "tick " + tick + ": record " + n[0] + " names " + n[1] + ", which the view does not hold");
                assertTrue(held == npcs || !invisible.contains(n[1]), "tick " + tick + ": an invisible staff member named");
                named++;
            }
        }
        assertTrue(named > 1000, "the records named the crowd: " + named);
        assertEquals(255, socket.mostPlayers, "the players' cap binds");
    }

    /** Each mob a VIEW record names by its index, as its record's kind and the index: the added and the updated. */
    private static List<int[]> names(byte[] records) {
        List<int[]> out = new ArrayList<>();
        ByteBuffer b = ByteBuffer.wrap(records);
        while (b.hasRemaining()) {
            int start = b.position();
            int size = b.getShort() & 0xFFFF;
            int kind = b.get() & 0xFF;
            int end = start + size;
            switch (kind) {
                case HostedView.PLAYERS, HostedView.NPCS -> {
                    if (kind == HostedView.PLAYERS) {
                        b.position(b.position() + 5);
                    }
                    int known = b.get() & 0xFF;
                    for (int i = 0; i < known; i++) {
                        int op = b.get() & 0xFF;
                        if (op == HostedView.MOVED || op == HostedView.TURNED) {
                            b.get();
                        }
                    }
                    while (b.position() < end) {
                        assertEquals(HostedView.ADDED, b.get() & 0xFF);
                        out.add(new int[] {kind, b.getShort() & 0xFFFF});
                        b.position(b.position() + (kind == HostedView.NPCS ? 5 : 3));
                    }
                }
                case HostedView.PLAYER_UPDATES, HostedView.NPC_UPDATES -> {
                    b.getShort();
                    while (b.position() < end) {
                        int index = b.getShort() & 0xFFFF;
                        out.add(new int[] {kind, index});
                        skipUpdate(b, kind, b.get() & 0xFF);
                    }
                }
                default -> {
                    // Scenery, boundaries, items and clears name no mob.
                }
            }
            b.position(end);
        }
        return out;
    }

    private static void skipUpdate(ByteBuffer b, int kind, int type) {
        if (kind == HostedView.NPC_UPDATES) {
            switch (type) {
                case 1 -> {
                    b.getShort();
                    string(b);
                }
                case 2 -> b.position(b.position() + 3);
                default -> b.getInt();
            }
            return;
        }
        switch (type) {
            case 0 -> b.getShort();
            case 1 -> {
                b.getInt();
                string(b);
            }
            case 6 -> string(b);
            case 7 -> {
                b.getInt();
                b.getShort();
                string(b);
            }
            case 2 -> b.position(b.position() + 3);
            case 3, 4 -> b.getInt();
            case 5 -> {
                string(b);
                int worn = b.get() & 0xFF;
                b.position(b.position() + 2 * worn + 6);
                if (b.get() == 1) {
                    string(b);
                }
                b.position(b.position() + 7);
            }
            case 9 -> b.getShort();
            default -> throw new AssertionError("a player update of type " + type);
        }
    }

    private static void string(ByteBuffer b) {
        int n = b.getShort() & 0xFFFF;
        b.position(b.position() + n);
    }

    /** The crowd about its viewer, the same each time it is made, the viewer a socket's or a hosted-family channel's. */
    private static final class Crowd {
        final GameWorld world;
        final ViewUpdater view;
        final Player viewer;
        final List<Player> players = new ArrayList<>();
        final List<Npc> npcs = new ArrayList<>();
        final Set<Integer> invisible = new HashSet<>();
        final Random rng = new Random(9);
        int mostPlayers;

        Crowd(ServerConfig config, WorldImage image, boolean hosted) {
            world = new GameWorld(config, image, Streams.seeded(1), 0, config.game().gameTick());
            SkillTable skills = SkillTable.of(config);
            for (int i = 0; i <= CROWD; i++) {
                Player p = new Player("crowd" + i, 1000 + i, skills.count(), 0);
                p.index = i;
                p.loggedIn = true;
                System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
                System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
                if (i > 0 && i % 40 == 0) {
                    p.groupId = 1;
                    p.cache.put("invisible", true);
                    invisible.add(i);
                }
                players.add(p);
            }
            for (int i = 0; i < CROWD; i++) {
                Npc n = new Npc(i, new NpcLoc(NPC_ID, X, Y, X - 3, X + 3, Y - 3, Y + 3), image.definitions().npc(NPC_ID),
                        skills.minLevels());
                world.npcs[i] = n;
                npcs.add(n);
            }
            viewer = players.get(0);
            viewer.x = X;
            viewer.y = Y;
            world.regions.moved(viewer);
            for (Mob m : placing()) {
                m.x = X - 15 + rng.nextInt(30);
                m.y = Y - 15 + rng.nextInt(30);
                moved(m);
            }
            if (hosted) {
                viewer.hosted = true;
                viewer.out.plain(Codecs.Framing.CUSTOM, HostedGenerator.of(HostedGenerator.ALL));
                viewer.viewOut = new Outbox();
                viewer.viewOut.bound(viewer.profile.maxPacketLength(), why -> {
                    throw new AssertionError(why);
                });
            } else {
                viewer.out.bound(viewer.profile.maxPacketLength(), why -> {
                    throw new AssertionError(why);
                });
            }
            view = new ViewUpdater(world);
        }

        private List<Mob> placing() {
            List<Mob> all = new ArrayList<>(players.subList(1, players.size()));
            all.addAll(npcs);
            return all;
        }

        /** A tick's doings and the viewer's update: what its outbox was written. */
        byte[] tick(int tick) {
            if (tick > 0) {
                act();
            }
            view.startUpdates();
            view.sendUpdatePackets(viewer);
            mostPlayers = Math.max(mostPlayers, viewer.view.players.size());
            for (Player p : players) {
                p.hasMoved = false;
                p.teleporting = false;
                p.chat = null;
                p.damageUpdate = Mob.NO_DAMAGE;
            }
            for (Npc n : npcs) {
                n.hasMoved = false;
                n.teleporting = false;
                n.damageUpdate = Mob.NO_DAMAGE;
            }
            return viewer.out.take();
        }

        private void moved(Mob m) {
            if (m instanceof Player p) {
                world.regions.moved(p);
            } else {
                world.regions.moved((Npc) m);
            }
        }

        private void act() {
            for (Mob m : placing()) {
                if (m.removed || m instanceof Player p && !p.loggedIn) {
                    continue;
                }
                int roll = rng.nextInt(100);
                if (roll < 10) {
                    m.x = Math.clamp(m.x + rng.nextInt(3) - 1, X - 20, X + 20);
                    m.y = Math.clamp(m.y + rng.nextInt(3) - 1, Y - 20, Y + 20);
                    m.hasMoved = true;
                    moved(m);
                } else if (roll < 13) {
                    m.x = X - 15 + rng.nextInt(30);
                    m.y = Y - 15 + rng.nextInt(30);
                    m.teleporting = true;
                    moved(m);
                } else if (roll < 14 && m instanceof Player p) {
                    p.loggedIn = false;
                } else if (roll < 15 && m instanceof Npc n) {
                    n.removed = true;
                    world.regions.remove(n);
                } else if (roll < 18) {
                    m.damageUpdate = 1 + rng.nextInt(5);
                } else if (roll < 22 && m instanceof Player p) {
                    p.chat = new Mob.ChatLine("hello " + rng.nextInt(1000), null, false, true);
                }
            }
        }
    }
}

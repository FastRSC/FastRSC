import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.net.EngineFrames;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.PlayerView;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryLoc;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.HexFormat;

/**
 * Writes the vectors tests/hosted_view.rs holds the Rust view's hosted parts to (docs/hosted-engine.md), from the Java
 * server's own classes: an outbox's mark and roll back; which NPC ids the world may hide; and some ticks of ten
 * players and a few NPCs, items and scenery of the data root's uranium world, among them a socket player whose views are
 * checked, a hosted one whose views are checked, a hosted one whose view keeps its NPCs alone and a socket player with
 * two sessions attached beside its first, one with a view and one a hosted seat's. Each tick, after the content's
 * steps, the update of every player in index order: each outbox's take, then each view's {@code seen} (the checked
 * hosted one's {@code check}), the attached view's too, and each NPC the world may hide as {@code npcHidden} has it.
 * A deliberate deviation (design §2, D-hosted-engine).
 *
 * <p>{@code java -cp <server jar> rust/server/tests/vectors/HostedViewVectors.java <data root> >
 * rust/server/tests/vectors/hosted/hosted-view.txt}
 */
public final class HostedViewVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 10;
    static final int TICKS = 20;
    static PrintStream out;

    static String hex(byte[] bytes) {
        return bytes.length == 0 ? "-" : HexFormat.of().formatHex(bytes);
    }

    static String hex(EngineFrames.Out o) {
        return hex(o.toByteArray());
    }

    /** Frames into an ISAAC family's outbox, a mark between them, more, the roll back, and what is taken. */
    static void marks() {
        Outbox o = new Outbox();
        ClientProfile.Family family = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false).family();
        o.authentic(new Isaac(new int[4]), family);
        o.begin(5);
        o.writeShort(300);
        o.end();
        Outbox.Mark m = o.mark();
        o.begin(79);
        o.writeInt(7);
        o.end();
        o.begin(6);
        for (int i = 0; i < 200; i++) {
            o.writeByte(i);
        }
        o.end();
        out.println("mark viewupdate " + (o.sentViewUpdate() ? 1 : 0));
        o.rollBack(m);
        out.println("rollback viewupdate " + (o.sentViewUpdate() ? 1 : 0));
        o.begin(9);
        o.writeByte(1);
        out.println("mark in frame " + thrown(o::mark));
        out.println("rollback in frame " + thrown(() -> o.rollBack(m)));
        o.end();
        out.println("take " + hex(o.take()));
        out.println("rollback past take " + thrown(() -> o.rollBack(m)));
    }

    static String thrown(Runnable r) {
        try {
            r.run();
            return "-";
        } catch (RuntimeException e) {
            return e.getClass().getName();
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        Path dataRoot = Path.of(args[0]);
        marks();
        StringBuilder hide = new StringBuilder("mayhide");
        for (int id = 0; id < 1500; id++) {
            if (ViewUpdater.mayHide(id)) {
                hide.append(' ').append(id);
            }
        }
        out.println(hide);

        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN,
                config.game().gameTick());
        ViewUpdater updater = new ViewUpdater(world);
        Player[] players = new Player[PLAYERS];
        for (int k = 0; k < PLAYERS; k++) {
            Player q = new Player("p" + k, 500 + k, 18, 14);
            q.index = k;
            q.x = 136 + (k % 5) * 2;
            q.y = 666 + (k / 5) * 3;
            q.loggedIn = true;
            world.regions.moved(q);
            players[k] = q;
        }
        players[0].viewChecked = true;
        players[1].hosted = true;
        players[1].viewChecked = true;
        players[2].hosted = true;
        players[2].viewNpcsOnly = true;
        players[3].attached.add(new Player.Attached(null, new Outbox(), new PlayerView()));
        players[3].attached.add(new Player.Attached(null, new Outbox(), null));
        for (int i = 0; i < 4; i++) {
            world.registerNpc(new NpcLoc(11, 139 + i, 664, 137 + i, 141 + i, 662, 666));
        }
        world.registerNpc(new NpcLoc(194, 142, 670, 140, 144, 668, 672));
        world.registerNpc(new NpcLoc(826, 134, 670, 132, 136, 668, 672));
        world.placeItem(10, 5, false, null, 141, 669);
        world.placeItem(20, 1, false, null, 137, 671);
        world.placeItem(10, 9, false, players[4], 139, 667);
        world.sceneryChanges.register(new SceneryLoc(1, 145, 670, 2, 0));
        world.sceneryChanges.register(new SceneryLoc(1, 133, 665, 0, 0));
        world.sceneryChanges.register(new SceneryLoc(1, 146, 672, 1, 1));

        for (int t = 0; t < TICKS; t++) {
            if (t % 3 == 1) {
                players[5].chat = new Mob.ChatLine("hi " + t, null, false, true);
            }
            if (t % 4 == 2) {
                players[0].chat = new Mob.ChatLine("me " + t, null, false, true);
            }
            if (t % 4 == 3) {
                players[3].chat = new Mob.ChatLine("three " + t, null, false, true);
            }
            if (t % 5 == 3) {
                world.npcs[0].chat = Mob.ChatLine.said("grr " + t, null);
                world.npcs[2].chat = Mob.ChatLine.said("rrg " + t, players[1]);
            }
            if (t == 4 || t == 11) {
                Player q = players[6];
                q.x += 1;
                q.hasMoved = true;
                world.regions.moved(q);
                Npc n = world.npcs[1];
                n.x += 1;
                n.hasMoved = true;
                world.regions.moved(n);
            }
            if (t == 5) {
                players[0].cache.put("ned_hired", true);
                players[1].cache.put("ned_hired", true);
            }
            if (t == 6) {
                players[1].out.raw(new byte[] {1, 2, 3});
                players[1].appearanceChanged = true;
                players[3].appearanceChanged = true;
            }
            if (t == 7) {
                updater.keepHeard = true;
            }
            if (t == 10) {
                players[1].chat = new Mob.ChatLine("mid " + t, null, false, true);
                world.npcs[0].chat = Mob.ChatLine.said("mid " + t, null);
                updater.playerAppearancesNow(players[1]);
                updater.npcAppearancesNow(players[1]);
                updater.playerAppearancesNow(players[3]);
                updater.npcAppearancesNow(players[3]);
                updater.npcAppearancesNow(players[2]);
                out.println(t + " now 1 " + hex(players[1].out.take()));
                out.println(t + " now 2 " + hex(players[2].out.take()));
                out.println(t + " now 3 " + hex(players[3].out.take()));
                out.println(t + " now 3 a0 " + hex(players[3].attached.get(0).out.take()));
            }
            if (t == 12) {
                players[0].view.keepNpcsOnly();
                players[4].view.reset();
            }
            if (t == 14) {
                for (int k : new int[] {2, 3, 8}) {
                    Player q = players[k];
                    q.x += 40;
                    q.teleporting = true;
                    world.regions.moved(q);
                }
            }
            if (t == 16) {
                players[7].loggedIn = false;
            }
            if (t == 17) {
                for (int k : new int[] {2, 3, 8}) {
                    Player q = players[k];
                    q.x -= 40;
                    q.teleporting = true;
                    world.regions.moved(q);
                }
            }
            if (t == 18) {
                updater.keepHeard = false;
            }

            updater.startUpdates();
            for (Player q : players) {
                updater.sendUpdatePackets(q);
                out.println(t + " out " + q.index + " " + hex(q.out.take()));
                for (int i = 0; i < q.attached.size(); i++) {
                    out.println(t + " out " + q.index + " a" + i + " " + hex(q.attached.get(i).out.take()));
                }
            }
            for (Player q : players) {
                EngineFrames.Out o = new EngineFrames.Out(64);
                if (q.index == 1) {
                    q.view.check(o, HostedGenerator.VIEW_CHECK);
                    out.println(t + " check " + q.index + " " + hex(o));
                } else {
                    q.view.seen(o);
                    out.println(t + " seen " + q.index + " " + hex(o));
                }
                for (int i = 0; i < q.attached.size(); i++) {
                    PlayerView v = q.attached.get(i).view;
                    if (v != null) {
                        EngineFrames.Out a = new EngineFrames.Out(64);
                        v.seen(a);
                        out.println(t + " seen " + q.index + " a" + i + " " + hex(a));
                    }
                }
            }
            StringBuilder hidden = new StringBuilder(t + " hidden");
            for (Player q : players) {
                for (int i = 0; i < world.npcCount; i++) {
                    Npc n = world.npcs[i];
                    if (n != null && ViewUpdater.mayHide(n.id)) {
                        hidden.append(' ').append(ViewUpdater.npcHidden(world, n, q));
                    }
                }
            }
            out.println(hidden);

            for (Player q : players) {
                q.hasMoved = false;
                q.appearanceChanged = false;
                q.teleporting = false;
                q.chat = null;
            }
            for (int i = 0; i < world.npcCount; i++) {
                Npc s = world.npcs[i];
                if (s != null) {
                    s.hasMoved = false;
                    s.chat = null;
                }
            }
            world.advanceTick();
        }
        out.flush();
    }
}

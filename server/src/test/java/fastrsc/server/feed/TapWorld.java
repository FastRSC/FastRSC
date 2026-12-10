package fastrsc.server.feed;

import fastrsc.server.TestWorld;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.spawn.NpcLoc;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * A world with no server around it, ticked as the game thread ticks one for what the owner taps read: each player's view
 * update flushed in world-list order, then the cleanup's taps and resets. Players join with any client's profile and
 * framing. Needs {@code -Dfastrsc.dataRoot}. A deliberate deviation (design §2, D-map-link).
 */
final class TapWorld {

    /** An OWN frame as a link is handed it. */
    record Own(int world, int slot, int kind, byte[] payload) {}

    /** A link's end that keeps what it is handed. */
    static final class Page implements OwnTaps.Out {
        final BlockingQueue<Own> frames = new LinkedBlockingQueue<>();
        OwnTaps.Viewer viewer;

        @Override
        public void own(int world, int slot, int kind, byte[] payload) {
            frames.add(new Own(world, slot, kind, payload));
        }

        /** The next frame, waiting for the fan-out. */
        Own next() throws InterruptedException {
            Own f = frames.poll(10, TimeUnit.SECONDS);
            if (f == null) {
                throw new AssertionError("no OWN frame came");
            }
            return f;
        }

        /** The frame that came within {@code ms}, or null. */
        Own poll(long ms) throws InterruptedException {
            return frames.poll(ms, TimeUnit.MILLISECONDS);
        }
    }

    final GameWorld world;
    final ViewUpdater view;
    final OwnTaps taps;
    final List<Player> players = new ArrayList<>();
    final List<Npc> npcs = new ArrayList<>();
    private final Map<Long, Player> byHash = new HashMap<>();
    private List<Player> roster = List.of();
    /** What each player's connection was handed at the last tick. */
    final Map<Player, byte[]> sent = new IdentityHashMap<>();

    TapWorld(String conf) throws IOException {
        this(TestWorld.of(conf));
    }

    TapWorld(GameWorld world) {
        this.world = world;
        this.view = new ViewUpdater(world);
        world.onlinePlayer = byHash::get;
        this.taps = new OwnTaps(world, 1, () -> roster, line -> {});
    }

    /** A player of a client of {@code version} at the tile, its outbox in its family's framing. */
    Player join(String name, int index, int x, int y, int version) {
        Player p = TestWorld.player(world, name, index, x, y);
        p.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        ClientProfile.Family f = p.profile.family();
        switch (Codecs.framing(f)) {
            case CUSTOM -> {}
            case ISAAC -> p.out.authentic(new Isaac(new int[] {index, 2, 3, 4}), f);
            case CLEAR, U16 -> p.out.plain(Codecs.framing(f), Codecs.generator(f, world));
        }
        players.add(p);
        players.sort(Comparator.comparingInt(q -> q.index));
        byHash.put(p.usernameHash, p);
        roster = List.copyOf(players);
        return p;
    }

    /** {@code p} out of the world, as its departure takes it. */
    void leave(Player p) {
        p.loggedIn = false;
        players.remove(p);
        byHash.remove(p.usernameHash);
        world.regions.remove(p);
        roster = List.copyOf(players);
    }

    Npc npc(int index, int id, int x, int y) {
        SkillTable skills = SkillTable.of(world.config);
        Npc n = new Npc(index, new NpcLoc(id, x, y, x - 3, x + 3, y - 3, y + 3), world.image.definitions().npc(id), skills.minLevels());
        world.npcs[index] = n;
        world.regions.moved(n);
        n.teleporting = false;
        npcs.add(n);
        return n;
    }

    /** {@code m} a step to the tile, facing {@code sprite}. */
    void step(Mob m, int x, int y, int sprite) {
        m.x = x;
        m.y = y;
        m.sprite = sprite;
        m.hasMoved = true;
        if (m instanceof Player p) {
            world.regions.moved(p);
        } else {
            world.regions.moved((Npc) m);
        }
    }

    /** One tick's update phase and cleanup, as the game thread runs them. */
    void tick() {
        update();
        cleanup();
    }

    /** The update phase: each player's view updates, flushed. */
    void update() {
        view.startUpdates();
        for (Player p : players) {
            view.sendUpdatePackets(p);
            byte[] lent = p.out.lend();
            sent.put(p, java.util.Arrays.copyOf(lent, p.out.lent()));
            p.out.giveBack.accept(lent);
        }
    }

    /** The cleanup: the taps' tick, the mobs' flags reset, the clock on. */
    void cleanup() {
        taps.tick();
        for (Player p : players) {
            p.hasMoved = false;
            p.spriteChanged = false;
            p.appearanceChanged = false;
            p.teleporting = false;
            p.chat = null;
            p.pluginChat = false;
            p.projectile = null;
            p.damageUpdate = Mob.NO_DAMAGE;
            p.actionBubble = -1;
            p.hpUpdate = -1;
        }
        for (Npc n : npcs) {
            n.hasMoved = false;
            n.spriteChanged = false;
            n.teleporting = false;
            n.damageUpdate = Mob.NO_DAMAGE;
            n.chat = null;
            n.pluginChat = false;
            n.projectile = null;
        }
        world.advanceTick();
    }
}

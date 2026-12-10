package fastrsc.server.feed;

import fastrsc.server.TestWorld;
import fastrsc.server.login.SkillTable;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.ClientState;
import fastrsc.server.player.Friends;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.social.Peer;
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
 * framing; the socials are this world's alone, with whoever a test puts online elsewhere. Needs
 * {@code -Dfastrsc.dataRoot}. A deliberate deviation (design §2, D-map-link).
 */
public final class TapWorld {

    /** An OWN frame as a link is handed it. */
    public record Own(int world, int slot, int kind, byte[] payload) {}

    /** A link's end that keeps what it is handed. */
    public static final class Page implements OwnTaps.Out {
        final BlockingQueue<Own> frames = new LinkedBlockingQueue<>();
        public OwnTaps.Viewer viewer;

        @Override
        public void own(int world, int slot, int kind, byte[] payload) {
            frames.add(new Own(world, slot, kind, payload));
        }

        /** The next frame, waiting for the fan-out. */
        public Own next() throws InterruptedException {
            Own f = frames.poll(10, TimeUnit.SECONDS);
            if (f == null) {
                throw new AssertionError("no OWN frame came");
            }
            return f;
        }

        /** The frame that came within {@code ms}, or null. */
        public Own poll(long ms) throws InterruptedException {
            return frames.poll(ms, TimeUnit.MILLISECONDS);
        }
    }

    public final GameWorld world;
    public final ViewUpdater view;
    public final WorldEntry entry;
    public final Friends friends;
    /** What a character's client holds for its panels, as its seed carries it. */
    public final ClientState state;
    public final OwnTaps taps;
    public final List<Player> players = new ArrayList<>();
    public final List<Npc> npcs = new ArrayList<>();
    /** Players online on another world of the deployment, by name hash. */
    public final Map<Long, Peer> elsewhere = new HashMap<>();
    private final Map<Long, Player> byHash = new HashMap<>();
    private final LocalBackbone backbone;
    private List<Player> roster = List.of();
    /** What each player's connection was handed at the last tick. */
    public final Map<Player, byte[]> sent = new IdentityHashMap<>();

    public TapWorld(String conf) throws IOException {
        this(TestWorld.of(conf));
    }

    public TapWorld(GameWorld world) {
        this.world = world;
        this.view = new ViewUpdater(world);
        world.onlinePlayer = byHash::get;
        this.entry = new WorldEntry(world, view);
        this.friends = new Friends(world, entry);
        entry.friends = friends;
        this.backbone = new LocalBackbone(List.of(), hash -> {
            Player p = byHash.get(hash);
            return p != null ? friends.peer(p) : elsewhere.get(hash);
        });
        friends.wire(backbone, () -> roster, false);
        this.state = new ClientState(world, entry, friends);
        this.taps = new OwnTaps(world, 1, () -> roster, state, line -> {});
    }

    /** An account the socials know of, online or not. */
    public void account(String name) {
        backbone.put(new Backbone.Account(name, "", 10));
    }

    /** A player of a client of {@code version} at the tile, its outbox in its family's framing. */
    public Player join(String name, int index, int x, int y, int version) {
        Player p = TestWorld.player(world, name, index, x, y, world.image.definitions().prayers().size());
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
        account(name);
        roster = List.copyOf(players);
        return p;
    }

    /** {@code p} out of the world, as its departure takes it. */
    public void leave(Player p) {
        p.loggedIn = false;
        players.remove(p);
        byHash.remove(p.usernameHash);
        world.regions.remove(p);
        roster = List.copyOf(players);
    }

    public Npc npc(int index, int id, int x, int y) {
        SkillTable skills = SkillTable.of(world.config);
        Npc n = new Npc(index, new NpcLoc(id, x, y, x - 3, x + 3, y - 3, y + 3), world.image.definitions().npc(id), skills.minLevels());
        world.npcs[index] = n;
        world.regions.moved(n);
        n.teleporting = false;
        npcs.add(n);
        return n;
    }

    /** {@code m} a step to the tile, facing {@code sprite}. */
    public void step(Mob m, int x, int y, int sprite) {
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
    public void tick() {
        update();
        cleanup();
    }

    /** The update phase: each player's view updates, flushed. */
    public void update() {
        view.startUpdates();
        for (Player p : players) {
            view.sendUpdatePackets(p);
            byte[] lent = p.out.lend();
            sent.put(p, java.util.Arrays.copyOf(lent, p.out.lent()));
            p.out.giveBack.accept(lent);
        }
    }

    /** The cleanup: the taps' tick, the mobs' flags reset, the clock on. */
    public void cleanup() {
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

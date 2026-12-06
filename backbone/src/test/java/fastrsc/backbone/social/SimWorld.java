package fastrsc.backbone.social;

import fastrsc.backbone.Fixtures;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.store.PgCharacterStore;
import fastrsc.server.login.Logins;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.SessionLost;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.FriendIndex;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletionException;

/**
 * A world for the cross-world tests: its players' socials decided as the engine's {@code Friends} decides them (the
 * add, the private message's delivery, what each notice does), over a real store and a real backbone, and a log of
 * everything each player is shown.
 *
 * <p>A friend's status follows design §8 across worlds: on this world, online and here (upstream's 6) with this world's
 * name; on another, online there (4) with that world's number, which every client is shown, and its name, which the
 * custom client is.
 */
public final class SimWorld implements Notice.Receiver, Lockstep.World {

    final WorldNode node;
    final PgCharacterStore store;
    final SharedBackbone backbone;
    /**
     * Whether notices reach players as the engine's {@code Friends} does now, through a {@link FriendIndex} with a login's
     * subject looked up once, and the backbone is told of every change to a player's socials, as the engine tells it, so
     * its boundary sweeps only those; else as the walk of every player it stands for, the subject looked up for each, and
     * every player swept.
     */
    private final boolean indexed;
    private final FriendIndex<Player> index = new FriendIndex<>();
    private final List<Player> players = new ArrayList<>();
    private final List<Runnable> actions = new ArrayList<>();
    private final List<String> log = new ArrayList<>();
    /** How many notices to everyone this world applied, by its last tick. */
    private final Map<Integer, Integer> heard = new java.util.TreeMap<>();
    private int tick;

    /** A player of this world. */
    final class Player {
        final String name;
        final long hash;
        final int index;
        final CharacterRow row;
        final Map<Long, String> friends = new LinkedHashMap<>();
        final List<Long> ignores = new ArrayList<>();
        int blockPrivate;
        boolean mod;

        Player(CharacterRow row, int index) {
            this.row = row;
            this.name = row.username();
            this.hash = Logins.usernameToHash(row.username());
            this.index = index;
            for (CharacterRow.Friend f : row.friends()) {
                friends.put(f.hash(), f.name());
            }
            for (CharacterRow.Ignore g : row.ignores()) {
                ignores.add(g.hash());
            }
            this.blockPrivate = row.settings().blockPrivate();
            this.mod = row.groupId() <= 3;
        }

        Peer peer() {
            return new Peer() {
                @Override
                public long usernameHash() {
                    return hash;
                }

                @Override
                public String username() {
                    return name;
                }

                @Override
                public String formerName() {
                    return "";
                }

                @Override
                public int blockPrivate() {
                    return blockPrivate;
                }

                @Override
                public boolean friendsWith(long h) {
                    return friends.containsKey(h);
                }

                @Override
                public boolean ignoring(long h) {
                    return ignores.contains(h);
                }

                @Override
                public boolean isMod() {
                    return mod;
                }

                @Override
                public boolean hasElevatedPrivileges() {
                    return mod;
                }

                @Override
                public int icon() {
                    return 0;
                }

                @Override
                public int index() {
                    return index;
                }

                @Override
                public long[] friendHashes() {
                    return friends.keySet().stream().mapToLong(Long::longValue).toArray();
                }

                @Override
                public long[] ignoreHashes() {
                    return ignores.stream().mapToLong(Long::longValue).toArray();
                }
            };
        }

        CharacterRow toRow() {
            List<CharacterRow.Friend> f = new ArrayList<>();
            friends.forEach((h, n) -> f.add(new CharacterRow.Friend(h, n, "")));
            List<CharacterRow.Ignore> g = new ArrayList<>();
            ignores.forEach(h -> g.add(new CharacterRow.Ignore(h, 0)));
            CharacterRow.Settings s = row.settings();
            return new CharacterRow(row.id(), row.username(), row.password(), row.groupId(), row.x(), row.y(), row.createdAt(),
                    row.lastLogin(), row.lastIp(), row.fatigue(), row.combatStyle(), row.questPoints(), row.level(), row.maxLevel(),
                    row.xp(), row.inventory(), row.equipment(), row.bank(), row.cache(), row.quests(), row.kills(), row.appearance(),
                    row.counts(), new CharacterRow.Settings(s.blockChat(), blockPrivate, s.blockTrade(), s.blockDuel(), s.cameraAuto(),
                            s.oneMouse(), s.soundOff()), row.ironMan(), f, g, row.presets());
        }
    }

    public SimWorld(WorldNode node) {
        this(node, false);
    }

    public SimWorld(WorldNode node, boolean indexed) {
        this.node = node;
        this.indexed = indexed;
        this.store = new PgCharacterStore(node, Fixtures.defaults(), 2);
        this.backbone = new SharedBackbone(node, store.accounts().join(), this::peerOf, () -> players.stream().map(Player::peer).toList(),
                store::epochOf, false, indexed);
        if (indexed) {
            store.onEpochMoved(backbone::epochMoved);
        }
        backbone.receiver(this);
    }

    private Peer peerOf(long hash) {
        Player p = player(hash);
        return p == null ? null : p.peer();
    }

    private Player player(long hash) {
        for (Player p : players) {
            if (p.hash == hash) {
                return p;
            }
        }
        return null;
    }

    private Player player(String name) {
        Player p = player(Logins.usernameToHash(name));
        if (p == null) {
            throw new IllegalStateException(name + " is not on world " + node.number());
        }
        return p;
    }

    private void say(String line) {
        log.add(tick + " w" + node.number() + " " + line);
    }

    public List<String> log() {
        return log;
    }

    // ---- the phases ----

    @Override
    public void boundary() {
        backbone.tickBoundary();
    }

    @Override
    public void tick() {
        tick++;
        List<Runnable> now = List.copyOf(actions);
        actions.clear();
        now.forEach(Runnable::run);
    }

    @Override
    public void flush() {
        backbone.flush().join();
    }

    @Override
    public void catchUp() {
        backbone.catchUp().join();
    }

    // ---- the actions, each in the next tick ----

    public SimWorld register(String name) {
        actions.add(() -> {
            CharacterRow made = store.create(Fixtures.registration(name, "pw")).join();
            // Logins.accountWritten: the world's own index follows its store at once.
            backbone.put(new Backbone.Account(made.username(), "", made.groupId()));
            say(name + " registered");
        });
        return this;
    }

    public SimWorld login(String name) {
        actions.add(() -> {
            Optional<CharacterRow> loaded = store.load(name).join();
            if (loaded.isEmpty()) {
                say(name + " invalid");
                return;
            }
            // The world's own online test comes before the claim, as the engine's (LoginRequest.java:244): a name in
            // this world's list is refused here, and the claim refuses one another world holds.
            if (player(Logins.usernameToHash(name)) != null) {
                say(name + " already logged in");
                return;
            }
            Optional<CharacterRow> claimed = store.claim(loaded.get()).join();
            if (claimed.isEmpty()) {
                say(name + " already logged in");
                return;
            }
            int index = 0;
            for (Player p : players) {
                index = Math.max(index, p.index);
            }
            Player p = new Player(claimed.get(), index + 1);
            players.add(p);
            this.index.entered(p, p.index, p.friends.keySet());
            say(name + " logged in");
            // World.registerPlayer alerts everyone, then the entry sends the player its friend list.
            backbone.publish(new Notice.LoggedIn(p.hash));
            for (Map.Entry<Long, String> f : List.copyOf(p.friends.entrySet())) {
                status(p, f.getKey(), f.getValue());
            }
        });
        return this;
    }

    /** The logout's final save and release, then the player leaves the world list, then everyone is told. */
    public SimWorld logout(String name) {
        actions.add(() -> {
            finalSave(player(name));
            leave(player(name));
        });
        return this;
    }

    /**
     * The logout's final save and release alone, the player left in the world list: a live world's answer reaches its
     * game thread through the inbox, after a tick boundary may have come ({@link #leave} then).
     */
    public SimWorld finalSave(String name) {
        actions.add(() -> finalSave(player(name)));
        return this;
    }

    /** The final save's answer on the game thread: the player leaves the world list, then everyone is told. */
    public SimWorld leave(String name) {
        actions.add(() -> leave(player(name)));
        return this;
    }

    private void finalSave(Player p) {
        try {
            store.saveAndRelease(p.toRow()).join();
        } catch (CompletionException e) {
            if (!(e.getCause() instanceof SessionLost)) {
                throw e;
            }
            say(p.name + " session lost, not saved");
        }
    }

    private void leave(Player p) {
        players.remove(p);
        index.left(p, p.index, p.friends.keySet());
        say(p.name + " logged out");
        backbone.publish(new Notice.LoggedOut(p.hash, p.name, ""));
    }

    /** {@code FriendHandler}'s add (Friends.addFriend). */
    public SimWorld addFriend(String name, String friend) {
        actions.add(() -> {
            Player p = player(name);
            long hash = Logins.usernameToHash(friend);
            Peer affected = backbone.online(hash);
            Backbone.Account account = backbone.account(friend);
            if (account == null) {
                say(name + " unable to add " + friend + ": unknown player");
                return;
            }
            if (p.friends.put(hash, account.username()) == null) {
                index.added(p, p.index, hash);
            }
            changed(p);
            status(p, hash, account.username());
            if (affected != null) {
                if (affected.blockPrivate() != 2 && affected.friendsWith(p.hash)) {
                    backbone.send(hash, new Notice.FriendUpdate(p.hash, p.name, ""));
                    status(p, hash, account.username());
                } else if (affected.blockPrivate() == 0 && !affected.friendsWith(p.hash)) {
                    status(p, hash, account.username());
                }
            }
        });
        return this;
    }

    /** {@code processMessageQueue}'s private message (Friends.processMessageQueue). */
    public SimWorld message(String name, String to, String text) {
        actions.add(() -> {
            Player p = player(name);
            long hash = Logins.usernameToHash(to);
            Peer affected = backbone.online(hash);
            if (affected == null) {
                if (backbone.account(to) != null) {
                    say(name + " cannot message " + to + ": unavailable");
                }
                return;
            }
            boolean blockAll = affected.blockPrivate() == 2;
            boolean blockNone = affected.blockPrivate() == 0;
            if (!p.friends.containsKey(hash) && !p.mod) {
                say(name + " cannot message " + to + ": not on the friend list");
            } else if (((affected.friendsWith(p.hash) && !blockAll) || blockNone) && !affected.ignoring(p.hash) || p.mod) {
                say(name + " sent " + to + ": " + text);
                backbone.send(hash, new Notice.PrivateMessage(p.hash, p.name, 0, text, 0, 1));
            }
        });
        return this;
    }

    public SimWorld blockPrivate(String name, int setting) {
        actions.add(() -> {
            Player p = player(name);
            p.blockPrivate = setting;
            changed(p);
            backbone.publish(new Notice.PrivateBlockChanged(p.hash, p.name, "", p.index));
        });
        return this;
    }

    // ---- what the notices do (Friends.apply) ----

    @Override
    public void everyone(Notice n) {
        heard.merge(tick, 1, Integer::sum);
        if (!indexed) {
            for (Player p : List.copyOf(players)) {
                apply(p, n, null);
            }
            return;
        }
        long about;
        switch (n) {
            case Notice.LoggedIn li -> about = li.usernameHash();
            case Notice.LoggedOut lo -> about = lo.usernameHash();
            case Notice.PrivateBlockChanged pc -> about = pc.usernameHash();
            default -> {
                for (Player p : List.copyOf(players)) {
                    apply(p, n, null);
                }
                return;
            }
        }
        Peer subject = null;
        if (n instanceof Notice.LoggedIn) {
            subject = backbone.online(about);
            if (subject == null && index.count() > 0) {
                throw new NullPointerException("the login's subject " + about + " is online nowhere");
            }
        }
        FriendIndex.Listers<Player> listers = index.of(about);
        for (int i = 0; i < listers.size(); i++) {
            apply(listers.get(i), n, subject);
        }
    }

    /** How many notices to everyone this world applied after {@code tick}, before its next. */
    public int heard(int tick) {
        return heard.getOrDefault(tick, 0);
    }

    private void changed(Player p) {
        if (indexed) {
            backbone.socialsChanged(p.hash);
        }
    }

    /** Whether {@code name} is in this world's list. */
    public boolean has(String name) {
        return player(Logins.usernameToHash(name)) != null;
    }

    @Override
    public void one(long to, Notice n) {
        Player p = player(to);
        if (p != null) {
            apply(p, n, null);
        }
    }

    /** {@code subject}: a login's, looked up once; null to look it up for each player. */
    private void apply(Player other, Notice n, Peer subject) {
        switch (n) {
            case Notice.LoggedIn li -> {
                Peer p = subject != null ? subject : backbone.online(li.usernameHash());
                boolean blockAll = p.blockPrivate() == 2;
                boolean blockNone = p.blockPrivate() == 0;
                if (other.friends.containsKey(p.usernameHash()) && (blockNone || p.friendsWith(other.hash) && !blockAll)) {
                    status(other, p.usernameHash(), p.username());
                }
            }
            case Notice.LoggedOut lo -> {
                if (other.friends.containsKey(lo.usernameHash())) {
                    status(other, lo.usernameHash(), lo.username());
                }
            }
            case Notice.PrivateBlockChanged pc -> {
                if (other.friends.containsKey(pc.usernameHash()) && other.index != pc.index()) {
                    status(other, pc.usernameHash(), pc.username());
                }
            }
            case Notice.FriendUpdate fu -> status(other, fu.about(), fu.name() != null ? fu.name() : other.friends.get(fu.about()));
            case Notice.PrivateMessage pm -> {
                backbone.nextPrivateMessage();
                say(other.name + " got from " + pm.fromName() + ": " + pm.message());
            }
            case Notice.GlobalMessage gm -> say(other.name + " got global from " + gm.fromName() + ": " + gm.message());
            case Notice.Socials t -> say(other.name + " got " + t.change() + " from another realm");
        }
    }

    /** A friend update as the viewer is shown it (ActionSender.sendFriendUpdate, design §8 across worlds). */
    private void status(Player viewer, long friend, String name) {
        Peer other = backbone.online(friend);
        String shown;
        if (other == null) {
            shown = "offline";
        } else {
            boolean visible = other.blockPrivate() == 0 || (other.friendsWith(viewer.hash) && other.blockPrivate() != 2) || viewer.mod;
            if (!visible) {
                shown = "offline";
            } else if (other.world() == null) {
                shown = "online here, " + node.number() + " " + node.name();
            } else {
                shown = "online on " + other.world().number() + " " + other.world().name();
            }
        }
        say(viewer.name + " sees " + name + " " + shown);
    }
}

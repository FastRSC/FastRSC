package fastrsc.backbone.social;

import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.LongFunction;
import java.util.function.LongUnaryOperator;
import java.util.function.Supplier;

/**
 * The deployment-wide backbone (design §8): socials across every world, over the bus. Game thread only.
 *
 * <ul>
 *   <li><b>At once, from memory.</b> {@link #account} reads an index of every identity of the deployment, its group this
 *       realm's; {@link #online} reads this world's own players first, then the presence other worlds replicate.
 *   <li><b>Here at once, elsewhere at a tick boundary.</b> A notice applies to this world's players when it is
 *       published or sent, as upstream's does; other worlds apply it at their next {@link #tickBoundary}, in the bus's
 *       order.
 *   <li><b>Presence first.</b> Before a notice about a player leaves, that player's presence goes, so the world that
 *       applies the notice reads the player as it was when the notice was made. At each tick boundary every player of
 *       this world whose socials changed sends its presence again: each one marked changed, or, on a world that marks
 *       none, every player compared.
 *   <li><b>Epochs.</b> Presence carries the session's epoch: after a hop, the old world's late retire cannot remove the
 *       new world's presence.
 *   <li><b>A world that goes down</b> takes its players' presence with it, and each reads as logged out to every
 *       other world.
 *   <li><b>Global chat</b> is every world's: a line goes to every other world ({@link #elsewhere}), whose global chat
 *       queues it at its next tick boundary.
 *   <li><b>Clans</b> are every clan world's ({@link SharedClans}): a world whose conf has clans follows them, and its
 *       players' presence says so, so a member online there shows online to its clan everywhere.
 *   <li><b>A name online in two realms</b> has a session, and a presence, in each, its epoch that realm's:
 *       a deliberate deviation (design §2, D-session-per-realm). {@link #online} gives the one a friend's status shows: this world's
 *       player, else the one in this world's realm, else another realm's (D-pm-every-realm). A notice about the player
 *       from another world applies here only while its session is that one, and a logout only where it was, so a status
 *       moves from one realm's world to the other's and never reads offline between. A private message or a friend
 *       update for the name reaches each of its sessions once; a change to its socials reaches its sessions in the other
 *       realms ({@link #twins}, D-socials-every-realm).
 * </ul>
 */
public final class SharedBackbone implements Backbone {

    private final WorldNode node;
    private final Endpoint endpoint;
    private final String realm;
    /** This world's realm's id, which scopes its players' presence. */
    private final int realmId;
    private final World self;
    private final Map<String, Account> accounts = new HashMap<>();
    /** The version of each account an account change's notification brought, by the account's id. */
    private final Map<Long, Long> versions = new HashMap<>();
    private final LongFunction<Peer> local;
    private final Supplier<? extends java.util.Collection<? extends Peer>> localPlayers;
    private final LongUnaryOperator epochOf;
    /**
     * Whether the world marks every change to what its players' presence carries ({@link #socialsChanged}); the
     * boundary then sends only theirs, and those whose session epoch moved.
     */
    private final boolean marked;
    /** Whether each marked boundary is checked against a comparison of every player: the test capability. */
    private boolean checkMarks;
    /** The players marked since the last boundary, by hash. Game thread. */
    private final fastrsc.world.LongMap<Boolean> changed = new fastrsc.world.LongMap<>();
    private long[] changedOrder = new long[16];
    private int changedCount;
    /** Hashes whose session epoch moved, from the store's threads. */
    private final java.util.concurrent.ConcurrentLinkedQueue<Long> epochsMoved = new java.util.concurrent.ConcurrentLinkedQueue<>();
    private Notice.Receiver world;
    /** What applies another world's staff orders to this world's players. */
    private fastrsc.server.social.StaffOrder.Receiver staff = o -> {};
    private java.util.function.Consumer<fastrsc.server.market.AuctionNews> auction = n -> {};
    private java.util.function.Consumer<fastrsc.server.social.MapSession> mapSessions = s -> {};
    private java.util.function.Consumer<String> mapYields = name -> {};
    /**
     * The place on the bus of the last message this world has applied, on a bus that keeps its messages; -1 on another
     * (D-socials-every-realm).
     */
    private long through;
    /** The world's log once it has one; standard error before. */
    private java.util.function.Consumer<String> log = System.err::println;
    /** The message kinds passed over as unknown, each logged once. */
    private final java.util.Set<Integer> unknownKinds = new java.util.HashSet<>();
    /** Players of other worlds, by hash, then by realm id: one session a realm. */
    private final Map<Long, TreeMap<Integer, RemotePeer>> remote = new HashMap<>();
    /** The realm of each world a presence came from, by number. */
    private final Map<Integer, Integer> realmOfWorld = new HashMap<>();
    /** This world's players' presence as last sent, by hash. */
    private final Map<Long, Wire.Presence> sent = new TreeMap<>();
    /** The friend and ignore lists as each peer last listed them, unsorted: an unchanged list is not sorted again. */
    private final Map<Long, long[][]> listed = new HashMap<>();
    private int privateMessagesSent;
    private long dropped;
    /** Whether this world has clans ({@code want_clans}). */
    private final boolean clansHere;
    /** The clans, on a world that has them; null on one that does not. */
    private final SharedClans clans;

    /**
     * @param stored every account of the deployment, as {@link fastrsc.backbone.store.PgCharacterStore#accounts} reads
     *     them for this realm, read after the node joined the bus
     * @param local this world's own player with a hash, null for none ({@code World.getPlayer(long)})
     * @param localPlayers this world's players in world-list order, as their peers
     * @param epochOf the session epoch this world holds for a player's hash
     * @param clansHere whether this world has clans: it then loads and follows the deployment's
     */
    public SharedBackbone(WorldNode node, List<Account> stored, LongFunction<Peer> local,
            Supplier<? extends java.util.Collection<? extends Peer>> localPlayers, LongUnaryOperator epochOf, boolean clansHere) {
        this(node, stored, local, localPlayers, epochOf, clansHere, false);
    }

    /**
     * @param marked whether the world tells {@link #socialsChanged} of every change to its players' friends, ignores,
     *     privacy settings and group, and {@link #epochMoved} of every change to a session epoch
     */
    public SharedBackbone(WorldNode node, List<Account> stored, LongFunction<Peer> local,
            Supplier<? extends java.util.Collection<? extends Peer>> localPlayers, LongUnaryOperator epochOf, boolean clansHere,
            boolean marked) {
        this.marked = marked;
        this.clansHere = clansHere;
        this.node = node;
        this.endpoint = node.endpoint();
        this.realm = node.realm();
        this.realmId = node.realmId();
        this.self = new World(node.number(), node.name());
        this.local = local;
        this.localPlayers = localPlayers;
        this.epochOf = epochOf;
        this.through = endpoint.readThrough() >= 0 ? endpoint.joined().head() : -1;
        for (Account a : stored) {
            put(a);
        }
        for (Message m : endpoint.joined().state()) {
            if (m.kind() == Wire.PRESENCE) {
                present(Wire.presence(m.body()));
            }
        }
        // After the join, so an op the record already holds is one this world reads again, which it passes over.
        this.clans = clansHere ? new SharedClans(endpoint, node.db(), this::onlineElsewhere, this::clanWorldOf) : null;
    }

    @Override
    public fastrsc.server.social.ClanBook clans() {
        return clans;
    }

    /** The world's log, for the failures of the bus's writer and reader, the clan writer and the heartbeat. */
    @Override
    public void log(java.util.function.Consumer<String> log) {
        this.log = log;
        node.log(log);
        endpoint.log(log);
        if (clans != null) {
            clans.log(log);
        }
    }

    /** A player of this name online on another world that has clans. */
    private boolean onlineElsewhere(String username) {
        return clanPeer(fastrsc.server.login.Logins.usernameToHash(username)) != null;
    }

    private int clanWorldOf(String username) {
        RemotePeer r = clanPeer(fastrsc.server.login.Logins.usernameToHash(username));
        return r != null ? r.presence().world() : 0;
    }

    /** The name's session on another world that has clans, the first realm's; null for none. */
    private RemotePeer clanPeer(long hash) {
        TreeMap<Integer, RemotePeer> of = remote.get(hash);
        if (of != null) {
            for (RemotePeer r : of.values()) {
                if (r.presence().clans()) {
                    return r;
                }
            }
        }
        return null;
    }

    /**
     * The name's presence elsewhere changed from {@code before}, its clan world's peer then: its clan, everywhere, hears
     * when it comes online or goes offline on a clan world.
     */
    private void remoteChanged(long hash, RemotePeer before) {
        RemotePeer after = clanPeer(hash);
        if (clans != null && (before != null) != (after != null) && clans.listener() != null) {
            clans.listener().elsewhere((after != null ? after : before).username(), after != null);
        }
    }

    /** The name's session in realm {@code realm} on another world; null for none. */
    private RemotePeer remote(long hash, int realm) {
        TreeMap<Integer, RemotePeer> of = remote.get(hash);
        return of == null ? null : of.get(realm);
    }

    private void putRemote(RemotePeer r) {
        remote.computeIfAbsent(r.usernameHash(), k -> new TreeMap<>()).put(r.presence().realm(), r);
        realmOfWorld.put(r.presence().world(), r.presence().realm());
    }

    private void removeRemote(long hash, int realm) {
        TreeMap<Integer, RemotePeer> of = remote.get(hash);
        if (of != null) {
            of.remove(realm);
            if (of.isEmpty()) {
                remote.remove(hash);
            }
        }
    }

    /** The name's session in this world's realm: this world's player, else another world's; null for none. */
    private Peer ownRealm(long hash) {
        Peer p = local.apply(hash);
        return p != null ? p : remote(hash, realmId);
    }

    /** The world's socials, which apply every notice. */
    public void receiver(Notice.Receiver r) {
        this.world = r;
    }

    @Override
    public void auctionReceiver(java.util.function.Consumer<fastrsc.server.market.AuctionNews> r) {
        this.auction = r;
    }

    @Override
    public void staffReceiver(fastrsc.server.social.StaffOrder.Receiver r) {
        this.staff = r;
    }

    @Override
    public void mapSessionReceiver(java.util.function.Consumer<fastrsc.server.social.MapSession> r) {
        this.mapSessions = r;
    }

    @Override
    public void mapYieldReceiver(java.util.function.Consumer<String> r) {
        this.mapYields = r;
    }

    /** A deliberate deviation (design §2, D-map-control). */
    @Override
    public void mapYield(int world, String name) {
        endpoint.post(Wire.mapYield(world, name));
    }

    /**
     * To every other world, not only the one this world sees a player on: a player whose login another world has
     * taken since its last boundary is not in this world's view yet. A character made goes under its realm, which
     * every world takes it with (docs/account-changes.md §4.8); a rename is the identity's, whose characters every
     * realm's staff index names, and an IP ban or mute and a chat filter list the deployment's
     * ({@code StaffOrder.IpSanctioned}, {@code FilterWordsChanged}).
     */
    @Override
    public void staffElsewhere(fastrsc.server.social.StaffOrder o) {
        String to = switch (o) {
            case fastrsc.server.social.StaffOrder.CharacterMade m -> m.realm();
            case fastrsc.server.social.StaffOrder.IpSanctioned _, fastrsc.server.social.StaffOrder.IpSanctionsCleared _,
                    fastrsc.server.social.StaffOrder.IpSanctionsReloaded _, fastrsc.server.social.StaffOrder.AccountChanged _,
                    fastrsc.server.social.StaffOrder.RenameParked _, fastrsc.server.social.StaffOrder.Told _,
                    fastrsc.server.social.StaffOrder.FilterWordsChanged _ -> "";
            case fastrsc.server.social.StaffOrder.CharacterEdit _, fastrsc.server.social.StaffOrder.AuctionDelete _ ->
                    throw new IllegalArgumentException("a staff edit is the website's to post");
        };
        endpoint.post(Message.of(Message.EVERY_WORLD, Wire.STAFF, Wire.staff(new Wire.Staff(to, o))));
    }

    /** {@code o} to every world of the deployment, this one among them, whatever their realm. */
    @Override
    public void staffEverywhere(fastrsc.server.social.StaffOrder o) {
        endpoint.post(Message.of(Message.ALL_WORLDS, Wire.STAFF, Wire.staff(new Wire.Staff("", o))));
    }

    /** An account made, or saved with its group, on this world: the index follows the store. */
    @Override
    public void put(Account a) {
        accounts.put(a.username().toLowerCase(Locale.ROOT), a);
    }

    /**
     * A rename made on this world: this world's index forgets the old name and takes the new one, the retirement first,
     * as a change of case alone is one key of an index. The other worlds take it from the rename's own notification,
     * which the store posts as the rename commits.
     */
    @Override
    public void renamed(String formerName, Account now) {
        accounts.remove(formerName.toLowerCase(Locale.ROOT));
        put(now);
    }

    /**
     * An account change's state into the index, when it is later than the last such state this world took of the account:
     * its name, a former name retired first, its former name and its rank.
     */
    @Override
    public boolean changed(fastrsc.server.social.StaffOrder.AccountChanged a) {
        fastrsc.server.persist.CharacterStore.AccountState s = a.state();
        Long had = versions.get(s.id());
        if (had != null && had >= s.version()) {
            return false;
        }
        versions.put(s.id(), s.version());
        if (a.previousName() != null) {
            accounts.remove(a.previousName().toLowerCase(Locale.ROOT));
        }
        put(new Account(s.username(), s.formerName(), s.rank()));
        return true;
    }

    /** Notices that arrived for a player no longer online anywhere this world can see. */
    public long dropped() {
        return dropped;
    }

    public World world() {
        return self;
    }

    @Override
    public Account account(String username) {
        return accounts.get(username.toLowerCase(Locale.ROOT));
    }

    @Override
    public Peer online(long usernameHash) {
        Peer p = ownRealm(usernameHash);
        if (p != null) {
            return p;
        }
        TreeMap<Integer, RemotePeer> of = remote.get(usernameHash);
        return of == null ? null : of.firstEntry().getValue();
    }

    @Override
    public List<Peer> sessions(long usernameHash) {
        Peer own = ownRealm(usernameHash);
        TreeMap<Integer, RemotePeer> of = remote.get(usernameHash);
        if (of == null) {
            return own == null ? List.of() : List.of(own);
        }
        List<Peer> out = new ArrayList<>(of.size() + 1);
        if (own != null) {
            out.add(own);
        }
        for (Map.Entry<Integer, RemotePeer> e : of.entrySet()) {
            if (e.getKey() != realmId) {
                out.add(e.getValue());
            }
        }
        return out;
    }

    /**
     * This world's own count, the 24 bits a 235 client is sent beside the world's number (Payload235Generator.java:
     * 523-531), which together tell its messages apart across the deployment.
     */
    @Override
    public int nextPrivateMessage() {
        return ++privateMessagesSent;
    }

    @Override
    public void publish(Notice n) {
        refresh(Wire.subject(n));
        world.everyone(n);
        endpoint.post(Message.of(Message.EVERY_WORLD, Wire.NOTICE_ALL, Wire.notice(0, n)));
    }

    /** A global chat line, to every other world, where it applies at that world's next tick boundary. */
    @Override
    public void elsewhere(Notice.GlobalMessage n) {
        endpoint.post(Message.of(Message.EVERY_WORLD, Wire.NOTICE_ALL, Wire.notice(0, n)));
    }

    @Override
    public void send(long to, Notice n) {
        refresh(Wire.subject(n));
        for (Peer session : sessions(to)) {
            deliver(session, n);
        }
    }

    @Override
    public void sendTo(Peer session, Notice n) {
        refresh(Wire.subject(n));
        deliver(session, n);
    }

    @Override
    public boolean twins(long usernameHash, long session, Notice.SocialChange change) {
        refresh(usernameHash);
        endpoint.postAheadOfHeld(Wire.socials(usernameHash, session, change));
        return true;
    }

    @Override
    public java.util.OptionalLong readThrough() {
        return through < 0 ? java.util.OptionalLong.empty() : java.util.OptionalLong.of(through);
    }

    /** The tick's held presences, to the bus. */
    @Override
    public void tickEnd() {
        endpoint.release();
    }

    private void deliver(Peer session, Notice n) {
        if (session instanceof RemotePeer r) {
            endpoint.post(Message.of(r.world().number(), Wire.NOTICE_ONE, Wire.notice(r.usernameHash(), n)));
        } else {
            world.one(session.usernameHash(), n);
        }
    }

    /**
     * Applies what has arrived from other worlds, in the bus's order, then sends what changed in this world's players
     * that no notice carried (a friend added that nobody was told of).
     */
    @Override
    public void tickBoundary() {
        if (clans != null) {
            clans.begin();
        }
        for (Endpoint.Delivery d : endpoint.arrived()) {
            switch (d) {
                case Endpoint.Delivery.Received r -> {
                    if (through >= 0) {
                        through = r.message().id();
                    }
                    received(r.message());
                }
                case Endpoint.Delivery.WorldDown w -> worldDown(w.world(), w.instance());
                case Endpoint.Delivery.Resync s -> {
                    if (through >= 0) {
                        // Every change to a name's socials between the last message applied and the snapshot's head is
                        // lost to this world.
                        through = s.snapshot().head();
                        world.socialsLost();
                    }
                    resync(s.snapshot());
                }
            }
        }
        if (clans != null) {
            clans.settle();
        }
        sweep();
        endpoint.release();
    }

    /**
     * Lockstep: sends what changed in this world's players this tick, then writes everything posted. A host that steps
     * worlds calls it after every world's tick and before any world reads, so a change made in a tick reaches every
     * world at its next boundary, as a notice does. Game thread, between ticks.
     */
    public java.util.concurrent.CompletableFuture<Void> flush() {
        sweep();
        if (clans == null) {
            return endpoint.flush();
        }
        // What was posted before the clans' writes goes first, as each world's posts keep their order.
        endpoint.flush().join();
        clans.drain();
        return endpoint.flush();
    }

    /** Lockstep: everything on the bus for this world has arrived, to apply at the next boundary. */
    public java.util.concurrent.CompletableFuture<Void> catchUp() {
        return endpoint.catchUp();
    }

    @Override
    public void socialsChanged(long usernameHash) {
        if (changed.put(usernameHash, Boolean.TRUE) == null) {
            if (changedCount == changedOrder.length) {
                changedOrder = Arrays.copyOf(changedOrder, changedCount * 2);
            }
            changedOrder[changedCount++] = usernameHash;
        }
    }

    /** The session epoch this world holds for that hash moved. Any thread. */
    public void epochMoved(long usernameHash) {
        epochsMoved.add(usernameHash);
    }

    private void sweep() {
        java.util.Collection<? extends Peer> players = localPlayers.get();
        if (!marked) {
            sweepAll(players);
            return;
        }
        for (Long h; (h = epochsMoved.poll()) != null; ) {
            socialsChanged(h);
        }
        if (changedCount > 0) {
            // Only a changed player's presence can differ from what was sent; theirs go in world-list order.
            Peer[] due = new Peer[changedCount];
            int n = 0;
            for (int i = 0; i < changedCount; i++) {
                Peer p = local.apply(changedOrder[i]);
                if (p != null) {
                    due[n++] = p;
                }
            }
            changed.clear();
            changedCount = 0;
            Arrays.sort(due, 0, n, java.util.Comparator.comparingInt(Peer::index));
            for (int i = 0; i < n; i++) {
                refresh(due[i].usernameHash(), due[i]);
            }
        }
        // Each player's presence is sent at its login and retired at its logout; any more than the players here are
        // presences of players gone, retired as the full sweep retires them.
        if (sent.size() > players.size()) {
            sweepAll(players);
        }
        if (checkMarks) {
            for (Peer p : players) {
                if (stale(p)) {
                    throw new IllegalStateException("the presence of " + p.username() + " changed unmarked: a comparison of every"
                            + " player would send it again");
                }
            }
        }
    }

    @Override
    public void checkMarks(boolean check) {
        this.checkMarks = check;
    }

    /**
     * Whether {@code p}'s presence differs from what was last sent for it, as {@link #refresh} would find, without sending.
     * The epoch is left out: the store moves it on its own threads and queues the move for the next boundary.
     */
    private boolean stale(Peer p) {
        long hash = p.usernameHash();
        Wire.Presence was = sent.get(hash);
        if (was == null) {
            return true;
        }
        long[] f = p.friendHashes().clone();
        long[] g = p.ignoreHashes().clone();
        Arrays.sort(f);
        Arrays.sort(g);
        Wire.Presence now = new Wire.Presence(hash, was.epoch(), self.number(), endpoint.instance(), self.name(), p.username(),
                p.formerName(), p.blockPrivate(), p.isMod(), p.hasElevatedPrivileges(), p.icon(), p.index(), f, g, clansHere, realmId);
        return !now.sameAs(was);
    }

    /** Every player's presence compared, and every one sent for a player no longer here retired, in hash order. */
    private void sweepAll(java.util.Collection<? extends Peer> players) {
        java.util.Set<Long> here = new java.util.HashSet<>();
        for (Peer p : players) {
            here.add(p.usernameHash());
            refresh(p.usernameHash(), p);
        }
        for (Long hash : List.copyOf(sent.keySet())) {
            if (!here.contains(hash)) {
                refresh(hash, null);
            }
        }
    }

    private void received(Message m) {
        switch (m.kind()) {
            case Wire.PRESENCE -> {
                if (m.key().retire()) {
                    long hash = m.key().key();
                    RemotePeer r = remote(hash, m.key().scope());
                    if (r != null && r.presence().epoch() <= m.key().epoch()) {
                        RemotePeer clan = clanPeer(hash);
                        removeRemote(hash, m.key().scope());
                        remoteChanged(hash, clan);
                    }
                } else {
                    present(Wire.presence(m.body()));
                }
            }
            case Wire.NOTICE_ALL -> {
                Notice n = arrived(Wire.notice(m.body()), m.from());
                if (n != null) {
                    world.everyone(n);
                }
            }
            case Wire.NOTICE_ONE -> {
                Notice n = arrived(Wire.notice(m.body()), m.from());
                if (n != null) {
                    world.one(Wire.noticeTo(m.body()), n);
                }
            }
            case Wire.ACCOUNT -> {
                // An account made elsewhere: registered on another world, imported, or made by the tools.
                Wire.Account a = Wire.account(m.body());
                put(new Account(a.username(), a.formerName(), a.groupId()));
            }
            case Wire.STAFF -> {
                Wire.Staff s;
                try {
                    s = Wire.staff(m.body());
                } catch (IllegalArgumentException e) {
                    // An order a newer jar has and this one does not.
                    passOver(m);
                    return;
                }
                if (s.order() instanceof fastrsc.server.social.StaffOrder.AccountChanged a) {
                    if (changed(a)) {
                        // A kick and the target's lines are this world's only while its player holds the session the
                        // change read.
                        // A name online in two realms has a session on a world of each: the other's is kicked with the
                        // change's kick, told nothing.
                        long epoch = epochOf.applyAsLong(fastrsc.server.login.Logins.usernameToHash(a.state().username()));
                        boolean held = a.heldWorld() == self.number() && a.heldEpoch() == epoch;
                        fastrsc.server.social.StaffOrder.Held also = a.alsoKicked().stream()
                                .filter(h -> h.world() == self.number() && h.epoch() == epoch).findFirst().orElse(null);
                        staff.apply(held ? a : also != null ? a.kickedAt(also)
                                : new fastrsc.server.social.StaffOrder.AccountChanged(a.state(), a.previousName(), 0, 0, false, List.of(),
                                        a.world(), false));
                    }
                } else if (s.order() instanceof fastrsc.server.social.StaffOrder.RenameParked r) {
                    if (r.heldWorld() == self.number()) {
                        staff.apply(r);
                    }
                } else if (s.order() instanceof fastrsc.server.social.StaffOrder.CharacterEdit e) {
                    if (e.world() == self.number()) {
                        staff.apply(e);
                    }
                } else if (s.order() instanceof fastrsc.server.social.StaffOrder.AuctionDelete d) {
                    if (d.world() == self.number()) {
                        staff.apply(d);
                    }
                } else if (s.realm().isEmpty() || s.realm().equals(realm)
                        || s.order() instanceof fastrsc.server.social.StaffOrder.CharacterMade) {
                    staff.apply(s.order());
                }
            }
            case Wire.AUCTION -> {
                fastrsc.server.market.AuctionNews n;
                try {
                    n = Wire.auction(m.body());
                } catch (IllegalArgumentException e) {
                    passOver(m);
                    return;
                }
                if (n.realm().equals(realm)) {
                    auction.accept(n);
                }
            }
            case Wire.MAP_SESSION -> {
                fastrsc.server.social.MapSession s;
                try {
                    s = Wire.mapSession(m.body());
                } catch (java.io.UncheckedIOException e) {
                    passOver(m);
                    return;
                }
                mapSessions.accept(s);
            }
            case Wire.SOCIALS -> {
                Wire.Social c;
                try {
                    c = Wire.socials(m.body());
                } catch (java.io.UncheckedIOException e) {
                    passOver(m);
                    return;
                }
                boolean here = m.from() == self.number() && m.instance() == endpoint.instance();
                world.social(c.hash(), m.id(), here ? c.session() : null, c.change());
            }
            case Wire.MAP_YIELD -> {
                String name;
                try {
                    name = Wire.mapYield(m.body());
                } catch (java.io.UncheckedIOException e) {
                    passOver(m);
                    return;
                }
                mapYields.accept(name);
            }
            case Wire.CLAN, Wire.CLAN_INVITE, Wire.CLAN_NOTE -> {
                if (clans != null) {
                    clans.received(m);
                }
            }
            default -> passOver(m);
        }
    }

    /**
     * A message of a kind this jar does not have, which a world on a newer jar sends: passed over and logged once a
     * kind, so worlds of two versions run side by side through an upgrade.
     */
    private void passOver(Message m) {
        if (unknownKinds.add(m.kind())) {
            log.accept("the bus: a message of kind " + m.kind() + " from world " + m.from() + " is not one this jar knows:"
                    + " passed over, as every later one of the kind will be");
        }
    }

    private void present(Wire.Presence p) {
        RemotePeer had = remote(p.hash(), p.realm());
        if (had == null || had.presence().epoch() <= p.epoch()) {
            RemotePeer clan = clanPeer(p.hash());
            putRemote(new RemotePeer(p));
            remoteChanged(p.hash(), clan);
        }
    }

    /**
     * A notice from world {@code from} as this world applies it, or null. A notice about a player applies only while the
     * session {@link #online} gives is the one on that world, else that one's own notice tells the change: a login, a
     * privacy change, a friend update ({@code D-pm-every-realm}). A logout applies where the session was the one shown:
     * from a world of this realm, or while the name has no session in this realm. A login whose subject is online nowhere
     * this world can see is dropped. A block-private change spares the player at the changer's index only on the
     * changer's own world (PlayerSettings.java:57-63); no player here is that one. A global line from a world of another
     * realm is marked so: its sender's name here is another session.
     */
    private Notice arrived(Notice n, int from) {
        return switch (n) {
            case Notice.LoggedIn li when online(li.usernameHash()) == null -> {
                dropped++;
                yield null;
            }
            case Notice.LoggedIn li -> shownFrom(li.usernameHash(), from) ? n : null;
            case Notice.LoggedOut lo -> shownAfterLogout(lo.usernameHash(), realmOfWorld.getOrDefault(from, realmId)) ? n : null;
            case Notice.PrivateBlockChanged pc -> shownFrom(pc.usernameHash(), from)
                    ? new Notice.PrivateBlockChanged(pc.usernameHash(), pc.username(), pc.formerName(), -1) : null;
            case Notice.FriendUpdate fu -> shownFrom(fu.about(), from) ? n : null;
            case Notice.GlobalMessage gm when realmOfWorld.getOrDefault(from, realmId) != realmId -> new Notice.GlobalMessage(
                    gm.channel(), gm.from(), gm.fromName(), gm.fromGroup(), gm.fromPreferredIcon(), gm.message(), true);
            default -> n;
        };
    }

    /** Whether the session {@link #online} gives for the name is world {@code from}'s, or the name is offline. */
    private boolean shownFrom(long hash, int from) {
        Peer shown = online(hash);
        return shown == null || shown instanceof RemotePeer r && r.presence().world() == from;
    }

    /** Whether a logout of the name's session in realm {@code realm} changes what its friends here are shown. */
    private boolean shownAfterLogout(long hash, int realm) {
        return realm == realmId || ownRealm(hash) == null;
    }

    /** Every player of the instance goes, and reads as logged out here where it was the one shown, in hash order. */
    private void worldDown(int number, long instance) {
        List<RemotePeer> gone = new ArrayList<>();
        for (TreeMap<Integer, RemotePeer> of : remote.values()) {
            for (RemotePeer r : of.values()) {
                if (r.presence().world() == number && r.presence().instance() == instance) {
                    gone.add(r);
                }
            }
        }
        gone.sort((a, b) -> Long.compare(a.usernameHash(), b.usernameHash()));
        for (RemotePeer r : gone) {
            RemotePeer clan = clanPeer(r.usernameHash());
            removeRemote(r.usernameHash(), r.presence().realm());
            if (shownAfterLogout(r.usernameHash(), r.presence().realm())) {
                world.everyone(new Notice.LoggedOut(r.usernameHash(), r.username(), r.formerName()));
            }
            remoteChanged(r.usernameHash(), clan);
        }
    }

    /**
     * Starts over from a snapshot: who is gone reads as logged out, who is new as logged in, each in hash order, each
     * where it changes what is shown, as {@link #arrived} applies them.
     */
    private void resync(Endpoint.Snapshot s) {
        Map<Long, TreeMap<Integer, RemotePeer>> before = new TreeMap<>();
        Map<Long, RemotePeer> clansBefore = new HashMap<>();
        for (Map.Entry<Long, TreeMap<Integer, RemotePeer>> e : remote.entrySet()) {
            before.put(e.getKey(), new TreeMap<>(e.getValue()));
            clansBefore.put(e.getKey(), clanPeer(e.getKey()));
        }
        remote.clear();
        for (Message m : s.state()) {
            if (m.kind() == Wire.PRESENCE) {
                Wire.Presence p = Wire.presence(m.body());
                RemotePeer had = remote(p.hash(), p.realm());
                if (had == null || had.presence().epoch() <= p.epoch()) {
                    putRemote(new RemotePeer(p));
                }
            }
        }
        for (Long h : new java.util.TreeSet<>(java.util.stream.Stream.concat(before.keySet().stream(), remote.keySet().stream()).toList())) {
            remoteChanged(h, clansBefore.get(h));
        }
        for (Map.Entry<Long, TreeMap<Integer, RemotePeer>> e : before.entrySet()) {
            for (RemotePeer r : e.getValue().values()) {
                if (remote(e.getKey(), r.presence().realm()) == null && shownAfterLogout(e.getKey(), r.presence().realm())) {
                    world.everyone(new Notice.LoggedOut(r.usernameHash(), r.username(), r.formerName()));
                }
            }
        }
        for (Map.Entry<Long, TreeMap<Integer, RemotePeer>> e : new TreeMap<>(remote).entrySet()) {
            TreeMap<Integer, RemotePeer> had = before.get(e.getKey());
            for (RemotePeer r : e.getValue().values()) {
                if ((had == null || !had.containsKey(r.presence().realm())) && online(e.getKey()) == r) {
                    world.everyone(new Notice.LoggedIn(r.usernameHash()));
                }
            }
        }
    }

    private void refresh(long hash) {
        refresh(hash, local.apply(hash));
    }

    /**
     * Sends the presence of {@code p}, this world's player with that hash, if it changed since last sent; with no such
     * player, retires what was sent.
     */
    private void refresh(long hash, Peer p) {
        Wire.Presence was = sent.get(hash);
        if (p == null) {
            listed.remove(hash);
            if (was != null) {
                sent.remove(hash);
                endpoint.post(Message.of(Message.EVERY_WORLD, Wire.PRESENCE, new byte[0]).keyed(hash, realmId, was.epoch(), true));
            }
            return;
        }
        long[] friends = p.friendHashes();
        long[] ignores = p.ignoreHashes();
        if (friends == null || ignores == null) {
            throw new IllegalStateException("a cross-world backbone replicates each player's friends and ignores: the peer of "
                    + p.username() + " does not list them (Peer.friendHashes, Peer.ignoreHashes)");
        }
        // A player still here whose session the store no longer holds is logging out: its final save committed before
        // the answer reached this thread. It keeps the epoch it was sent with, so its logout's retire, at that epoch,
        // takes its presence off every other world, which pass over a presence or a retire at an earlier epoch than
        // theirs.
        long epoch = epochOf.applyAsLong(hash);
        if (epoch == 0 && was != null) {
            epoch = was.epoch();
        }
        long[][] lists = listed.get(hash);
        boolean sameLists = was != null && lists != null && Arrays.equals(lists[0], friends) && Arrays.equals(lists[1], ignores);
        Wire.Presence now;
        if (sameLists) {
            now = new Wire.Presence(hash, epoch, self.number(), endpoint.instance(), self.name(), p.username(),
                    p.formerName(), p.blockPrivate(), p.isMod(), p.hasElevatedPrivileges(), p.icon(), p.index(), was.friends(),
                    was.ignores(), clansHere, realmId);
        } else {
            listed.put(hash, new long[][] {friends.clone(), ignores.clone()});
            long[] f = friends.clone();
            long[] g = ignores.clone();
            Arrays.sort(f);
            Arrays.sort(g);
            now = new Wire.Presence(hash, epoch, self.number(), endpoint.instance(), self.name(), p.username(),
                    p.formerName(), p.blockPrivate(), p.isMod(), p.hasElevatedPrivileges(), p.icon(), p.index(), f, g, clansHere, realmId);
        }
        if (now.sameAs(was)) {
            return;
        }
        sent.put(hash, now);
        Message m = Message.of(Message.EVERY_WORLD, Wire.PRESENCE, Wire.presence(now)).keyed(hash, realmId, now.epoch(), false);
        // Sent again within its session, it changes only what every other world keeps of this world's player: two in a
        // row leave a world with the later, so the bus may write the later alone (Endpoint.hold). The first of a session
        // goes as it is: it can bring the player online elsewhere.
        if (was != null && was.epoch() == now.epoch()) {
            endpoint.hold(m);
        } else {
            endpoint.post(m);
        }
    }

    /** A player of another world, as its presence last read. */
    record RemotePeer(Wire.Presence presence) implements Peer {

        @Override
        public long usernameHash() {
            return presence.hash();
        }

        @Override
        public String username() {
            return presence.username();
        }

        @Override
        public String formerName() {
            return presence.formerName();
        }

        @Override
        public int blockPrivate() {
            return presence.blockPrivate();
        }

        @Override
        public boolean friendsWith(long usernameHash) {
            return Arrays.binarySearch(presence.friends(), usernameHash) >= 0;
        }

        @Override
        public boolean ignoring(long usernameHash) {
            return Arrays.binarySearch(presence.ignores(), usernameHash) >= 0;
        }

        @Override
        public boolean isMod() {
            return presence.mod();
        }

        @Override
        public boolean hasElevatedPrivileges() {
            return presence.elevated();
        }

        @Override
        public int icon() {
            return presence.icon();
        }

        @Override
        public int index() {
            return presence.index();
        }

        @Override
        public World world() {
            return new World(presence.world(), presence.worldName());
        }

        @Override
        public long[] friendHashes() {
            return presence.friends().clone();
        }

        @Override
        public long[] ignoreHashes() {
            return presence.ignores().clone();
        }
    }
}

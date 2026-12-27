package fastrsc.server.social;

/**
 * What a world's socials read and reach beyond themselves: the accounts that exist, who is online where, the private
 * message count, and the players of every world. Design §8 makes socials deployment-wide; {@link LocalBackbone} is the
 * in-JVM single-world implementation, which does what upstream does within its one world. A cross-world implementation
 * keeps the same contract:
 *
 * <ul>
 *   <li>{@link #account} and {@link #online} answer at once, from an in-memory view the game thread may read while it
 *       ticks: upstream asks its database and its own world list in the same tick (FriendHandler.java:40, :65).
 *   <li>{@link #publish} and {@link #send} hand a {@link Notice} to the worlds it concerns. On another world it applies at
 *       that world's next tick boundary (design §8, an outbox and {@code NOTIFY}); on this world it applies at once, as
 *       upstream writes to the other player there and then.
 *   <li>Every value a notice carries is data, so it can cross a process.
 * </ul>
 */
public interface Backbone {

    /**
     * {@code getProperUsernameCapitalization} (MySqlQueries.java:95): the account whose username equals {@code username}
     * ignoring case, as its last save left it; null for none.
     */
    Account account(String username);

    /**
     * {@code World.getPlayer(usernameHash)} across the deployment: the player online with this hash, or null. A name may
     * be online once in each realm: the session given is this world's player, else the one in this world's realm, else
     * another realm's, the one a friend's status shows. A deliberate deviation (design §2, D-pm-every-realm).
     */
    Peer online(long usernameHash);

    /**
     * Every session of the name online in the deployment, one a realm, {@link #online}'s first; empty when it is offline.
     */
    default java.util.List<Peer> sessions(long usernameHash) {
        Peer p = online(usernameHash);
        return p == null ? java.util.List.of() : java.util.List.of(p);
    }

    /** Applies {@code n} to the player of the one session {@code session}, of {@link #sessions}. */
    default void sendTo(Peer session, Notice n) {
        send(session.usernameHash(), n);
    }

    /**
     * A change the name's session numbered {@code session} on this world made to its socials, to every world, this one
     * too: each applies it to its player of the name at its place on the bus ({@link Notice.Receiver#social}); whether it
     * went. One world's backbone sends none. A deliberate deviation (design §2, D-socials-every-realm).
     */
    default boolean twins(long usernameHash, long session, Notice.SocialChange change) {
        return false;
    }

    /**
     * The place on the bus of the last message this world has applied, on a bus that keeps its messages, which a login's
     * claim reads the name's changes from; empty on another. A deliberate deviation (design §2, D-socials-every-realm).
     */
    default java.util.OptionalLong readThrough() {
        return java.util.OptionalLong.empty();
    }

    /** {@code Server.incrementPrivateMessagesSent} (Server.java:1285-1287): one more, and the count after it. */
    int nextPrivateMessage();

    /** Applies {@code n} on every world, to its players in world-list order. */
    void publish(Notice n);

    /**
     * Applies {@code n} to the player with hash {@code to}, on the world it is online on, once to each of its sessions;
     * nothing when it is offline.
     */
    void send(long to, Notice n);

    /**
     * Applies {@code n} on every other world its channel reaches, at that world's next tick boundary, and never here: a
     * global chat line, which its own world queues itself. One world's backbone reaches none.
     */
    default void elsewhere(Notice.GlobalMessage n) {}

    /**
     * Hands {@code o} to the other worlds it concerns, which apply it at their next tick boundary; never here. One
     * world's backbone reaches none.
     */
    default void staffElsewhere(StaffOrder o) {}

    /** Hands {@code o} to every world, this one among them, each applying it at its next tick boundary. */
    default void staffEverywhere(StaffOrder o) {}

    /** What applies another world's staff orders to this world's players. One world's backbone gets none. */
    default void staffReceiver(StaffOrder.Receiver r) {}

    /**
     * What applies the other worlds' news of this realm's auction house, at a tick boundary (docs/auction-house.md §3). One
     * world's backbone gets none.
     */
    default void auctionReceiver(java.util.function.Consumer<fastrsc.server.market.AuctionNews> r) {}

    /**
     * What hears the website sessions' news for the JVM's map links ({@link MapSession}), at a tick boundary. One world's
     * backbone gets none.
     */
    default void mapSessionReceiver(java.util.function.Consumer<MapSession> r) {}

    /**
     * Asks world {@code world} to log out its player {@code name}, should a map control play it: a direct login of the
     * character here takes it over (docs/2026-11-24-world-map.md §7.8). One world's backbone has no other world to ask.
     * A deliberate deviation (design §2, D-map-control).
     */
    default void mapYield(int world, String name) {}

    /** What hears the other worlds' {@link #mapYield} for this one, at a tick boundary. One world's backbone gets none. */
    default void mapYieldReceiver(java.util.function.Consumer<String> r) {}

    /** The clans this world's players see: the deployment's, or null for a world on its own, which keeps its own. */
    default ClanBook clans() {
        return null;
    }

    /**
     * The world's tick boundary, on its game thread: a backbone that spans worlds applies what has arrived from them
     * here, and sends what changed in this world's players. One world's backbone does nothing.
     */
    default void tickBoundary() {}

    /** The tick's end: what the backbone held of the tick's changes to this world's players goes to the bus. */
    default void tickEnd() {}

    /** An account made, or saved with its group, on this world: the account index follows the store. */
    default void put(Account a) {}

    /**
     * An account renamed on this world: the index forgets the old name and has the account under its new one, here and
     * on every other world.
     */
    default void renamed(String formerName, Account now) {}

    /**
     * This world's player with that hash changed what another world reads of it: its friends, its ignores, a privacy
     * setting or its group. A backbone that replicates players sends their presence again at its next boundary.
     */
    default void socialsChanged(long usernameHash) {}

    /**
     * Under the test capability: after each boundary's sends, a backbone that sends only the marked players checks that a
     * comparison of every player would send nothing more, so a change left unmarked fails where it happens.
     */
    default void checkMarks(boolean check) {}

    /**
     * Where what the backbone does off the game thread logs its failures: the world's log. One world's backbone does
     * nothing there.
     */
    default void log(java.util.function.Consumer<String> log) {}

    /**
     * An account change's state into the account index, when it is later than the last this world took of the
     * account; whether it was. A world on its own takes every one.
     */
    default boolean changed(StaffOrder.AccountChanged a) {
        put(new Account(a.state().username(), a.state().formerName(), a.state().rank()));
        return true;
    }

    /** An account as the players table keeps it: its username, its former name ("" for none) and its group. */
    record Account(String username, String formerName, int groupId) {}

    /** A world of the deployment: its number, unique across the deployment, and its name. */
    record World(int number, String name) {}
}

package fastrsc.server.social;

/**
 * A player online somewhere in the deployment, as another player's socials read it: what upstream reads off the other
 * {@code Player} when it decides a friend's status, a private message's delivery or a privacy change's reach
 * (ActionSender.java:575-590, GameStateUpdater.java:1331-1346). On the player's own world it is the player itself; across
 * worlds, the presence the backbone replicates.
 */
public interface Peer {

    long usernameHash();

    String username();

    /** {@code getFormerName}: "" for an account never renamed. */
    String formerName();

    /** {@code PRIVACY_BLOCK_PRIVATE_MESSAGES} as a custom client sets it: 0 none, 1 non-friends, 2 all. */
    int blockPrivate();

    /** {@code getSocial().isFriendsWith}. */
    boolean friendsWith(long usernameHash);

    /** {@code getSocial().isIgnoring}. */
    boolean ignoring(long usernameHash);

    boolean isMod();

    boolean hasElevatedPrivileges();

    /** {@code Player.getIcon}, which a private message from it carries (Player.java:3519-3560). */
    int icon();

    /** {@code getIndex}: its server index on its own world. */
    int index();

    /**
     * The world it is on, when that is another world of the deployment; null on the reader's own world. A friend's
     * status names it: its number to every client, its name to the custom client too (design §8).
     */
    default Backbone.World world() {
        return null;
    }

    /**
     * The hashes {@link #friendsWith} holds, for a backbone that replicates this player to other worlds; null when this
     * peer cannot list them, which such a backbone refuses.
     */
    default long[] friendHashes() {
        return null;
    }

    /** The hashes {@link #ignoring} holds, as {@link #friendHashes}. */
    default long[] ignoreHashes() {
        return null;
    }
}

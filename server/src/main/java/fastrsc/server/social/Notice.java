package fastrsc.server.social;

/**
 * What one player's socials do to players elsewhere, as data: each is applied by the world the receiving player is on,
 * through its {@link Receiver}.
 */
public sealed interface Notice {

    /** {@code World.registerPlayer}'s {@code alertOfLogin} to every player (World.java:680-682). */
    record LoggedIn(long usernameHash) implements Notice {}

    /**
     * {@code PlayerSaveRequest.updateFriendsLists}' {@code alertOfLogout} to every player (PlayerSaveRequest.java:75-79),
     * once the player has left the world list, so it reads as offline.
     */
    record LoggedOut(long usernameHash, String username, String formerName) implements Notice {}

    /**
     * {@code PlayerSettings.setPrivacySetting(PRIVACY_BLOCK_PRIVATE_MESSAGES)}: a friend update to every player who has
     * this one as a friend but the one at {@code index} (PlayerSettings.java:57-63). The index is the player's own server
     * index, or upstream's default 0 for a player still loading.
     */
    record PrivateBlockChanged(long usernameHash, String username, String formerName, int index) implements Notice {}

    /** {@code ActionSender.sendFriendUpdate(to, about, name, formerName)}: the recipient's world works out the status. */
    record FriendUpdate(long about, String name, String formerName) implements Notice {}

    /**
     * {@code ActionSender.sendPrivateMessageReceived(to, sender, message, false)}, counted by {@link Backbone#nextPrivateMessage}:
     * the sender's icon for each kind of client (ActionSender.java:1318) and its world's number (:1297).
     */
    record PrivateMessage(long from, String fromName, int fromIcon, String message, int fromIconAuthentic, int fromWorld)
            implements Notice {}

    /**
     * {@code World.addGlobalMessage}'s line (World.java:1081-1112, FriendHandler.java:177-185) from a player of another
     * world: queued by every world of its {@link Channel} that has the global friend, and shown in that world's
     * global-message phase as its own would be. The sender's name, group and chosen icon ({@code ::set_icon}, -1 for
     * none) are as its own world had them; a player reading global chat as private messages is sent the icon they give
     * (ActionSender.java:1318). {@code otherRealm} is not on the wire: the receiving world sets it for a line from a
     * world of another realm.
     */
    record GlobalMessage(Channel channel, long from, String fromName, int fromGroup, int fromPreferredIcon, String message,
            boolean otherRealm) implements Notice {}

    /**
     * A change a player made to the name's socials, for the name's sessions in the other realms, which make it too
     * ({@link Backbone#twins}): the friends, the ignores and the privacy settings are the name's, the same in every realm.
     * A deliberate deviation (design §2, D-socials-every-realm).
     */
    record Socials(long usernameHash, SocialChange change) implements Notice {}

    /** What a {@link Socials} carries. */
    sealed interface SocialChange {
        /** {@code name} added as a friend, its former name {@code formerName}. */
        record FriendAdded(long hash, String name, String formerName) implements SocialChange {}

        record FriendRemoved(long hash) implements SocialChange {}

        /** One more listing of {@code hash} on the ignore list. */
        record IgnoreAdded(long hash, long formerHash) implements SocialChange {}

        /** A delayed ignore's listing, which comes off at {@code expires}, wall time in ms. */
        record DelayedIgnoreAdded(long hash, long expires) implements SocialChange {}

        /** One listing of {@code hash} taken off the ignore list. */
        record IgnoreRemoved(long hash) implements SocialChange {}

        /** Privacy setting {@code setting} (0 chat, 1 private messages, 2 trade, 3 duel) set to {@code value}. */
        record PrivacyChanged(int setting, int value) implements SocialChange {}
    }

    /**
     * Which worlds a {@link GlobalMessage} reaches besides the sender's. Only {@link #GLOBAL} exists; a realm chat would
     * be another value that reaches only the sender's realm, and a world chat one that never leaves its world.
     */
    enum Channel {
        /** Every world of every realm (design §8). */
        GLOBAL
    }

    /** A world's socials: what applies a notice to its players. */
    interface Receiver {
        /** Applies {@code n} to every player of this world, in world-list order. */
        void everyone(Notice n);

        /** Applies {@code n} to the player of this world with hash {@code to}, if it is here. */
        void one(long to, Notice n);

        /**
         * A change to the name's socials at {@code at} on the bus, which this world's session numbered {@code session} made,
         * null for another world's (D-socials-every-realm).
         */
        default void social(long usernameHash, long at, Long session, SocialChange change) {}

        /** The bus lost changes this world had yet to read (D-socials-every-realm). */
        default void socialsLost() {}
    }
}

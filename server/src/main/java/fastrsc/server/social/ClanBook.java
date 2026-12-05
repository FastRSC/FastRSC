package fastrsc.server.social;

/**
 * The clans a world's players see and change (design §8: clans span realms and worlds; a clan's members are
 * identities). {@link LocalClanBook} is a world on its own, upstream's scope; a deployment's book is every clan world's,
 * and keeps the same contract:
 *
 * <ul>
 *   <li>{@link #state} answers at once, from memory, as upstream's {@code ClanManager} does. It already holds every op
 *       this world submitted, in the order submitted.
 *   <li>{@link #submit} applies an op here at once and sends it to every other clan world, which applies it at its next
 *       tick boundary through {@link Listener#arrived}, in one order for every world.
 *   <li>Where two worlds' ops race, the deployment's order decides, and a world whose players were shown otherwise is
 *       told through {@link Listener#reconciled}.
 * </ul>
 *
 * Game thread only.
 */
public interface ClanBook {

    ClanState state();

    /** Applies {@code op}, which {@link ClanState#refusal} accepts here, and sends it to every other clan world. */
    ClanState.Effect submit(ClanOp op);

    /** Whether the member of this name is online on another world that has clans. */
    boolean onlineElsewhere(String username);

    /**
     * Hands an invitation to the world {@code invited} is on, when that is another world with clans: there it is made as
     * upstream's {@code createClanInvite} makes one (ClanInvite.java:18-70), through {@link Listener#invited}. False when
     * {@code invited} is online on no other clan world.
     */
    boolean invite(String inviter, int inviterGroup, String invited);

    /** Shows {@code line} to the player of this name on the other world it is on; nothing when it is on none. */
    void note(String to, Note line);

    /** Where this world's players hear of what the book does without them. */
    void listener(Listener l);

    /**
     * The world stops cleanly: upstream saves every clan as it stands (World.java:439-443). A book whose record is
     * written as it changes has nothing left to write.
     */
    default void shutdown() {}

    /**
     * An op of this world's the deployment's record refused: why, as {@link ClanState#refusal} gives it on the clans the
     * record decided on, or null when the record could not decide it (it failed on the op, and took nothing).
     */
    record Refused(ClanOp op, String reason) {}

    /** A line for one player, as upstream's {@code message} or {@code sendBox} gives it. */
    record Note(int kind, String text) {
        public static final int MESSAGE = 0;
        public static final int BOX = 1;
        public static final int BIG_BOX = 2;
    }

    /** What a world does with what the book brings from elsewhere. Every call is at a tick boundary, on the game thread. */
    interface Listener {
        /** Another world's op, applied to {@link #state}: its messages to this world's players. */
        void arrived(ClanState.Effect e);

        /**
         * The state may have changed under this world's players other than as they were told: an op of this world's was
         * refused by the deployment's order ({@code refused}), or another world's came before it.
         */
        void reconciled(java.util.List<Refused> refused);

        /** A member came online, or went offline, on another clan world. */
        void elsewhere(String username, boolean online);

        /** An invitation from a player of another world, to this world's {@code invited}. */
        void invited(String inviter, int inviterGroup, String invited);

        /** A line for this world's player {@code to}. */
        void noted(String to, Note line);
    }
}

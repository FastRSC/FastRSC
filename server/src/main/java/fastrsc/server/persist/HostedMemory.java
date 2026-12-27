package fastrsc.server.persist;

/**
 * A hosted bot's memory as the world keeps it (docs/hosted-engine.md §10): its {@code bot.memory} by character, its
 * user's {@code bot.worldMemory} by world and {@code bot.userMemory}, each as bytes the engine alone reads. The engine
 * sends each change as it is made; the world holds them and writes them in the transaction of the character's periodic
 * and final saves.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class HostedMemory {

    private HostedMemory() {}

    /**
     * A store of {@code bot.memory} or {@code bot.worldMemory}: its base, the store whole, and its log, the changes made
     * since, one after another (the engine's {@code mem::Streamed}), both empty for none; and what the store takes against
     * its cap, as the engine counts it.
     */
    public record Kept(byte[] base, byte[] log, long kept) {

        public static final Kept EMPTY = new Kept(new byte[0], new byte[0], 0);

        public boolean isEmpty() {
            return base.length == 0 && log.length == 0;
        }
    }

    /**
     * {@code bot.userMemory} as kept: its version, which only grows, its bytes, and what it takes against its cap, as the
     * engine counts it; version 0 and none for a user whose memory never changed.
     */
    public record User(long version, byte[] bytes, long kept) {

        public static final User NONE = new User(0, new byte[0], 0);
    }

    /** What a hosted character's login reads: its user, its own memory, the user's on this world, the user's. */
    public record Loaded(long userId, Kept bot, Kept world, User user) {}

    /**
     * What a save of a hosted character writes besides it: its user and this world, and each store changed since it was
     * last written, null for one unchanged.
     */
    public record Saved(long userId, int world, Kept bot, Kept worldMemory, User user) {

        public boolean isEmpty() {
            return bot == null && worldMemory == null && user == null;
        }
    }

    /** The memory of a hosted player, which its saves take: its seat's. */
    public interface Source {

        /**
         * A save of the player is taken, of {@code kind} ({@link #PERIODIC}, {@link #DURABLE}, {@link #FINAL}): what of its
         * memory changed since last written, null for nothing, and always for a durable save. Game thread.
         */
        Saved take(int kind);

        /** {@code s}, which {@link #take} gave, is committed. */
        void stored(Saved s);
    }

    /** A save's kinds, as the engine's SAVE record tells them. */
    public static final int PERIODIC = 1;
    public static final int DURABLE = 2;
    public static final int FINAL = 3;
}

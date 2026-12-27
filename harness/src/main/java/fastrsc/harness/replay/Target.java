package fastrsc.harness.replay;

import java.util.List;
import java.util.Map;

/**
 * A server under replay, driven through the server contract (record/replay design §4.4): one loaded from its jar
 * into this JVM ({@link TargetServer}), or one that runs as a process of its own and is asked over its standard
 * streams ({@link ProcessTarget}, {@link ControlProtocol}). Either way the game's bytes go over loopback TCP to
 * {@link #port}, and every call returns what the other kind's would.
 */
public sealed interface Target extends AutoCloseable permits TargetServer, ProcessTarget {

    /** The target cannot run what it was asked to boot, and says why: the recording is REFUSED, not FAILED. */
    final class Refusal extends RuntimeException {
        private static final long serialVersionUID = 1L;

        Refusal(String reason) {
            super(reason);
        }
    }

    /** Whether the server was booted elsewhere and runs already ({@link TargetServer#attached}). */
    boolean attached();

    void start(String baseConf, Map<String, String> overrides);

    int port();

    void hostExclusive(boolean on);

    boolean tickOnce(long timeoutMs);

    /** The ordinal the server gave the connection from {@code clientPort}; negative on timeout. */
    int awaitAccepted(int clientPort, long timeoutMs);

    /**
     * Returns once every connection {@link #awaitAccepted} has answered for is queued for the pass between ticks that
     * admits it.
     */
    void awaitAcceptsQueued(long timeoutMs);

    void wroteOn(int clientPort, long totalBytes);

    void closedOn(int clientPort);

    /** Keeps a digest of every tick from now on. */
    void initDigest();

    /** The digest of the last finished tick, or of the world as it stands when none has finished. */
    byte[] digest();

    String dump();

    void seed(long seed);

    /** Whether the target has the optional C6 call {@code saved() → byte[]}. */
    boolean hasSaved();

    /**
     * Every player online saved, then every saved character's digest: a uvarint count, then per
     * character a SAVED record's payload ({@link fastrsc.harness.rrec.RecordCodec#parseSaved}).
     */
    byte[] saved();

    /** The server's own log file, when the target says. */
    String logFile();

    /**
     * The connection's outbound offsets as the last tick started and ended, and whether the server asked to close it
     * ({@code fences(int) → long[3]}, a fastrsc call a host recording its own fences needs).
     */
    long[] fences(int clientPort);

    /**
     * Opens a launcher link the server holds in memory (bot-transport §6.5): its number, the server's next accept ordinal
     * ({@code linkOpen() → int}, a fastrsc call).
     */
    int linkOpen();

    /** The client's bytes on link {@code ordinal}, handed to the world before this returns. */
    void linkWrite(int ordinal, byte[] bytes);

    /** What the server wrote on link {@code ordinal} since the last call; null once it ended and all was read. */
    byte[] linkRead(int ordinal);

    /** The client closes link {@code ordinal}. */
    void linkClose(int ordinal);

    /** Link {@code ordinal}'s fences of the last finished tick, as {@link #fences} gives a connection's. */
    long[] linkFences(int ordinal);

    /** Keeps {@code token} as a launcher's session token of {@code username}'s user: false for no such account. */
    boolean linkToken(String username, String token);

    /** Stops the running server, if any; the target can then start another. */
    void stop();

    /** Stops the server and lets the target go. */
    @Override
    void close();

    /** The threads {@link #close} found still running the target's code in this JVM; empty before it. */
    List<TargetServer.Leftover> leftovers();
}

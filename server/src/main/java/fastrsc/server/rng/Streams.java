package fastrsc.server.rng;

import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * One world's streams: the 128-bit key {@code K} and every stream drawn under it (rng-streams §1). A
 * stream is made on its first lookup and kept while the key stands, so its counter never restarts;
 * {@link #seed} replaces the key and every stream starts over. Game thread only.
 */
public final class Streams {

    private static final long GAMMA = 0x9e3779b97f4a7c15L;

    private record Key(String purpose, long owner) {}

    /** One stream drawn in a digest's span, with its counter at the digest. */
    public record Row(String purpose, long owner, long counter) {
        /** By purpose, then owner. Most rows share a purpose literal, so the same reference is taken as equal first. */
        public static final Comparator<Row> ORDER = (a, b) -> {
            int c = a.purpose == b.purpose ? 0 : a.purpose.compareTo(b.purpose);
            return c != 0 ? c : Long.compare(a.owner, b.owner);
        };
    }

    private long k0;
    private long k1;
    private Map<Key, Stream> streams = new HashMap<>();
    private final List<Stream> drawnSinceTaken = new ArrayList<>();
    private int epoch;
    private int generation;
    private long draws;
    /** Whether draws are listed for the digest's RNG rows: only a world with the test capability digests. */
    private boolean tracked = true;

    private Streams() {}

    /** Streams keyed from a seed: SplitMix64's first two outputs from it (rng-streams §1). */
    public static Streams seeded(long seed) {
        Streams s = new Streams();
        s.seed(seed);
        return s;
    }

    /** Streams under 16 {@code SecureRandom} bytes, never logged, sent or stored. */
    public static Streams secret() {
        Streams s = new Streams();
        byte[] key = new byte[16];
        new SecureRandom().nextBytes(key);
        s.restart(SipHash.le64(key, 0), SipHash.le64(key, 8));
        return s;
    }

    /** Keys the set from {@code seed}; every stream starts over at counter 0. */
    public void seed(long seed) {
        restart(mix64(seed + GAMMA), mix64(seed + 2 * GAMMA));
    }

    private void restart(long k0, long k1) {
        this.k0 = k0;
        this.k1 = k1;
        streams = new HashMap<>();
        drawnSinceTaken.clear();
        draws = 0;
        generation++;
    }

    /** The stream ({@code purpose}, {@code owner}) under the current key. */
    public Stream stream(String purpose, long owner) {
        Key key = new Key(purpose, owner);
        Stream s = streams.get(key);
        if (s == null) {
            s = new Stream(this, generation, purpose, owner, k0, k1);
            streams.put(key, s);
        }
        return s;
    }

    /**
     * A stream for a key drawn from once and never asked for again under this key, such as
     * ({@code session-id}, accept ordinal): it is not kept, but its draws count and the digest of its
     * span lists it (rng-streams §1).
     */
    public Stream once(String purpose, long owner) {
        return new Stream(this, generation, purpose, owner, k0, k1);
    }

    /** The key's generation: one more each time the key is set, at boot or by {@link #seed}. */
    public int generation() {
        return generation;
    }

    /** Stops listing draws for the digest: a world without the test capability never takes {@link #drawn}. */
    public void untracked() {
        tracked = false;
        drawnSinceTaken.clear();
    }

    void drawn(Stream s) {
        if (!tracked) {
            return;
        }
        draws++;
        if (s.epoch != epoch) {
            s.epoch = epoch;
            drawnSinceTaken.add(s);
        }
    }

    /** Draws from every stream since the key was last set, while tracked. */
    public long draws() {
        return draws;
    }

    /**
     * The streams drawn since the last take (or the last {@link #seed}), as rows sorted by purpose then
     * owner, each with its counter now; {@code take} starts the next span.
     */
    public List<Row> drawn(boolean take) {
        List<Row> rows = new ArrayList<>(drawnSinceTaken.size());
        for (Stream s : drawnSinceTaken) {
            rows.add(new Row(s.purpose(), s.owner(), s.counter()));
        }
        if (take) {
            epoch++;
            drawnSinceTaken.clear();
        }
        rows.sort(Row.ORDER);
        return rows;
    }

    static long mix64(long z) {
        z = (z ^ (z >>> 30)) * 0xbf58476d1ce4e5b9L;
        z = (z ^ (z >>> 27)) * 0x94d049bb133111ebL;
        return z ^ (z >>> 31);
    }
}

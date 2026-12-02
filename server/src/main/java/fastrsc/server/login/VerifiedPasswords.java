package fastrsc.server.login;

import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.locks.LockSupport;
import java.util.function.LongConsumer;
import java.util.function.LongSupplier;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

/**
 * A login's password check that spares bcrypt for a password this process already found right: after a match it keeps,
 * under the stored bcrypt hash, only an HMAC-SHA256 of the password under a key drawn at start, held in memory alone
 * and never written or logged; a later check of the same text against the same stored hash matches it in constant time
 * instead. Anything else (no entry, an old one, another text) is bcrypt's to answer, and only bcrypt's match is kept, so
 * every answer is {@link Logins#checkPassword}'s. A new password is a new stored hash, which no entry is under.
 *
 * <p>A match from the entry still takes as long as the bcrypt check that made it, its thread parked, using no CPU: a
 * login's answer comes when it came, so one right after the account's logout finds it gone or not as before (a login
 * tests the account's being online after its password, LoginRequest.java:244), and a storm queues on the two bcrypt
 * threads as it did.
 */
final class VerifiedPasswords {

    /** The process's: as many accounts as a busy host logs in, each kept a day. */
    static final VerifiedPasswords PROCESS = new VerifiedPasswords(randomKey(), 16_384, 24L * 60 * 60 * 1_000_000_000L,
            System::nanoTime, VerifiedPasswords::park);

    private final SecretKeySpec key;
    private final int capacity;
    private final long ttlNanos;
    private final LongSupplier nanos;
    private final LongConsumer pause;
    private final ThreadLocal<Mac> macs;
    private final LinkedHashMap<String, Kept> entries;
    private long bcrypts;

    /** A match kept: its MAC, when bcrypt made it and how long bcrypt took. */
    private record Kept(byte[] mac, long at, long took) {}

    /** {@code pause} is handed the nanoseconds a match from an entry waits. */
    VerifiedPasswords(byte[] key, int capacity, long ttlNanos, LongSupplier nanos, LongConsumer pause) {
        this.key = new SecretKeySpec(key, "HmacSHA256");
        this.capacity = capacity;
        this.ttlNanos = ttlNanos;
        this.nanos = nanos;
        this.pause = pause;
        this.macs = ThreadLocal.withInitial(this::mac);
        this.entries = new LinkedHashMap<>(16, 0.75f, true) {
            @Override
            protected boolean removeEldestEntry(Map.Entry<String, Kept> eldest) {
                return size() > VerifiedPasswords.this.capacity;
            }
        };
    }

    /** {@link Logins#checkPassword}'s answer. */
    boolean check(String plain, String salt, String stored) {
        if (plain == null || plain.isEmpty() || stored == null || !Logins.isBcrypt(stored)) {
            return Logins.checkPassword(plain, salt, stored);
        }
        String compatible = Logins.compatible(plain, salt);
        byte[] mac = mac(stored, compatible);
        long now = nanos.getAsLong();
        Kept e;
        synchronized (entries) {
            e = entries.get(stored);
        }
        if (e != null && now - e.at < ttlNanos && MessageDigest.isEqual(e.mac, mac)) {
            pause.accept(e.took);
            return true;
        }
        boolean matches = BCrypt.checkpw(compatible, stored);
        long took = nanos.getAsLong() - now;
        synchronized (entries) {
            bcrypts++;
            if (matches) {
                entries.put(stored, new Kept(mac, now, took));
            }
        }
        return matches;
    }

    /** Forgets the password kept under {@code stored}, a hash the account no longer has. */
    void forget(String stored) {
        if (stored != null) {
            synchronized (entries) {
                entries.remove(stored);
            }
        }
    }

    int size() {
        synchronized (entries) {
            return entries.size();
        }
    }

    /** The checks bcrypt answered. */
    long bcrypts() {
        synchronized (entries) {
            return bcrypts;
        }
    }

    /** The stored hash and the text, each char as its two bytes, so no two pairs give one input. */
    private byte[] mac(String stored, String text) {
        Mac m = macs.get();
        byte[] in = new byte[4 + 2 * (stored.length() + text.length())];
        int at = 0;
        in[at++] = (byte) (stored.length() >>> 24);
        in[at++] = (byte) (stored.length() >>> 16);
        in[at++] = (byte) (stored.length() >>> 8);
        in[at++] = (byte) stored.length();
        for (int i = 0; i < stored.length(); i++) {
            in[at++] = (byte) (stored.charAt(i) >>> 8);
            in[at++] = (byte) stored.charAt(i);
        }
        for (int i = 0; i < text.length(); i++) {
            in[at++] = (byte) (text.charAt(i) >>> 8);
            in[at++] = (byte) text.charAt(i);
        }
        byte[] out = m.doFinal(in);
        java.util.Arrays.fill(in, (byte) 0);
        return out;
    }

    private Mac mac() {
        try {
            Mac m = Mac.getInstance("HmacSHA256");
            m.init(key);
            return m;
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Parks the thread {@code nanos}, an interrupt kept for its owner. */
    private static void park(long nanos) {
        long until = System.nanoTime() + nanos;
        for (long left = nanos; left > 0; left = until - System.nanoTime()) {
            LockSupport.parkNanos(left);
            if (Thread.currentThread().isInterrupted()) {
                return;
            }
        }
    }

    private static byte[] randomKey() {
        byte[] k = new byte[32];
        new SecureRandom().nextBytes(k);
        return k;
    }
}

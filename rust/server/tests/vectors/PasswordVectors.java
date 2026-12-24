import fastrsc.server.login.BCrypt;
import fastrsc.server.rng.Stream;
import fastrsc.server.rng.Streams;
import java.io.PrintStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.function.LongConsumer;
import java.util.function.LongSupplier;
import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

/**
 * Writes the vectors tests/passwords.rs and the login package's unit tests hold the Rust password code to, from the
 * Java server's own classes: bcrypt's hashes, checks and salts, the legacy-salted text, the digests under it, and the
 * verified-password cache under a scripted clock. What is package-private in fastrsc.server.login is reached by
 * reflection, since a source-launched class is not of the jar's package.
 *
 * <p>Each line is {@code kind input... = result}: an input is escaped ({@code \\uXXXX} for every UTF-16 unit outside
 * {@code !}..{@code }}, the backslash and the tilde), {@code ~} is null, and a result is a value or
 * {@code throws <Throwable.toString()>}.
 *
 * <p>{@code java -XX:-OmitStackTraceInFastThrow -cp server/build/libs/fastrsc-server.jar
 * rust/server/tests/vectors/PasswordVectors.java > rust/server/tests/vectors/passwords.txt}; without the flag the
 * compiled code throws an index exception it has thrown often with no message.
 */
public final class PasswordVectors {
    static final HexFormat HEX = HexFormat.of();
    static PrintStream out;

    static final String[] PASSWORDS = {
        "", "a", "abc", "password", "correct horse battery staple", "pass\u0000word", "\u0000", "h\u00e9llo w\u00f6rld",
        "\u043f\u0430\u0440\u043e\u043b\u044c", "\u65e5\u672c\u8a9e\u306e\u30d1\u30b9\u30ef\u30fc\u30c9", "\ud83d\ude00\ud83d\udd11",
        "\u00ff\u00fe\u0080\u0081", "\u00ff".repeat(40), "\t\n\r \u007f", "x".repeat(71), "x".repeat(72), "x".repeat(73),
        "0123456789".repeat(10), "\u20ac".repeat(24) + "z", "\u20ac".repeat(24) + "y", "~\\ =", "$2y$10$",
        "The quick brown fox jumps over the lazy dog, twice over: The quick brown fox jumps over the lazy dog.".repeat(3),
    };

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        digests();
        List<String> salts = gensalt();
        hashpw(salts);
        malformed();
        checkpw();
        logins();
        passwordsHash();
        verified();
        out.flush();
    }

    // The escapes and the call forms.

    static String esc(String s) {
        if (s == null) {
            return "~";
        }
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c < '!' || c > '}' || c == '\\') {
                b.append(String.format("\\u%04x", (int) c));
            } else {
                b.append(c);
            }
        }
        return b.toString();
    }

    /** A result's text: as {@link #esc}, but for the space. */
    static String text(String s) {
        return esc(s).replace("\\u0020", " ");
    }

    interface Call {
        Object get() throws Throwable;
    }

    static String result(Call c) {
        try {
            Object o = c.get();
            return o == null ? "null" : o instanceof String s ? "ok " + text(s) : String.valueOf(o);
        } catch (InvocationTargetException e) {
            return "throws " + text(e.getCause().toString());
        } catch (Throwable e) {
            return "throws " + text(e.toString());
        }
    }

    static Method method(Class<?> c, String name, Class<?>... parameters) throws Exception {
        Method m = c.getDeclaredMethod(name, parameters);
        m.setAccessible(true);
        return m;
    }

    static byte[] pattern(int len, int salt) {
        byte[] b = new byte[len];
        for (int i = 0; i < len; i++) {
            b[i] = (byte) (i * 131 + salt * 29 + (i >> 3));
        }
        return b;
    }

    // MD5 and SHA-512 under the legacy-salted text, HMAC-SHA256 under the cache.

    static void digests() throws Exception {
        for (String algorithm : new String[] {"MD5", "SHA-512", "SHA-256"}) {
            for (int len = 0; len <= 300; len++) {
                byte[] in = pattern(len, len);
                out.println("digest " + algorithm + " " + HEX.formatHex(in) + " = " + HEX.formatHex(MessageDigest.getInstance(algorithm).digest(in)));
            }
        }
        for (int keyLen : new int[] {1, 5, 16, 31, 32, 33, 63, 64, 65, 100, 200}) {
            for (int len : new int[] {0, 1, 3, 55, 56, 63, 64, 65, 119, 120, 128, 250}) {
                byte[] key = pattern(keyLen, 7);
                byte[] in = pattern(len, keyLen);
                Mac mac = Mac.getInstance("HmacSHA256");
                mac.init(new SecretKeySpec(key, "HmacSHA256"));
                out.println("hmac " + HEX.formatHex(key) + " " + HEX.formatHex(in) + " = " + HEX.formatHex(mac.doFinal(in)));
            }
        }
    }

    // gensalt on keyed streams; the salts made go on to hashpw.

    static List<String> gensalt() {
        List<String> salts = new ArrayList<>();
        long[] seeds = {0, 1, -1, 20260112L, Long.MIN_VALUE, 0x0123456789abcdefL};
        String[] purposes = {"bcrypt-salt", "npc-roam", "session-id"};
        long[] owners = {0, 1, -1, 3999, 1L << 40, Long.MAX_VALUE, 0x1f2e3d4c5b6aL};
        int[] rounds = {4, 4, 5, 6, 10, 4, 7, 8, 9, 12, 30, 31, 4, 0, -5, 100, 10};
        int next = 0;
        for (long seed : seeds) {
            Streams streams = Streams.seeded(seed);
            for (String purpose : purposes) {
                for (long owner : owners) {
                    Stream s = streams.stream(purpose, owner);
                    // Three in a row from one stream: each takes four draws, a refused one too.
                    for (int k = 0; k < 3; k++) {
                        int r = rounds[next++ % rounds.length];
                        String got = result(() -> BCrypt.gensalt(r, s));
                        out.println("gensalt " + seed + " " + purpose + " " + owner + " " + r + " = " + got + " counter=" + s.counter());
                        if (got.startsWith("ok ") && r >= 4 && r <= 10) {
                            salts.add(got.substring(3));
                        }
                    }
                }
            }
            out.println("gensalt-draws " + seed + " = " + streams.draws());
        }
        return salts;
    }

    static int cost(String salt) {
        return Integer.parseInt(salt.substring(4, 6));
    }

    static void hashpw(String salt, String password) {
        out.println("hashpw " + esc(password) + " " + esc(salt) + " = " + result(() -> BCrypt.hashpw(password, salt)));
    }

    static void hashpw(List<String> salts) {
        int[] seen = new int[11];
        int[] limit = {0, 0, 0, 0, 14, 6, 6, 3, 3, 2, 2};
        int rotate = 0;
        for (String salt : salts) {
            int cost = cost(salt);
            if (seen[cost]++ >= limit[cost]) {
                continue;
            }
            // Under 6, every password under the salt in both revisions; above, a few, a different few each salt.
            for (int i = 0; i < PASSWORDS.length; i++) {
                if (cost >= 6 && (i + rotate) % (cost >= 9 ? 8 : 4) != 0) {
                    continue;
                }
                hashpw(salt, PASSWORDS[i]);
                hashpw("$2$" + salt.substring(4), PASSWORDS[i]);
            }
            rotate++;
        }
    }

    // What hashpw and checkpw make of a salt or a hash that is not one.

    static final String SALT22 = "abcdefghijklmnopqrstuu";
    static final String HASH31 = "ABCDEFGHIJKLMNOPQRSTUVWXYZ01234";

    static void malformed() {
        List<String> salts = new ArrayList<>();
        String whole = "$2y$04$" + SALT22 + HASH31;
        for (int n = 0; n <= 30; n++) {
            salts.add(whole.substring(0, n));
        }
        salts.add(whole);
        salts.add(whole + "trailing");
        for (String prefix : new String[] {
            "$2$", "$2a$", "$2b$", "$2x$", "$2y$", "$2z$", "$2Y$", "$2\u0000$", "$2yy", "$1$", "$3y$", "x2y$", "\u00242y$", "$$2y$", "$2$$", "$2y\u0024",
            "\ud83d\ude00", "$\ud83d\ude00", "$2\ud83d\ude00", "$2y\ud83d\ude00",
        }) {
            salts.add(prefix + "04$" + SALT22);
            salts.add(prefix + "04$" + SALT22 + HASH31);
        }
        for (String rounds : new String[] {
            "04", "4$", "+4", "-4", " 4", "4 ", "00", "03", "31", "32", "99", "ab", "0x", "1e", "++", "--", "\u0664\u0660", "\u0660\u0664",
            "\uff10\uff14", "4\u0000", "\u00004", "\ud83d\ude00", "",
        }) {
            for (String after : new String[] {"$", "#", " ", "\u0000", "%", "a", "\ud83d\ude00"}) {
                salts.add("$2y$" + rounds + after + SALT22);
                salts.add("$2$" + rounds + after + SALT22);
            }
        }
        // A character outside the alphabet at each place of a group of four, of the last pair, and in the hash.
        String[] strays = {"=", "!", "-", "+", "_", ":", "@", "[", "`", "{", "\u007f", "\u0000", "\u0080", "\u0081", "\u00ff", "\u0100", "\uffff", "\ud83d\ude00"};
        int[] places = {0, 1, 2, 3, 4, 7, 16, 17, 18, 19, 20, 21};
        for (String stray : strays) {
            for (int place : places) {
                String salt = SALT22.substring(0, place) + stray + SALT22.substring(Math.min(22, place + stray.length()));
                salts.add("$2y$04$" + salt);
            }
            salts.add("$2y$04$" + SALT22 + stray + HASH31.substring(1));
            salts.add("$2$04$" + stray + SALT22.substring(stray.length()));
        }
        for (String salt : salts) {
            for (String password : new String[] {"", "password"}) {
                hashpw(salt, password);
                out.println("checkpw " + esc(password) + " " + esc(salt) + " = " + result(() -> BCrypt.checkpw(password, salt)));
            }
        }
    }

    static void checkpw(String password, String hash) {
        out.println("checkpw " + esc(password) + " " + esc(hash) + " = " + result(() -> BCrypt.checkpw(password, hash)));
    }

    static void checkpw() {
        Streams streams = Streams.seeded(77);
        for (int i = 0; i < PASSWORDS.length; i++) {
            String password = PASSWORDS[i];
            String other = PASSWORDS[(i + 1) % PASSWORDS.length];
            int cost = i % 9 == 0 ? 10 : 4 + i % 3;
            String salt = BCrypt.gensalt(cost, streams.stream("bcrypt-salt", i));
            String rest = salt.substring(4);
            String y = result(() -> BCrypt.hashpw(password, salt));
            String plain = result(() -> BCrypt.hashpw(password, "$2$" + rest));
            if (y.startsWith("ok ")) {
                String hash = y.substring(3);
                checkpw(password, hash);
                checkpw(other, hash);
                checkpw(password + "\u0000", hash);
                checkpw(password, hash.substring(0, 59));
                checkpw(password, hash + ".");
                checkpw(password, hash.substring(0, 59) + (hash.charAt(59) == '.' ? '/' : '.'));
                checkpw(password, hash.substring(0, 30) + (hash.charAt(30) == '.' ? '/' : '.') + hash.substring(31));
                checkpw(password, hash.substring(0, 28) + (hash.charAt(28) == 'O' ? 'e' : 'O') + hash.substring(29));
                checkpw(password, hash.substring(0, 59) + "\u00e9");
                checkpw(password, hash.substring(0, 58) + "\ud83d\ude00");
                for (String prefix : new String[] {"$2$", "$2a$", "$2b$", "$2x$"}) {
                    checkpw(password, prefix + hash.substring(4));
                }
            }
            if (plain.startsWith("ok ")) {
                String hash = plain.substring(3);
                checkpw(password, hash);
                checkpw(other, hash);
                checkpw(password, "$2y$" + hash.substring(3));
                checkpw(password, "$2a$" + hash.substring(3));
            }
        }
    }

    // Logins' checkPassword, isBcrypt, hashPassword and compatible.

    static void logins() throws Exception {
        Class<?> logins = Class.forName("fastrsc.server.login.Logins");
        Method check = method(logins, "checkPassword", String.class, String.class, String.class);
        Method isBcrypt = method(logins, "isBcrypt", String.class);
        Method hash = method(logins, "hashPassword", String.class, String.class, String.class);
        Method compatible = method(logins, "compatible", String.class, String.class);

        String[] legacy = {null, "", "salt", "0123456789abcdef0123456789abcdef", "s\u00e9l \ud83d\ude00", "\u0000", "x".repeat(200)};
        for (String salt : legacy) {
            for (String password : PASSWORDS) {
                out.println("compatible " + esc(password) + " " + esc(salt) + " = " + result(() -> compatible.invoke(null, password, salt)));
            }
        }
        // Lengths about each digest's block edges.
        for (int len = 0; len <= 140; len++) {
            String password = "p".repeat(len);
            String salt = "s".repeat(1 + len % 7);
            out.println("compatible " + esc(password) + " " + esc(salt) + " = " + result(() -> compatible.invoke(null, password, salt)));
        }

        for (String stored : new String[] {
            "", "$", "$2y$10", "$2y$10$", "$2y$10$x", "$2y$04$" + SALT22 + HASH31, "$2a$10$" + SALT22 + HASH31, "$2$10$" + SALT22 + HASH31,
            " $2y$10$" + SALT22 + HASH31, "$2Y$10$", "plain", "\u00242y\u002410\u0024", "$2y$10$\ud83d\ude00",
        }) {
            out.println("is-bcrypt " + esc(stored) + " = " + result(() -> isBcrypt.invoke(null, stored)));
        }

        Streams streams = Streams.seeded(4242);
        String[] plains = {null, "", "hunter2", "h\u00e9llo w\u00f6rld", "x".repeat(80)};
        List<String[]> stored = new ArrayList<>();
        int n = 0;
        for (String salt : new String[] {null, "", "salt", "s\u00e9l \ud83d\ude00"}) {
            for (String plain : plains) {
                String bcryptSalt = BCrypt.gensalt(10, streams.stream("bcrypt-salt", n++));
                String made = result(() -> hash.invoke(null, plain, salt, bcryptSalt));
                out.println("hash-password " + esc(plain) + " " + esc(salt) + " " + esc(bcryptSalt) + " = " + made);
                if (made.startsWith("ok ")) {
                    stored.add(new String[] {plain, salt, made.substring(3)});
                }
            }
        }
        // A salt of another work factor or revision, or none, is hashpw's to answer.
        for (String bcryptSalt : new String[] {
            BCrypt.gensalt(4, streams.stream("bcrypt-salt", 100)), "$2$05$" + SALT22, "$2a$10$" + SALT22, "", "$2y$10$short", "$2y$31$" + SALT22,
        }) {
            for (String plain : new String[] {"", "hunter2"}) {
                out.println("hash-password " + esc(plain) + " salt " + esc(bcryptSalt) + " = "
                        + result(() -> hash.invoke(null, plain, "salt", bcryptSalt)));
                out.println("hash-password " + esc(plain) + " ~ " + esc(bcryptSalt) + " = "
                        + result(() -> hash.invoke(null, plain, null, bcryptSalt)));
            }
        }

        List<String[]> checks = new ArrayList<>();
        for (String[] s : stored) {
            checks.add(new String[] {s[0], s[1], s[2]});
            checks.add(new String[] {s[0] + "x", s[1], s[2]});
            checks.add(new String[] {s[0], s[1] == null || s[1].isEmpty() ? "salt2" : "", s[2]});
            checks.add(new String[] {s[0], s[1] == null ? "" : s[1].isEmpty() ? null : s[1] + "2", s[2]});
            checks.add(new String[] {null, s[1], s[2]});
            checks.add(new String[] {"", s[1], s[2]});
        }
        String sha = (String) compatible.invoke(null, "hunter2", "salt");
        String low = BCrypt.hashpw("hunter2", "$2y$04$" + SALT22);
        String ten = stored.get(0)[2];
        for (String[] c : new String[][] {
            {"hunter2", null, "hunter2"}, {"hunter2", "", "hunter2"}, {"hunter2", "salt", "hunter2"}, {"hunter2", "salt", sha},
            {"hunter2", "salt", sha.toUpperCase()}, {"hunter2", null, sha}, {"hunter2", "sal", sha}, {"hunter3", "salt", sha},
            {"hunter2", null, null}, {"hunter2", null, ""}, {null, null, null}, {"", "", ""}, {null, null, "hunter2"}, {"", null, "hunter2"},
            {"hunter2", null, "Hunter2"}, {"h\u00e9llo", null, "h\u00e9llo"}, {"h\u00e9llo", null, "he\u0301llo"},
            // Not the prefix of work factor 10: compared as text.
            {"hunter2", null, low}, {low, null, low}, {low, "salt", low}, {"hunter2", null, "$2$10$" + ten.substring(7)},
            {"hunter2", null, "$2a$10$" + ten.substring(7)}, {"$2a$10$" + ten.substring(7), null, "$2a$10$" + ten.substring(7)},
            // The prefix and no more, or less than a salt, or strays in it.
            {"hunter2", null, "$2y$10$"}, {"$2y$10$", null, "$2y$10$"}, {"hunter2", null, "$2y$10$" + SALT22.substring(0, 21)},
            {"hunter2", null, "$2y$10$" + SALT22}, {"hunter2", "salt", "$2y$10$" + SALT22},
            {"hunter2", null, "$2y$10$" + "!" + SALT22.substring(1)}, {"hunter2", null, "$2y$10$" + "\u0080" + SALT22.substring(1)},
            {"hunter2", null, ten.substring(0, 59)}, {"hunter2", null, ten + "x"},
        }) {
            checks.add(c);
        }
        for (String[] c : checks) {
            out.println("check-password " + esc(c[0]) + " " + esc(c[1]) + " " + esc(c[2]) + " = " + result(() -> check.invoke(null, c[0], c[1], c[2])));
        }
    }

    // Passwords.hash under a known key in place of its SecureRandom one.

    static void passwordsHash() throws Exception {
        Class<?> logins = Class.forName("fastrsc.server.login.Logins");
        Method hash = method(logins, "hashPassword", String.class, String.class, String.class);
        Method restart = method(Streams.class, "restart", long.class, long.class);
        Constructor<Streams> make = Streams.class.getDeclaredConstructor();
        make.setAccessible(true);
        String[][] cases = {
            {"alice", "hunter2", ""}, {"Alice", "hunter2", ""}, {"a_very long-name!", "h\u00e9llo w\u00f6rld", "salt"}, {"", "x", ""}, {"bob 99", "", ""},
            {"\u00c9ric", "p", "s\u00e9l"},
        };
        for (int i = 0; i < cases.length; i++) {
            String[] c = cases[i];
            byte[] key = pattern(16, 50 + i);
            ByteBuffer le = ByteBuffer.wrap(key).order(ByteOrder.LITTLE_ENDIAN);
            Streams streams = make.newInstance();
            restart.invoke(streams, le.getLong(0), le.getLong(8));
            long owner = fastrsc.server.login.Logins.usernameToHash(c[0]);
            String salt = BCrypt.gensalt(10, streams.stream("bcrypt-salt", owner));
            out.println("passwords-hash " + HEX.formatHex(key) + " " + esc(c[0]) + " " + esc(c[1]) + " " + esc(c[2]) + " = "
                    + result(() -> hash.invoke(null, c[1], c[2], salt)));
        }
    }

    // VerifiedPasswords under a clock that reads `now` and then moves it on by `step`.

    static final class Clock implements LongSupplier, LongConsumer {
        long now;
        long step;
        final List<Long> pauses = new ArrayList<>();

        @Override
        public long getAsLong() {
            long at = now;
            now += step;
            return at;
        }

        @Override
        public void accept(long nanos) {
            pauses.add(nanos);
        }
    }

    static Constructor<?> verifiedMake;
    static Method verifiedCheck;
    static Method verifiedForget;
    static Method verifiedSize;
    static Method verifiedBcrypts;
    static Method verifiedMac;
    static final Map<String, Object> caches = new HashMap<>();
    static final Map<String, Clock> clocks = new HashMap<>();

    static void make(String id, byte[] key, int capacity, long ttl, long start, long step) {
        Clock clock = new Clock();
        clock.now = start;
        clock.step = step;
        String made = result(() -> {
            caches.put(id, verifiedMake.newInstance(key, capacity, ttl, clock, clock));
            clocks.put(id, clock);
            return true;
        });
        out.println("verified-new " + id + " " + HEX.formatHex(key) + " " + capacity + " " + ttl + " " + start + " " + step + " = " + made);
    }

    static String state(String id) throws Exception {
        Clock clock = clocks.get(id);
        String s = " pauses=" + clock.pauses + " size=" + verifiedSize.invoke(caches.get(id)) + " bcrypts=" + verifiedBcrypts.invoke(caches.get(id))
                + " now=" + clock.now;
        clock.pauses.clear();
        return s;
    }

    static void check(String id, String plain, String salt, String stored) throws Exception {
        String got = result(() -> verifiedCheck.invoke(caches.get(id), plain, salt, stored));
        out.println("verified-check " + id + " " + esc(plain) + " " + esc(salt) + " " + esc(stored) + " = " + got + state(id));
    }

    static void forget(String id, String stored) throws Exception {
        String got = result(() -> verifiedForget.invoke(caches.get(id), stored));
        out.println("verified-forget " + id + " " + esc(stored) + " = " + got + state(id));
    }

    static void clock(String id, long advance, long step) {
        Clock clock = clocks.get(id);
        clock.now += advance;
        clock.step = step;
        out.println("verified-clock " + id + " " + advance + " " + step + " = now=" + clock.now);
    }

    static void verified() throws Exception {
        Class<?> c = Class.forName("fastrsc.server.login.VerifiedPasswords");
        verifiedMake = c.getDeclaredConstructor(byte[].class, int.class, long.class, LongSupplier.class, LongConsumer.class);
        verifiedMake.setAccessible(true);
        verifiedCheck = method(c, "check", String.class, String.class, String.class);
        verifiedForget = method(c, "forget", String.class);
        verifiedSize = method(c, "size");
        verifiedBcrypts = method(c, "bcrypts");
        verifiedMac = method(c, "mac", String.class, String.class);

        // Five accounts: a password, a legacy salt and the stored hash.
        Streams streams = Streams.seeded(999);
        String[] plain = {"alpha", "bravo", "h\u00e9llo w\u00f6rld", "delta", "echo"};
        String[] salt = {null, "", "salt", "s\u00e9l \ud83d\ude00", null};
        String[] stored = new String[plain.length];
        Method hash = method(Class.forName("fastrsc.server.login.Logins"), "hashPassword", String.class, String.class, String.class);
        for (int i = 0; i < plain.length; i++) {
            stored[i] = (String) hash.invoke(null, plain[i], salt[i], BCrypt.gensalt(10, streams.stream("bcrypt-salt", i)));
        }

        // The MAC itself, under keys shorter than, as long as and longer than a block.
        for (int keyLen : new int[] {1, 32, 64, 65, 100}) {
            byte[] key = pattern(keyLen, 3);
            make("mac" + keyLen, key, 4, 1000, 0, 1);
            Object cache = caches.get("mac" + keyLen);
            String[][] pairs = {
                {"", ""}, {"a", ""}, {"", "a"}, {"ab", "c"}, {"a", "bc"}, {stored[0], plain[0]}, {stored[2], plain[2]}, {stored[3], "\ud83d\ude00\u0100\uffff"},
                {"x".repeat(300), "y".repeat(300)},
            };
            for (String[] p : pairs) {
                out.println("verified-mac " + HEX.formatHex(key) + " " + esc(p[0]) + " " + esc(p[1]) + " = "
                        + HEX.formatHex((byte[]) verifiedMac.invoke(cache, p[0], p[1])));
            }
        }
        make("empty-key", new byte[0], 4, 1000, 0, 1);

        // A hit, a miss, another text, the wait a hit takes, and the day's end.
        String a = "day";
        make(a, pattern(32, 1), 16, 1_000, 5_000, 7);
        check(a, plain[0], salt[0], stored[0]);
        check(a, plain[0], salt[0], stored[0]);
        check(a, "wrong", salt[0], stored[0]);
        check(a, plain[0], "salt", stored[0]);
        check(a, plain[0], salt[0], stored[0]);
        check(a, plain[2], salt[2], stored[2]);
        clock(a, 0, 31);
        check(a, plain[2], salt[2], stored[2]);
        check(a, plain[2], null, stored[2]);
        check(a, plain[2], "", stored[2]);
        check(a, plain[2], "Salt", stored[2]);
        check(a, plain[1], salt[1], stored[1]);
        check(a, plain[1], null, stored[1]);
        // One short of the ttl since the first match was kept is a hit, the ttl itself bcrypt's again.
        clock(a, 5_000 + 1_000 - 1 - clocks.get(a).now, 31);
        check(a, plain[0], salt[0], stored[0]);
        clock(a, 5_000 + 1_000 - clocks.get(a).now, 31);
        check(a, plain[0], salt[0], stored[0]);
        check(a, plain[0], salt[0], stored[0]);
        clock(a, 100_000, 0);
        check(a, plain[1], salt[1], stored[1]);
        check(a, plain[1], salt[1], stored[1]);
        check(a, "wrong", salt[2], stored[2]);
        check(a, plain[2], salt[2], stored[2]);
        // What is not bcrypt's is checkPassword's, and counts nothing.
        check(a, null, null, stored[0]);
        check(a, "", null, stored[0]);
        check(a, plain[0], null, null);
        check(a, plain[0], null, "");
        check(a, plain[0], null, plain[0]);
        check(a, plain[0], "salt", plain[0]);
        check(a, plain[0], null, "$2a$10$" + stored[0].substring(7));
        check(a, plain[0], null, "$2y$10$");
        check(a, plain[0], null, "$2y$10$" + SALT22.substring(0, 21));
        check(a, plain[0], null, stored[0].substring(0, 59));
        forget(a, stored[1]);
        forget(a, stored[1]);
        forget(a, null);
        forget(a, "never kept");
        check(a, plain[1], salt[1], stored[1]);
        check(a, plain[1], salt[1], stored[1]);

        // Room for two: the eldest by last lookup goes, a lookup that did not match being one too.
        String b = "two";
        make(b, pattern(32, 2), 2, Long.MAX_VALUE, Long.MAX_VALUE - 20, 9);
        check(b, plain[0], salt[0], stored[0]);
        check(b, plain[1], salt[1], stored[1]);
        check(b, plain[0], salt[0], stored[0]);
        check(b, plain[2], salt[2], stored[2]);
        check(b, plain[1], salt[1], stored[1]);
        check(b, plain[0], salt[0], stored[0]);
        check(b, plain[2], salt[2], stored[2]);
        check(b, plain[1], salt[1], stored[1]);
        check(b, "wrong", salt[2], stored[2]);
        check(b, plain[3], salt[3], stored[3]);
        check(b, plain[2], salt[2], stored[2]);
        check(b, plain[1], salt[1], stored[1]);
        check(b, "wrong", salt[4], stored[4]);
        check(b, plain[2], salt[2], stored[2]);
        check(b, plain[1], salt[1], stored[1]);
        forget(b, stored[2]);
        check(b, plain[4], salt[4], stored[4]);
        check(b, plain[1], salt[1], stored[1]);
        check(b, plain[4], salt[4], stored[4]);
        check(b, plain[2], salt[2], stored[2]);
        check(b, plain[1], salt[1], stored[1]);

        // Room for one, for none and for less; a ttl of nothing; a clock that runs back.
        String one = "one";
        make(one, pattern(32, 4), 1, 50, -3, 2);
        check(one, plain[0], salt[0], stored[0]);
        check(one, plain[0], salt[0], stored[0]);
        check(one, plain[3], salt[3], stored[3]);
        check(one, plain[0], salt[0], stored[0]);
        check(one, plain[0], salt[0], stored[0]);
        clock(one, -1_000, -5);
        check(one, plain[0], salt[0], stored[0]);
        check(one, plain[3], salt[3], stored[3]);
        check(one, plain[3], salt[3], stored[3]);
        for (int capacity : new int[] {0, -1}) {
            String none = "none" + capacity;
            make(none, pattern(32, 5), capacity, 50, 0, 1);
            check(none, plain[0], salt[0], stored[0]);
            check(none, plain[0], salt[0], stored[0]);
            forget(none, stored[0]);
        }
        for (long ttl : new long[] {0, -1, 1, Long.MIN_VALUE}) {
            String id = "ttl" + ttl;
            make(id, pattern(32, 6), 4, ttl, 10, 0);
            check(id, plain[4], salt[4], stored[4]);
            check(id, plain[4], salt[4], stored[4]);
            clock(id, 1, 0);
            check(id, plain[4], salt[4], stored[4]);
            clock(id, -5, 0);
            check(id, plain[4], salt[4], stored[4]);
        }
    }
}

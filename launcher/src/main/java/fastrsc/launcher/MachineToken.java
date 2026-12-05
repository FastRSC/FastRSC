package fastrsc.launcher;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.Map;

/**
 * The machine token (docs/launcher-tunnel.md §5): 20 characters of {@code [a-z0-9]}, made once per machine, the password
 * of every game login on the launcher's ports and the key of its HTTP API. It lives in {@code FASTRSC_TOKEN_FILE}, by
 * default {@code ~/FastRSC/.token}, which only its owner reads. It opens nothing off the machine: the website's session
 * token never leaves the launcher.
 */
final class MachineToken {

    static final String ENV = "FASTRSC_TOKEN_FILE";
    static final int LENGTH = 20;
    private static final String ALPHABET = "abcdefghijklmnopqrstuvwxyz0123456789";
    private static final SecureRandom RANDOM = new SecureRandom();

    private final Path file;
    private volatile String token;

    private MachineToken(Path file, String token) {
        this.file = file;
        this.token = token;
    }

    /** The token file {@code env} names, else {@code folders/.token}. */
    static Path file(Map<String, String> env, Path folders) {
        String f = env.get(ENV);
        return f == null || f.isBlank() ? folders.resolve(".token") : Path.of(f);
    }

    /** The token in {@code file}, made and written there when the file holds none of the token's form. */
    static MachineToken load(Path file) throws IOException {
        String t = null;
        if (Files.isRegularFile(file)) {
            t = Files.readString(file, StandardCharsets.UTF_8).strip();
        }
        MachineToken m = new MachineToken(file, t);
        if (t == null || !shaped(t)) {
            m.regenerate();
        }
        return m;
    }

    /** Whether {@code t} is of the token's form. */
    static boolean shaped(String t) {
        if (t.length() != LENGTH) {
            return false;
        }
        for (int i = 0; i < t.length(); i++) {
            if (ALPHABET.indexOf(t.charAt(i)) < 0) {
                return false;
            }
        }
        return true;
    }

    static String generate() {
        char[] c = new char[LENGTH];
        for (int i = 0; i < c.length; i++) {
            c[i] = ALPHABET.charAt(RANDOM.nextInt(ALPHABET.length()));
        }
        return new String(c);
    }

    /** The token, read again when its file changed: another launcher's Regenerate counts at once. */
    synchronized String token() {
        try {
            java.nio.file.attribute.FileTime t = Files.getLastModifiedTime(file);
            if (!t.equals(read)) {
                String now = Files.readString(file, StandardCharsets.UTF_8).strip();
                if (shaped(now)) {
                    token = now;
                }
                read = t;
            }
        } catch (IOException e) {
            // the token last read
        }
        return token;
    }

    private java.nio.file.attribute.FileTime read;

    Path file() {
        return file;
    }

    /** A new token, written over the file. */
    synchronized String regenerate() throws IOException {
        String t = generate();
        Path dir = file.toAbsolutePath().getParent();
        Files.createDirectories(dir);
        Path tmp = Files.createTempFile(dir, ".token", ".tmp");
        try {
            MachineStore.ownerOnly(tmp, false);
            Files.writeString(tmp, t + "\n", StandardCharsets.UTF_8);
            try {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
            }
        } finally {
            Files.deleteIfExists(tmp);
        }
        token = t;
        return t;
    }

    /** Whether {@code offered} is the token, compared in constant time. */
    boolean matches(String offered) {
        return equal(token(), offered);
    }

    /** {@code a} and {@code b} compared in a time that does not depend on where they differ. */
    static boolean equal(String a, String b) {
        if (a == null || b == null) {
            return false;
        }
        return MessageDigest.isEqual(a.getBytes(StandardCharsets.UTF_8), b.getBytes(StandardCharsets.UTF_8));
    }
}

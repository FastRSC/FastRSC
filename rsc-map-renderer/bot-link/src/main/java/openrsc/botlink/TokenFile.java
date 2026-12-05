// SPDX-License-Identifier: MIT
package openrsc.botlink;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermission;
import java.util.Collections;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import org.jetbrains.annotations.Nullable;

/**
 * The session token that opens each account, from a file of {@code name<TAB>token} lines ({@code #} comments and blank
 * lines skipped): a link says HELLO with the token, and opens the accounts of its session's user. The usual file is one
 * line, {@code *} and a runner's session token, for every account; a named line gives one account another token. Names
 * match in any case. A token is 20 characters of {@code [A-Za-z0-9]}.
 */
public final class TokenFile {

    /** The name of the line whose token opens every account not named. */
    public static final String ANY = "*";

    private final Map<String, String> tokens;

    private TokenFile(Map<String, String> tokens) {
        this.tokens = Collections.unmodifiableMap(tokens);
    }

    /**
     * Reads {@code path}.
     *
     * @throws IOException when it cannot be read, a line is malformed, or others than its owner may read it
     */
    public static TokenFile load(Path path) throws IOException {
        try {
            Set<PosixFilePermission> perms = Files.getPosixFilePermissions(path);
            if (perms.contains(PosixFilePermission.GROUP_READ) || perms.contains(PosixFilePermission.OTHERS_READ)) {
                throw new IOException(path + " holds login tokens and is readable by others: chmod 600 it");
            }
        } catch (UnsupportedOperationException e) {
            // not a POSIX file system: nothing to check
        }
        Map<String, String> out = new HashMap<>();
        int n = 0;
        for (String line : Files.readAllLines(path, StandardCharsets.UTF_8)) {
            n++;
            String t = line.strip();
            if (t.isEmpty() || t.startsWith("#")) {
                continue;
            }
            String[] f = t.split("\t");
            if (f.length != 2 || !shaped(f[1].strip())) {
                throw new IOException(path + ":" + n + ": not <name><TAB><20-character token>");
            }
            out.put(key(f[0]), f[1].strip());
        }
        return new TokenFile(out);
    }

    public static TokenFile of(Map<String, String> tokens) {
        Map<String, String> out = new HashMap<>();
        tokens.forEach((k, v) -> out.put(key(k), v));
        return new TokenFile(out);
    }

    /** One token for every account. */
    public static TokenFile session(String token) {
        return of(Map.of(ANY, token));
    }

    /** The token of {@code name}, else the {@code *} line's; null when the file has neither. */
    public @Nullable String token(String name) {
        String t = tokens.get(key(name));
        return t != null ? t : tokens.get(ANY);
    }

    /** The distinct tokens, in no order. */
    public Set<String> sessions() {
        return Set.copyOf(tokens.values());
    }

    public int size() {
        return tokens.size();
    }

    /** Whether {@code s} has a login token's shape: 20 characters of {@code [A-Za-z0-9]}. */
    public static boolean shaped(String s) {
        return s.length() == 20 && s.chars().allMatch(c -> c < 128 && Character.isLetterOrDigit(c));
    }

    private static String key(String name) {
        return name.strip().toLowerCase(Locale.ROOT);
    }
}

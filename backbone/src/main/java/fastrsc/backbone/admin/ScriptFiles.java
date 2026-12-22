package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import java.nio.charset.StandardCharsets;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;

/**
 * A user's bot script files, as the lab syncs them (docs/hosted-engine.md §12.1): each a path and its text, with a version
 * that every change of it takes anew from one sequence, so no version is ever a file's twice. A change names the version
 * it was made on ({@code base}, 0 for a file new to the user): one made on another is refused as {@link
 * HostedRefused#STALE} with the version the file has, and the page merges and tries again. Writes take the user's row
 * first, so two of the user's at once go one after the other, and the caps hold across them: {@link #FILE_MOST} bytes a
 * file, {@link #USER_MOST} and {@link #USER_FILES} the user's files together.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class ScriptFiles {

    /** The most bytes of a file's text, as UTF-8. */
    public static final int FILE_MOST = 128 * 1024;
    /** The most bytes of a user's files together. */
    public static final int USER_MOST = 2 * 1024 * 1024;
    /** The most files a user has. */
    public static final int USER_FILES = 256;
    /** The most segments of a path. */
    public static final int PATH_SEGMENTS = 8;
    /** The most bytes of a path. */
    public static final int PATH_MOST = 200;

    private static final Pattern SEGMENT = Pattern.compile("[A-Za-z0-9_][A-Za-z0-9_. ()-]{0,63}");

    /** A file as a listing has it: its path, version, size in bytes and when it last changed (epoch ms). */
    public record File(String path, long version, int bytes, long updatedMs) {}

    /** A file whole. */
    public record Text(String path, long version, String text) {}

    private final Database db;

    ScriptFiles(Database db) {
        this.db = db;
    }

    /** Whether {@code path} is a file's path: segments split by {@code /}, each of letters, digits and {@code _ . ( ) -} and spaces, none starting with a dot or a space. */
    public static boolean valid(String path) {
        if (path == null || path.isEmpty() || path.getBytes(StandardCharsets.UTF_8).length > PATH_MOST) {
            return false;
        }
        String[] segments = path.split("/", -1);
        if (segments.length > PATH_SEGMENTS) {
            return false;
        }
        for (String s : segments) {
            if (!SEGMENT.matcher(s).matches()) {
                return false;
            }
        }
        return true;
    }

    private static String path(String path) {
        if (!valid(path)) {
            throw HostedRefused.rules("not a file's path: segments of letters, digits, _ . ( ) - and spaces, at most "
                    + PATH_SEGMENTS + " of them and " + PATH_MOST + " bytes");
        }
        return path;
    }

    /** The user's files, by path. */
    public List<File> list(long user) {
        return db.idempotent(c -> {
            List<File> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT path, version, bytes, (extract(epoch FROM updated_at) * 1000)::bigint "
                    + "FROM script_files WHERE user_id = ? ORDER BY path COLLATE \"C\"")) {
                p.setLong(1, user);
                try (ResultSet r = p.executeQuery()) {
                    while (r.next()) {
                        out.add(new File(r.getString(1), r.getLong(2), r.getInt(3), r.getLong(4)));
                    }
                }
            }
            return out;
        });
    }

    /** The user's file at {@code path}; {@link HostedRefused#NOT_FOUND} for none. */
    public Text read(long user, String path) {
        String at = path(path);
        Text t = db.idempotent(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT version, text FROM script_files WHERE user_id = ? AND path = ?")) {
                p.setLong(1, user);
                p.setString(2, at);
                try (ResultSet r = p.executeQuery()) {
                    return r.next() ? new Text(at, r.getLong(1), r.getString(2)) : null;
                }
            }
        });
        if (t == null) {
            throw HostedRefused.notFound("no file " + at + " of yours");
        }
        return t;
    }

    /** Every file of the user's whole, by path: what a compile of theirs reads. */
    public Map<String, Text> all(long user) {
        return db.snapshot(c -> all(c, user));
    }

    static Map<String, Text> all(Connection c, long user) throws SQLException {
        Map<String, Text> out = new LinkedHashMap<>();
        try (PreparedStatement p = c.prepareStatement("SELECT path, version, text FROM script_files WHERE user_id = ? ORDER BY path COLLATE \"C\"")) {
            p.setLong(1, user);
            try (ResultSet r = p.executeQuery()) {
                while (r.next()) {
                    out.put(r.getString(1), new Text(r.getString(1), r.getLong(2), r.getString(3)));
                }
            }
        }
        return out;
    }

    /**
     * Writes {@code text} to the user's file at {@code path}, made on version {@code base} (0 for a file the user has
     * not): its new version, the file as a listing has it.
     */
    public File write(long user, String path, String text, long base) {
        String at = path(path);
        if (text == null || text.indexOf('\0') >= 0) {
            throw HostedRefused.rules("a file's text is text, with no NUL");
        }
        int bytes = text.getBytes(StandardCharsets.UTF_8).length;
        if (bytes > FILE_MOST) {
            throw tooBig("a file is at most " + FILE_MOST + " bytes; this is " + bytes);
        }
        return db.tx(c -> {
            lockUser(c, user);
            long now = version(c, user, at);
            stale(at, now, base);
            caps(c, user, at, bytes, now == 0);
            try (PreparedStatement p = c.prepareStatement("INSERT INTO script_files (user_id, path, text, version) "
                    + "VALUES (?, ?, ?, nextval('script_file_versions')) ON CONFLICT (user_id, path) DO UPDATE "
                    + "SET text = excluded.text, version = excluded.version, updated_at = now() "
                    + "RETURNING version, bytes, (extract(epoch FROM updated_at) * 1000)::bigint")) {
                p.setLong(1, user);
                p.setString(2, at);
                p.setString(3, text);
                try (ResultSet r = p.executeQuery()) {
                    r.next();
                    return new File(at, r.getLong(1), r.getInt(2), r.getLong(3));
                }
            }
        });
    }

    /** Renames the user's file at {@code from}, at version {@code base}, to {@code to}, which no file of theirs has: the file at its new path, its new version. */
    public File rename(long user, String from, String to, long base) {
        String a = path(from);
        String b = path(to);
        if (a.equals(b)) {
            throw HostedRefused.rules("a rename to the path it has");
        }
        return db.tx(c -> {
            lockUser(c, user);
            stale(a, version(c, user, a), base);
            long there = version(c, user, b);
            if (there != 0) {
                throw new HostedRefused(409, HostedRefused.STALE, "a file of yours is at " + b, Map.of("path", b, "version", there));
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE script_files SET path = ?, version = nextval('script_file_versions'), "
                    + "updated_at = now() WHERE user_id = ? AND path = ? RETURNING version, bytes, (extract(epoch FROM updated_at) * 1000)::bigint")) {
                p.setString(1, b);
                p.setLong(2, user);
                p.setString(3, a);
                try (ResultSet r = p.executeQuery()) {
                    r.next();
                    return new File(b, r.getLong(1), r.getInt(2), r.getLong(3));
                }
            }
        });
    }

    /** Deletes the user's file at {@code path}, at version {@code base}. */
    public void delete(long user, String path, long base) {
        String at = path(path);
        db.tx(c -> {
            lockUser(c, user);
            stale(at, version(c, user, at), base);
            try (PreparedStatement p = c.prepareStatement("DELETE FROM script_files WHERE user_id = ? AND path = ?")) {
                p.setLong(1, user);
                p.setString(2, at);
                p.executeUpdate();
            }
            return null;
        });
    }

    private static void lockUser(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM users WHERE id = ? FOR UPDATE")) {
            p.setLong(1, user);
            try (ResultSet r = p.executeQuery()) {
                if (!r.next()) {
                    throw HostedRefused.notFound("no such user");
                }
            }
        }
    }

    /** The version of the user's file at {@code path}, 0 for none. */
    private static long version(Connection c, long user, String path) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT version FROM script_files WHERE user_id = ? AND path = ?")) {
            p.setLong(1, user);
            p.setString(2, path);
            try (ResultSet r = p.executeQuery()) {
                return r.next() ? r.getLong(1) : 0;
            }
        }
    }

    private static void stale(String path, long now, long base) {
        if (now != base) {
            throw new HostedRefused(409, HostedRefused.STALE, now == 0 ? "no file of yours is at " + path
                    : path + " changed since: it is at version " + now, Map.of("path", path, "version", now));
        }
    }

    /** The user's files with {@code path}'s {@code bytes}, a new file when {@code adds}, held to the user's caps. */
    private static void caps(Connection c, long user, String path, int bytes, boolean adds) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT coalesce(sum(bytes), 0), count(*) FROM script_files WHERE user_id = ? AND path <> ?")) {
            p.setLong(1, user);
            p.setString(2, path);
            try (ResultSet r = p.executeQuery()) {
                r.next();
                long total = r.getLong(1) + bytes;
                if (total > USER_MOST) {
                    throw tooBig("your files are at most " + USER_MOST + " bytes together; these would be " + total);
                }
                if (adds && r.getLong(2) + 1 > USER_FILES) {
                    throw tooBig("you have at most " + USER_FILES + " files");
                }
            }
        }
    }

    private static HostedRefused tooBig(String message) {
        return new HostedRefused(413, HostedRefused.TOO_BIG, message,
                Map.of("fileMost", FILE_MOST, "userMost", USER_MOST, "userFiles", USER_FILES));
    }
}

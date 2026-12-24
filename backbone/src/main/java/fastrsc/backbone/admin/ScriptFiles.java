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
 * file, {@link #USER_MOST} and {@link #USER_FILES} the user's files together. Each file is of the bot API version it
 * was written for ({@code api}), and is migrated to the current one ({@link HostedBots#API}) as a deploy brings it
 * (docs/hosted-engine.md §12.4): its text before its last migration kept, and why one left it as it was.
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

    /**
     * A file as a listing has it: its path, version, size in bytes, when it last changed (epoch ms), the bot API version
     * it is written for, and why the last migration left it at that one ("" for none).
     */
    public record File(String path, long version, int bytes, long updatedMs, int api, String stuck) {}

    /** A file whole, with the text and the version it had before its last migration, if one changed it. */
    public record Text(String path, long version, String text, int api, String stuck, String original,
            Integer originalApi) {}

    private static final String TEXT = "path, version, text, api, stuck, original, original_api";
    private static final String FILE = "version, bytes, (extract(epoch FROM updated_at) * 1000)::bigint, api, stuck";

    private static Text text(ResultSet r) throws SQLException {
        int originalApi = r.getInt(7);
        return new Text(r.getString(1), r.getLong(2), r.getString(3), r.getInt(4), r.getString(5), r.getString(6),
                r.wasNull() ? null : originalApi);
    }

    private static File file(String path, ResultSet r) throws SQLException {
        return new File(path, r.getLong(1), r.getInt(2), r.getLong(3), r.getInt(4), r.getString(5));
    }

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
            try (PreparedStatement p = c.prepareStatement("SELECT path, " + FILE + " FROM script_files WHERE user_id = ?"
                    + " ORDER BY path COLLATE \"C\"")) {
                p.setLong(1, user);
                try (ResultSet r = p.executeQuery()) {
                    while (r.next()) {
                        String path = r.getString(1);
                        out.add(new File(path, r.getLong(2), r.getInt(3), r.getLong(4), r.getInt(5), r.getString(6)));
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
            try (PreparedStatement p = c.prepareStatement("SELECT " + TEXT + " FROM script_files WHERE user_id = ? AND path = ?")) {
                p.setLong(1, user);
                p.setString(2, at);
                try (ResultSet r = p.executeQuery()) {
                    return r.next() ? text(r) : null;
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
        try (PreparedStatement p = c.prepareStatement("SELECT " + TEXT + " FROM script_files WHERE user_id = ? ORDER BY path COLLATE \"C\"")) {
            p.setLong(1, user);
            try (ResultSet r = p.executeQuery()) {
                while (r.next()) {
                    out.put(r.getString(1), text(r));
                }
            }
        }
        return out;
    }

    /** The users with a file of an earlier bot API than {@link HostedBots#API}, stuck or not. */
    public List<Long> behind() {
        return db.snapshot(c -> {
            List<Long> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT DISTINCT user_id FROM script_files WHERE api < ? ORDER BY user_id")) {
                p.setInt(1, HostedBots.API);
                try (ResultSet r = p.executeQuery()) {
                    while (r.next()) {
                        out.add(r.getLong(1));
                    }
                }
            }
            return out;
        });
    }

    /**
     * The user's file {@code was} migrated to {@link HostedBots#API}: {@code text} its text now, null where the
     * migrations changed nothing, when it keeps its version; its text before this migration kept. Nothing where the
     * file changed since {@code was} was read: what changed it migrates it again, at the next deploy.
     */
    public void migrated(long user, Text was, String text) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement(text == null
                    ? "UPDATE script_files SET api = ?, stuck = '' WHERE user_id = ? AND path = ? AND version = ?"
                    : "UPDATE script_files SET api = ?, stuck = '', original = text, original_api = api, text = ?,"
                            + " version = nextval('script_file_versions'),"
                            + " updated_at = now() WHERE user_id = ? AND path = ? AND version = ?")) {
                int i = 1;
                p.setInt(i++, HostedBots.API);
                if (text != null) {
                    p.setString(i++, text);
                }
                p.setLong(i++, user);
                p.setString(i++, was.path());
                p.setLong(i, was.version());
                p.executeUpdate();
            }
            return null;
        });
    }

    /** The user's file {@code was} left at its version by a migration that cannot rewrite it, for {@code why}. */
    public void stuck(long user, Text was, String why) {
        db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE script_files SET stuck = ? WHERE user_id = ? AND path = ?"
                    + " AND version = ?")) {
                p.setString(1, why);
                p.setLong(2, user);
                p.setString(3, was.path());
                p.setLong(4, was.version());
                p.executeUpdate();
            }
            return null;
        });
    }

    /**
     * Writes {@code text}, of bot API version {@code api}, to the user's file at {@code path}, made on version {@code
     * base} (0 for a file the user has not): its new version, the file as a listing has it.
     */
    public File write(long user, String path, String text, long base, int api) {
        String at = path(path);
        if (text == null || text.indexOf('\0') >= 0) {
            throw HostedRefused.rules("a file's text is text, with no NUL");
        }
        if (api < 0 || api > HostedBots.API) {
            throw HostedRefused.rules("api is a bot API version, 0 to " + HostedBots.API);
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
            try (PreparedStatement p = c.prepareStatement("INSERT INTO script_files (user_id, path, text, version, api) "
                    + "VALUES (?, ?, ?, nextval('script_file_versions'), ?) ON CONFLICT (user_id, path) DO UPDATE "
                    + "SET text = excluded.text, version = excluded.version, api = excluded.api, stuck = '', updated_at = now()"
                    + " RETURNING " + FILE)) {
                p.setLong(1, user);
                p.setString(2, at);
                p.setString(3, text);
                p.setInt(4, api);
                try (ResultSet r = p.executeQuery()) {
                    r.next();
                    return file(at, r);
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
                    + "updated_at = now() WHERE user_id = ? AND path = ? RETURNING " + FILE)) {
                p.setString(1, b);
                p.setLong(2, user);
                p.setString(3, a);
                try (ResultSet r = p.executeQuery()) {
                    r.next();
                    return file(b, r);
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

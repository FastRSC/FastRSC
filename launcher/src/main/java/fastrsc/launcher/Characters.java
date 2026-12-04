package fastrsc.launcher;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Pattern;

/**
 * The characters' files (docs/launcher-tunnel.md §3): one a character, {@code <folder>/<name>.properties}, a line a
 * realm, {@code <realm>.world=} its world's number or {@code default}. Anything may write one; a login reads its realm's
 * line at that moment. A write changes only its own line, so the file's other lines and comments stay.
 */
final class Characters {

    static final String DEFAULT = "default";
    static final String SUFFIX = ".properties";
    /** A character's name as a file's: the game's letters, digits, spaces, {@code _} and {@code -}. */
    private static final Pattern NAME = Pattern.compile("[A-Za-z0-9_-]([A-Za-z0-9 _-]{0,18}[A-Za-z0-9_-])?");

    private final Path folder;

    Characters(Path folder) {
        this.folder = folder;
    }

    Path folder() {
        return folder;
    }

    /** A realm's key in a file: the realm's id, lower case. */
    static String key(String realm) {
        return realm.toLowerCase(Locale.ROOT) + ".world";
    }

    static boolean nameable(String name) {
        return NAME.matcher(name).matches();
    }

    /** The file of {@code name}: the one there whatever its case, else one named as given. */
    Path file(String name) throws IOException {
        Path exact = folder.resolve(name + SUFFIX);
        if (Files.isRegularFile(exact) || !Files.isDirectory(folder)) {
            return exact;
        }
        try (DirectoryStream<Path> d = Files.newDirectoryStream(folder, "*" + SUFFIX)) {
            for (Path p : d) {
                String f = p.getFileName().toString();
                if (f.substring(0, f.length() - SUFFIX.length()).equalsIgnoreCase(name)) {
                    return p;
                }
            }
        }
        return exact;
    }

    /** The characters that have a file, by its name, sorted. */
    java.util.List<String> names() throws IOException {
        java.util.List<String> out = new java.util.ArrayList<>();
        if (!Files.isDirectory(folder)) {
            return out;
        }
        try (DirectoryStream<Path> d = Files.newDirectoryStream(folder, "*" + SUFFIX)) {
            for (Path p : d) {
                String f = p.getFileName().toString();
                out.add(f.substring(0, f.length() - SUFFIX.length()));
            }
        }
        out.sort(String.CASE_INSENSITIVE_ORDER);
        return out;
    }

    /** A file with {@code default} for every realm, for each of {@code names} that has none. */
    void ensure(Collection<String> names, Collection<String> realms) throws IOException {
        Files.createDirectories(folder);
        for (String name : names) {
            if (!nameable(name) || Files.exists(file(name))) {
                continue;
            }
            StringBuilder b = new StringBuilder("# The world each realm's logins of " + name
                    + " go to: a world's number, or default, the launcher's choice.\n");
            for (String r : realms) {
                b.append(key(r)).append('=').append(DEFAULT).append('\n');
            }
            Path tmp = Files.createTempFile(folder, ".character", ".tmp");
            try {
                Files.writeString(tmp, b, StandardCharsets.UTF_8);
                Files.move(tmp, folder.resolve(name + SUFFIX), StandardCopyOption.ATOMIC_MOVE);
            } catch (java.nio.file.FileAlreadyExistsException e) {
                // written meanwhile: that one stands
            } finally {
                Files.deleteIfExists(tmp);
            }
        }
    }

    /** Each realm's line of {@code name}'s file, by realm id; empty for no file. */
    Map<String, String> read(String name) throws IOException {
        Map<String, String> out = new LinkedHashMap<>();
        Path f = file(name);
        if (!Files.isRegularFile(f)) {
            return out;
        }
        for (String line : Files.readAllLines(f, StandardCharsets.UTF_8)) {
            String l = line.strip();
            int eq = l.indexOf('=');
            if (l.startsWith("#") || eq < 0) {
                continue;
            }
            String k = l.substring(0, eq).strip().toLowerCase(Locale.ROOT);
            if (k.endsWith(".world")) {
                out.put(k.substring(0, k.length() - ".world".length()), l.substring(eq + 1).strip());
            }
        }
        return out;
    }

    /**
     * {@code name}'s world in {@code realm}: a world's number, or {@link #DEFAULT} for a value missing or not a number
     * of {@code realm}'s worlds as {@code known} says.
     */
    String world(String name, String realm) throws IOException {
        String v = read(name).get(realm.toLowerCase(Locale.ROOT));
        return v == null || !number(v) ? DEFAULT : v;
    }

    static boolean number(String v) {
        return v.matches("[0-9]{1,9}");
    }

    /** {@code name}'s line for {@code realm} set to {@code world}, the file's other lines as they were. */
    void write(String name, String realm, String world) throws IOException {
        if (!nameable(name)) {
            throw new IllegalArgumentException("not a character's name: " + name);
        }
        if (!world.equals(DEFAULT) && !number(world)) {
            throw new IllegalArgumentException("a world is a number or default: " + world);
        }
        Files.createDirectories(folder);
        Path f = file(name);
        List<String> lines = Files.isRegularFile(f) ? new ArrayList<>(Files.readAllLines(f, StandardCharsets.UTF_8))
                : new ArrayList<>();
        String key = key(realm);
        boolean set = false;
        for (int i = 0; i < lines.size(); i++) {
            String l = lines.get(i).strip();
            int eq = l.indexOf('=');
            if (!l.startsWith("#") && eq > 0 && l.substring(0, eq).strip().equalsIgnoreCase(key)) {
                lines.set(i, key + "=" + world);
                set = true;
            }
        }
        if (!set) {
            lines.add(key + "=" + world);
        }
        Path tmp = Files.createTempFile(folder, ".character", ".tmp");
        try {
            Files.writeString(tmp, String.join("\n", lines) + "\n", StandardCharsets.UTF_8);
            try {
                Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING);
            }
        } finally {
            Files.deleteIfExists(tmp);
        }
    }
}

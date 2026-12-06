package fastrsc.launcher;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardWatchEventKinds;
import java.nio.file.WatchKey;
import java.nio.file.WatchService;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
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
    private static final String TEMP_PREFIX = ".character";
    private static final String TEMP_SUFFIX = ".tmp";
    /** How long the folder is quiet before {@link #watch} says it changed, and the longest a change waits for that. */
    static final long QUIET_MS = 50;
    static final long LONGEST_MS = 500;

    private final Path folder;
    /** Each file as this launcher last wrote it, by its file's name; dropped once the file is seen otherwise. */
    private final Map<String, String> written = new ConcurrentHashMap<>();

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
            String f = name + SUFFIX;
            String content = b.toString();
            Path tmp = Files.createTempFile(folder, TEMP_PREFIX, TEMP_SUFFIX);
            try {
                Files.writeString(tmp, content, StandardCharsets.UTF_8);
                written.put(f, content);
                Files.move(tmp, folder.resolve(f), StandardCopyOption.ATOMIC_MOVE);
            } catch (java.nio.file.FileAlreadyExistsException e) {
                // written meanwhile: that one stands
                written.remove(f, content);
            } catch (IOException | RuntimeException e) {
                written.remove(f, content);
                throw e;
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

    /**
     * Each of {@code names}' line for {@code realm} set to {@code world} by {@link #write}, every one tried: the ones that
     * could not be written, by name in {@code names}' order, each with why.
     */
    Map<String, String> writeEach(List<String> names, String realm, String world) {
        Map<String, String> failed = new LinkedHashMap<>();
        for (String name : names) {
            try {
                write(name, realm, world);
            } catch (IOException | IllegalArgumentException e) {
                failed.put(name, String.valueOf(e.getMessage()));
            }
        }
        return failed;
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
        String content = String.join("\n", lines) + "\n";
        String file = f.getFileName().toString();
        Path tmp = Files.createTempFile(folder, TEMP_PREFIX, TEMP_SUFFIX);
        try {
            Files.writeString(tmp, content, StandardCharsets.UTF_8);
            // Before the move, so the watcher's look at the file after it finds it as written.
            written.put(file, content);
            try {
                Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING);
            }
        } catch (IOException | RuntimeException e) {
            written.remove(file, content);
            throw e;
        } finally {
            Files.deleteIfExists(tmp);
        }
    }

    /**
     * The folder watched until interrupted: {@code changed} run once for each burst of changes to it, a burst over once
     * the folder has been quiet for {@link #QUIET_MS}, or {@link #LONGEST_MS} after it began. A burst of only this
     * launcher's own writes (its temporary files, files whose content is what it wrote) runs nothing.
     */
    void watch(Runnable changed) throws IOException, InterruptedException {
        Files.createDirectories(folder);
        try (WatchService w = folder.getFileSystem().newWatchService()) {
            folder.register(w, StandardWatchEventKinds.ENTRY_CREATE, StandardWatchEventKinds.ENTRY_MODIFY,
                    StandardWatchEventKinds.ENTRY_DELETE);
            while (true) {
                Set<Path> touched = new HashSet<>();
                boolean lost = drain(w.take(), touched);
                long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(LONGEST_MS);
                for (WatchKey k; System.nanoTime() < end && (k = w.poll(QUIET_MS, TimeUnit.MILLISECONDS)) != null; ) {
                    lost |= drain(k, touched);
                }
                if (lost || !touched.stream().allMatch(this::ours)) {
                    changed.run();
                }
            }
        }
    }

    /** {@code k}'s files added to {@code touched}; true when events were lost (an overflow names no file). */
    private static boolean drain(WatchKey k, Set<Path> touched) {
        boolean lost = false;
        for (var e : k.pollEvents()) {
            if (e.context() instanceof Path p) {
                touched.add(p);
            } else {
                lost = true;
            }
        }
        k.reset();
        return lost;
    }

    /** Whether the folder's file {@code name} is one of this launcher's temporary files, or as it last wrote it. */
    private boolean ours(Path name) {
        String f = name.toString();
        if (f.startsWith(TEMP_PREFIX) && f.endsWith(TEMP_SUFFIX)) {
            return true;
        }
        String was = written.get(f);
        if (was == null) {
            return false;
        }
        try {
            if (Files.readString(folder.resolve(f), StandardCharsets.UTF_8).equals(was)) {
                return true;
            }
        } catch (IOException e) {
            // gone or unreadable: changed
        }
        written.remove(f, was);
        return false;
    }
}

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
import java.util.function.Supplier;
import java.util.regex.Pattern;

/**
 * The characters' files (docs/launcher-tunnel.md §3): one a character of a realm, {@code
 * ~/FastRSC/<Realm>/characters/<name>.properties}, the realm's folder as {@link Places#realmFolder} names it, holding
 * {@code world=} its world's number or {@code default}. Anything may write one; a login reads it at that moment. A write
 * changes only that line, so the file's other lines and comments stay.
 */
final class Characters {

    static final String DEFAULT = "default";
    static final String SUFFIX = ".properties";
    /** A realm's folder's folder of characters' files. */
    static final String FOLDER = "characters";
    private static final String KEY = "world";
    /** A character's name as a file's: the game's letters, digits, spaces, {@code _} and {@code -}. */
    private static final Pattern NAME = Pattern.compile("[A-Za-z0-9_-]([A-Za-z0-9 _-]{0,18}[A-Za-z0-9_-])?");
    private static final String TEMP_PREFIX = ".character";
    private static final String TEMP_SUFFIX = ".tmp";
    /** How long the folders are quiet before {@link #watch} says they changed, and the longest a change waits for that. */
    static final long QUIET_MS = 50;
    static final long LONGEST_MS = 500;
    /** How often {@link #watch}, with nothing changing, looks for a realm's folder to watch too. */
    static final long REALMS_MS = 1000;

    /** {@code ~/FastRSC}, the realms' folders' folder. */
    private final Path folders;
    /** Each file as this launcher last wrote it, by its path; dropped once the file is seen otherwise. */
    private final Map<Path, String> written = new ConcurrentHashMap<>();

    /**
     * The worlds {@code ::world} wrote from connections a client's {@code POST /play} upgraded, by realm and character, each
     * with the world that client sent: in memory alone.
     */
    private final Map<String, Commanded> commanded = new ConcurrentHashMap<>();

    /** A {@code ::world}'s world, {@code world}, typed on a connection upgraded to {@code sent}. */
    private record Commanded(String sent, String world) {}

    Characters(Path folders) {
        this.folders = folders;
    }

    /**
     * {@code ::world} wrote {@code world} for {@code name} in {@code realm} on a connection a client's {@code POST /play}
     * upgraded to {@code sent}, the world that client chose: its next logins upgraded to {@code sent} go to {@code world}
     * instead ({@link #upgraded}).
     */
    void commanded(String name, String realm, String sent, String world) {
        commanded.put(key(name, realm), new Commanded(sent, world));
    }

    /**
     * The world a login of {@code name}'s in {@code realm} upgraded to {@code sent} goes to: the world {@code ::world}
     * wrote last on a connection upgraded to the same, while the file still says it, since a GUI client sends its own
     * choice again with each login of its session (docs/launcher-tunnel.md §8); else {@code sent}. An upgrade to another
     * world, the client's choice changed, or the file written since by anything else, ends it.
     */
    String upgraded(String name, String realm, String sent) throws IOException {
        String key = key(name, realm);
        Commanded c = commanded.get(key);
        if (c == null) {
            return sent;
        }
        if (!c.sent().equals(sent) || !c.world().equals(world(name, realm))) {
            commanded.remove(key, c);
            return sent;
        }
        return c.world();
    }

    private static String key(String name, String realm) {
        return realm.toLowerCase(Locale.ROOT) + "/" + name.toLowerCase(Locale.ROOT);
    }

    /** {@code ~/FastRSC}, the realms' folders' folder. */
    Path folders() {
        return folders;
    }

    /** {@code realm}'s characters' files' folder, in the folder {@link Places#folders(String)} gives the realm. */
    Path folder(String realm) {
        return folders.resolve(Places.realmFolder(realm.toLowerCase(Locale.ROOT))).resolve(FOLDER);
    }

    static boolean nameable(String name) {
        return NAME.matcher(name).matches();
    }

    /** The file of {@code name} in {@code realm}: the one there whatever its case, else one named as given. */
    Path file(String name, String realm) throws IOException {
        Path folder = folder(realm);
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

    /** The realms' folders that hold a folder of characters' files, by name, sorted. */
    List<String> realms() throws IOException {
        List<String> out = new ArrayList<>();
        if (!Files.isDirectory(folders)) {
            return out;
        }
        try (DirectoryStream<Path> d = Files.newDirectoryStream(folders, p -> Files.isDirectory(p.resolve(FOLDER)))) {
            for (Path p : d) {
                out.add(p.getFileName().toString());
            }
        }
        out.sort(String.CASE_INSENSITIVE_ORDER);
        return out;
    }

    /** The characters of {@code realm} that have a file, by its name, sorted. */
    List<String> names(String realm) throws IOException {
        List<String> out = new ArrayList<>();
        Path folder = folder(realm);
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

    /** A file saying {@code default} in {@code realm}'s folder, for each of {@code names} that has none. */
    void ensure(String realm, Collection<String> names) throws IOException {
        Path folder = Files.createDirectories(folder(realm));
        String content = KEY + "=" + DEFAULT + "\n";
        for (String name : names) {
            if (!nameable(name) || Files.exists(file(name, realm))) {
                continue;
            }
            Path f = folder.resolve(name + SUFFIX);
            Path tmp = Files.createTempFile(folder, TEMP_PREFIX, TEMP_SUFFIX);
            try {
                Files.writeString(tmp, content, StandardCharsets.UTF_8);
                written.put(f, content);
                Files.move(tmp, f, StandardCopyOption.ATOMIC_MOVE);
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

    /** The {@code world=} line's value of {@code name}'s file in {@code realm}, as written; null for no file or line. */
    String read(String name, String realm) throws IOException {
        Path f = file(name, realm);
        if (!Files.isRegularFile(f)) {
            return null;
        }
        String out = null;
        for (String line : Files.readAllLines(f, StandardCharsets.UTF_8)) {
            String l = line.strip();
            int eq = l.indexOf('=');
            if (!l.startsWith("#") && eq >= 0 && l.substring(0, eq).strip().equalsIgnoreCase(KEY)) {
                out = l.substring(eq + 1).strip();
            }
        }
        return out;
    }

    /** {@code name}'s world in {@code realm}: a world's number, or {@link #DEFAULT} for a value missing or not a number. */
    String world(String name, String realm) throws IOException {
        String v = read(name, realm);
        return v == null || !number(v) ? DEFAULT : v;
    }

    static boolean number(String v) {
        return v.matches("[0-9]{1,9}");
    }

    /**
     * Each of {@code names}' world in {@code realm} set to {@code world} by {@link #write}, every one tried: the ones that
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

    /** {@code name}'s {@code world=} line in {@code realm} set to {@code world}, the file's other lines as they were. */
    void write(String name, String realm, String world) throws IOException {
        if (!nameable(name)) {
            throw new IllegalArgumentException("not a character's name: " + name);
        }
        if (!world.equals(DEFAULT) && !number(world)) {
            throw new IllegalArgumentException("a world is a number or default: " + world);
        }
        Path folder = Files.createDirectories(folder(realm));
        Path f = file(name, realm);
        List<String> lines = Files.isRegularFile(f) ? new ArrayList<>(Files.readAllLines(f, StandardCharsets.UTF_8))
                : new ArrayList<>();
        boolean set = false;
        for (int i = 0; i < lines.size(); i++) {
            String l = lines.get(i).strip();
            int eq = l.indexOf('=');
            if (!l.startsWith("#") && eq > 0 && l.substring(0, eq).strip().equalsIgnoreCase(KEY)) {
                lines.set(i, KEY + "=" + world);
                set = true;
            }
        }
        if (!set) {
            lines.add(KEY + "=" + world);
        }
        String content = String.join("\n", lines) + "\n";
        Path tmp = Files.createTempFile(folder, TEMP_PREFIX, TEMP_SUFFIX);
        try {
            Files.writeString(tmp, content, StandardCharsets.UTF_8);
            // Before the move, so the watcher's look at the file after it finds it as written.
            written.put(f, content);
            try {
                Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, f, StandardCopyOption.REPLACE_EXISTING);
            }
        } catch (IOException | RuntimeException e) {
            written.remove(f, content);
            throw e;
        } finally {
            Files.deleteIfExists(tmp);
        }
    }

    /**
     * The folders of {@code realms} watched until interrupted, each realm {@code realms} names later too: {@code changed}
     * run once for each burst of changes to them, a burst over once they have been quiet for {@link #QUIET_MS}, or {@link
     * #LONGEST_MS} after it began. A burst of only this launcher's own writes (its temporary files, files whose content is
     * what it wrote) runs nothing.
     */
    void watch(Supplier<? extends Collection<String>> realms, Runnable changed) throws IOException, InterruptedException {
        try (WatchService w = folders.getFileSystem().newWatchService()) {
            Set<Path> watched = new HashSet<>();
            while (true) {
                for (String realm : realms.get()) {
                    Path f = folder(realm);
                    if (!watched.contains(f)) {
                        Files.createDirectories(f).register(w, StandardWatchEventKinds.ENTRY_CREATE,
                                StandardWatchEventKinds.ENTRY_MODIFY, StandardWatchEventKinds.ENTRY_DELETE);
                        watched.add(f);
                    }
                }
                WatchKey first = w.poll(REALMS_MS, TimeUnit.MILLISECONDS);
                if (first == null) {
                    continue;
                }
                Set<Path> touched = new HashSet<>();
                boolean lost = drain(first, touched, watched);
                long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(LONGEST_MS);
                for (WatchKey k; System.nanoTime() < end && (k = w.poll(QUIET_MS, TimeUnit.MILLISECONDS)) != null; ) {
                    lost |= drain(k, touched, watched);
                }
                if (lost || !touched.stream().allMatch(this::ours)) {
                    changed.run();
                }
            }
        }
    }

    /**
     * {@code k}'s files added to {@code touched}, its folder dropped from {@code watched} once it is gone; true when events
     * were lost (an overflow names no file).
     */
    private static boolean drain(WatchKey k, Set<Path> touched, Set<Path> watched) {
        Path folder = (Path) k.watchable();
        boolean lost = false;
        for (var e : k.pollEvents()) {
            if (e.context() instanceof Path p) {
                touched.add(folder.resolve(p));
            } else {
                lost = true;
            }
        }
        if (!k.reset()) {
            watched.remove(folder);
            lost = true;
        }
        return lost;
    }

    /** Whether the file {@code f} is one of this launcher's temporary files, or as it last wrote it. */
    private boolean ours(Path f) {
        String name = f.getFileName().toString();
        if (name.startsWith(TEMP_PREFIX) && name.endsWith(TEMP_SUFFIX)) {
            return true;
        }
        String was = written.get(f);
        if (was == null) {
            return false;
        }
        try {
            if (Files.readString(f, StandardCharsets.UTF_8).equals(was)) {
                return true;
            }
        } catch (IOException e) {
            // gone or unreadable: changed
        }
        written.remove(f, was);
        return false;
    }
}

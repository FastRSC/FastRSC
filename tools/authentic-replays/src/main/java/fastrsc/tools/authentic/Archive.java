package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.function.Consumer;

/** The replay directories under an archive root, each named by its archive and contributor. */
public final class Archive {

    /**
     * One replay directory.
     *
     * @param archive     the cloned repository's directory name
     * @param contributor the top-level directory within it
     * @param relative    the path below the archive
     * @param id          the recording's ID ({@link Recordings}), shared by every copy of it
     */
    public record Entry(Path dir, String archive, String contributor, String relative, String id) {}

    private Archive() {}

    /** The two archives, each cloned into its own directory under the root. */
    public static final List<String> ARCHIVES = List.of("rscplus-replays", "rscplus-supplemental-replays");

    /** Every replay directory in the archives below {@code root}, sorted by path; symbolic links are not followed. */
    public static List<Entry> entries(Path root) throws IOException {
        List<Entry> out = new ArrayList<>();
        for (String archive : ARCHIVES) {
            Path dir = root.resolve(archive);
            if (Files.isDirectory(dir)) {
                walk(root, dir, out);
            }
        }
        out.sort(Comparator.comparing(e -> e.dir.toString()));
        return out;
    }

    private static void walk(Path root, Path start, List<Entry> out) throws IOException {
        Files.walkFileTree(start, new SimpleFileVisitor<>() {
            @Override
            public FileVisitResult preVisitDirectory(Path dir, BasicFileAttributes attrs) {
                if (dir.getFileName() != null && dir.getFileName().toString().equals(".git")) {
                    return FileVisitResult.SKIP_SUBTREE;
                }
                if (Replay.isReplay(dir)) {
                    Path rel = root.relativize(dir);
                    String archive = rel.getNameCount() > 0 ? rel.getName(0).toString() : "";
                    String contributor = rel.getNameCount() > 1 ? rel.getName(1).toString() : "";
                    String below = rel.getNameCount() > 1 ? rel.subpath(1, rel.getNameCount()).toString() : "";
                    out.add(new Entry(dir, archive, contributor, below, Recordings.id(dir)));
                }
                return FileVisitResult.CONTINUE;
            }
        });
    }

    /**
     * One entry per recording. A recording's keys are four random ints per login, so equal
     * {@code keys.bin} files mean copies of one recording: the supplemental archive's sanitised
     * re-exports, the bundled copies under its {@code bot204/dist}, converted twins of old-format
     * replays. The kept copy is the first by: the original archive, a {@code version.bin} present,
     * the higher format, the path.
     */
    public static List<Entry> unique(List<Entry> entries) throws IOException {
        Map<String, Entry> best = new HashMap<>();
        Map<String, Integer> format = new HashMap<>();
        for (Entry e : entries) {
            String key = HexFormat.of().formatHex(Files.readAllBytes(e.dir.resolve("keys.bin")));
            int f = formatOf(e.dir);
            Entry kept = best.get(key);
            if (kept == null || better(e, f, kept, format.get(key))) {
                best.put(key, e);
                format.put(key, f);
            }
        }
        List<Entry> out = new ArrayList<>(best.values());
        out.sort(Comparator.comparing(e -> e.dir.toString()));
        return out;
    }

    private static int formatOf(Path dir) throws IOException {
        Path v = dir.resolve("version.bin");
        if (!Files.isRegularFile(v) || Files.size(v) < 8) {
            return -1;
        }
        return java.nio.ByteBuffer.wrap(Files.readAllBytes(v)).getInt();
    }

    private static boolean better(Entry a, int fa, Entry b, int fb) {
        boolean ao = a.archive.equals(ARCHIVES.get(0));
        boolean bo = b.archive.equals(ARCHIVES.get(0));
        if (ao != bo) {
            return ao;
        }
        if (fa != fb) {
            return fa > fb;
        }
        return a.dir.toString().compareTo(b.dir.toString()) < 0;
    }

    /** Reads every entry on {@code threads} threads and hands each replay, or its failure, to {@code sink} in entry order. */
    public static void each(List<Entry> entries, int threads, Consumer<Result> sink) {
        try (ExecutorService pool = Executors.newFixedThreadPool(threads)) {
            int window = threads * 4;
            List<Future<Result>> pending = new ArrayList<>();
            int next = 0;
            while (next < entries.size() || !pending.isEmpty()) {
                while (next < entries.size() && pending.size() < window) {
                    Entry e = entries.get(next++);
                    pending.add(pool.submit(() -> {
                        try {
                            return new Result(e, Replay.read(e.dir), null);
                        } catch (IOException | RuntimeException ex) {
                            return new Result(e, null, ex);
                        }
                    }));
                }
                Future<Result> f = pending.removeFirst();
                try {
                    sink.accept(f.get());
                } catch (InterruptedException ex) {
                    Thread.currentThread().interrupt();
                    throw new IllegalStateException(ex);
                } catch (java.util.concurrent.ExecutionException ex) {
                    throw new IllegalStateException(ex.getCause());
                }
            }
        }
    }

    /** A replay read, or why it could not be. */
    public record Result(Entry entry, Replay replay, Exception error) {}

    static Path root(String arg) {
        Path root = Path.of(arg);
        if (!Files.isDirectory(root)) {
            throw new UncheckedIOException(new IOException("no archive root at " + root));
        }
        return root;
    }
}

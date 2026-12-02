package fastrsc.backbone.engine;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;

/**
 * The commit points of worlds as they write them: each save the pass takes and each auction house operation's rows are
 * a {@code T} line of the audit log, written out to the operating system before the store is asked (AuditLog.flush), so
 * a new flush of {@code T} lines is a commit about to be sent. Read as the files grow, every few milliseconds; from the
 * files' start, or from their ends as they stand when the reader starts.
 */
final class CommitPoints implements AutoCloseable {

    private final List<Path> dirs;
    private final Map<Path, Long> read = new HashMap<>();
    private final Map<Path, ByteArrayOutputStream> partial = new HashMap<>();
    private final Set<String> seen = new HashSet<>();
    private final List<Long> at = Collections.synchronizedList(new ArrayList<>());
    private volatile boolean done;
    private final Thread reader;

    CommitPoints(List<Path> dirs, boolean fromNow) throws IOException {
        this.dirs = dirs;
        if (fromNow) {
            for (Path f : files()) {
                read.put(f, Files.size(f));
            }
        }
        this.reader = Thread.ofPlatform().daemon().name("commit points").start(this::run);
    }

    private void run() {
        while (!done) {
            try {
                poll();
                Thread.sleep(3);
            } catch (IOException e) {
                // a file rotated or gone under the reader: read again next time
            } catch (InterruptedException e) {
                return;
            }
        }
    }

    private List<Path> files() throws IOException {
        List<Path> out = new ArrayList<>();
        for (Path dir : dirs) {
            if (Files.isDirectory(dir)) {
                try (Stream<Path> s = Files.list(dir)) {
                    out.addAll(s.filter(f -> f.toString().endsWith(".audit")).sorted().toList());
                }
            }
        }
        return out;
    }

    private void poll() throws IOException {
        for (Path f : files()) {
            long from = read.getOrDefault(f, 0L);
            try (RandomAccessFile r = new RandomAccessFile(f.toFile(), "r")) {
                long size = r.length();
                if (size <= from) {
                    continue;
                }
                byte[] b = new byte[(int) (size - from)];
                r.seek(from);
                r.readFully(b);
                read.put(f, size);
                ByteArrayOutputStream line = partial.computeIfAbsent(f, k -> new ByteArrayOutputStream());
                for (byte c : b) {
                    if (c != '\n') {
                        line.write(c);
                        continue;
                    }
                    String[] cols = line.toString(StandardCharsets.UTF_8).split("\t", 5);
                    line.reset();
                    if (cols.length == 5 && cols[0].equals("T") && seen.add(f.getParent() + "\t" + cols[1] + "\t" + cols[2] + "\t" + cols[3])) {
                        at.add(System.nanoTime());
                    }
                }
            }
        }
    }

    /** How many commit points have been seen. */
    int count() {
        return at.size();
    }

    @Override
    public void close() {
        done = true;
        try {
            reader.join();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }
}

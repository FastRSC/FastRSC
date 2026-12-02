package fastrsc.server;

import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;

/**
 * A world's own log file, {@code <logDir>/<server name>.log}: each line its instant, its level
 * ({@link fastrsc.server.ops.Journal}) and its text. Under systemd each line also goes to the journal at its priority.
 * Host and diagnostics only: nothing in it decides anything.
 *
 * <p>A thread of the log's own writes the file, so no caller, the game thread among them, waits on the disk. A line is
 * stamped and queued at its call, under the log's lock, and the writer writes the queue in that order, handing each batch
 * to the operating system as it goes: the file holds the lines in the calls' order, as one written at each call did. The
 * journal's copy is written at the call, so it keeps its place among the world's other lines on standard error.
 *
 * <p>While the disk holds the writes, the queue keeps lines up to {@link #HELD} characters and drops the ones past it,
 * counted; the first line kept after a drop is preceded by a line saying how many went. A stop writes every line queued,
 * waiting up to {@link #WAIT_MS} for a disk that holds them. A kill of the process loses the lines queued and not yet
 * written: in the normal run of things the writer takes each within moments of its call, and during a stall up to the
 * bound; a line written at its call reached the operating system before the call returned. Neither syncs the file.
 */
final class ServerLog implements AutoCloseable {

    /** The characters the queue keeps for a disk that holds the writes: about 45,000 lines of 93, the bench's average. */
    static final int HELD = 4 << 20;
    /** How long a stop, or a reader's {@link #drain}, waits for the writer. */
    static final long WAIT_MS = 10_000;
    /** The writer's last item, queued by {@link #close}. */
    private static final String END = new String("end");

    private final Path path;
    private final PrintStream out;
    private final String serverName;
    private final int held;
    private final LinkedBlockingQueue<String> queue = new LinkedBlockingQueue<>();
    private final Thread writer;
    // Under the log's lock: the characters queued and not yet written, the lines dropped since the last one kept, the lines
    // queued and the lines written, both ever, and whether the log is closed to more.
    private long queuedChars;
    private long dropped;
    private long queued;
    private long written;
    private boolean closed;

    ServerLog(Path logDir, String serverName) throws IOException {
        this(serverName, file(logDir, serverName));
    }

    private ServerLog(String serverName, Path path) throws IOException {
        this(path, Files.newOutputStream(path, java.nio.file.StandardOpenOption.CREATE, java.nio.file.StandardOpenOption.APPEND),
                serverName, HELD);
    }

    /** A log written to {@code sink}, which stands for the file at {@code path}, keeping up to {@code held} characters. */
    ServerLog(Path path, OutputStream sink, String serverName, int held) {
        this.serverName = serverName;
        this.path = path;
        this.held = held;
        this.out = new PrintStream(new java.io.BufferedOutputStream(sink, 1 << 16), false, java.nio.charset.StandardCharsets.UTF_8);
        this.writer = Thread.ofPlatform().daemon().name(serverName + " : server log").start(this::write);
    }

    private static Path file(Path logDir, String serverName) throws IOException {
        Files.createDirectories(logDir);
        return logDir.resolve(serverName.toLowerCase().trim().replace(' ', '_') + ".log");
    }

    Path path() {
        return path;
    }

    synchronized void line(String text) {
        hold(Instant.now() + " " + fastrsc.server.ops.Journal.level(text) + " " + text + System.lineSeparator());
        fastrsc.server.ops.Journal.line(serverName, text);
    }

    synchronized void trace(Throwable t) {
        java.io.StringWriter s = new java.io.StringWriter();
        t.printStackTrace(new java.io.PrintWriter(s));
        hold(s.toString());
    }

    private void hold(String text) {
        if (closed) {
            return;
        }
        String s = dropped == 0 ? text : dropNotice() + text;
        if (queuedChars + s.length() > held) {
            dropped++;
            return;
        }
        dropped = 0;
        queuedChars += s.length();
        queued++;
        queue.add(s);
    }

    private String dropNotice() {
        return Instant.now() + " " + fastrsc.server.ops.Journal.Level.WARN + " the server log dropped " + dropped
                + " lines while the disk held its writes" + System.lineSeparator();
    }

    private void write() {
        List<String> batch = new ArrayList<>();
        while (true) {
            try {
                batch.add(queue.take());
            } catch (InterruptedException e) {
                return;
            }
            queue.drainTo(batch);
            long chars = 0;
            int lines = 0;
            boolean end = false;
            for (String s : batch) {
                if (s == END) {
                    end = true;
                    break;
                }
                out.print(s);
                chars += s.length();
                lines++;
            }
            batch.clear();
            if (end) {
                synchronized (this) {
                    if (dropped > 0) {
                        out.print(dropNotice());
                    }
                }
            }
            out.flush();
            synchronized (this) {
                queuedChars -= chars;
                written += lines;
                notifyAll();
            }
            if (end) {
                return;
            }
        }
    }

    /**
     * Waits, up to {@link #WAIT_MS}, until every line logged so far is with the operating system, for a reader of the file.
     * Never the game thread's: it waits on the disk.
     */
    synchronized void drain() {
        long target = queued;
        long deadline = System.nanoTime() + WAIT_MS * 1_000_000;
        try {
            for (long left = WAIT_MS; written < target && writer.isAlive() && left > 0;
                    left = (deadline - System.nanoTime()) / 1_000_000) {
                wait(left);
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    /** Writes every line queued and closes the file; left open, to the process's end, by a writer the disk still holds. */
    @Override
    public void close() {
        synchronized (this) {
            if (closed) {
                return;
            }
            closed = true;
            queue.add(END);
        }
        try {
            writer.join(WAIT_MS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        if (!writer.isAlive()) {
            out.close();
        }
    }
}

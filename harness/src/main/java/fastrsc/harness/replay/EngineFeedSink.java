package fastrsc.harness.replay;

import java.io.IOException;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.zip.GZIPOutputStream;

/**
 * The hosted engine's feed of a replay, with what the server showed each player, written beside the run for the engine's
 * checks (bot-lang-rs/engine, {@code fastrsc-hosted check-feed}): with {@value #PROPERTY} naming a folder, each recording's
 * ticks go to {@code <folder>/<its folder>-<recording>.feed.gz}, as the target's {@code engineFeedRead} gives them. The target keeps
 * them only once asked ({@code engineFeedDump}); its game is the same either way.
 */
final class EngineFeedSink implements AutoCloseable {

    static final String PROPERTY = "fastrsc.replay.engineFeed";

    private final TargetServer target;
    private final OutputStream out;

    private EngineFeedSink(TargetServer target, OutputStream out) {
        this.target = target;
        this.out = out;
    }

    /** The sink of {@code recording}'s replay into {@code target}, just booted; null without {@value #PROPERTY}. */
    static EngineFeedSink open(Path recording, TargetServer target) throws IOException {
        String dir = System.getProperty(PROPERTY);
        if (dir == null) {
            return null;
        }
        Path folder = Path.of(dir);
        Files.createDirectories(folder);
        Path parent = recording.toAbsolutePath().getParent();
        String name = (parent == null ? "" : parent.getFileName() + "-") + recording.getFileName();
        OutputStream out = new GZIPOutputStream(Files.newOutputStream(folder.resolve(name + ".feed.gz")), 1 << 16);
        target.engineFeedDump();
        return new EngineFeedSink(target, out);
    }

    /** A tick ran: what the target kept of it. */
    void tick() {
        try {
            out.write(target.engineFeedRead());
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    @Override
    public void close() throws IOException {
        out.close();
    }
}

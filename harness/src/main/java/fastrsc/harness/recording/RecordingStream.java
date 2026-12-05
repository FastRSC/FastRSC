package fastrsc.harness.recording;

import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecReader;
import java.io.IOException;
import java.nio.file.Path;
import java.util.Iterator;

/**
 * A recording read one tick at a time into a {@link Recording} with a window: memory holds one chunk
 * of the file and the window's ticks. The writer puts every record due before tick k ahead of
 * TICK_END(k) (§10.3), so once {@link #next} has returned k the recording holds all that tick k needs.
 */
public final class RecordingStream implements AutoCloseable {

    private final RrecReader reader;
    private final Iterator<Rec> records;
    private final Recording recording;
    private boolean done;

    private RecordingStream(RrecReader reader, int window) {
        this.reader = reader;
        this.records = reader.records().iterator();
        this.recording = new Recording(reader.path(), reader.header(), window);
        recording.footer(reader.hasFooter(), reader.partialTail());
    }

    public static RecordingStream open(Path path, int window) throws IOException {
        RrecReader r = RrecReader.open(path);
        try {
            return new RecordingStream(r, window);
        } catch (RuntimeException e) {
            r.close();
            throw e;
        }
    }

    /** What has been read so far. */
    public Recording recording() {
        return recording;
    }

    /**
     * Reads through the next TICK_END and returns its tick. At the end of the file, with everything
     * after the last TICK_END read, returns {@link Rec#NO_TICK}, and does so from then on.
     */
    public long next() {
        while (!done && records.hasNext()) {
            Rec r = records.next();
            recording.accept(r);
            if (r instanceof Rec.TickEnd t) {
                return t.tick();
            }
        }
        done = true;
        return Rec.NO_TICK;
    }

    /** Reads to the end of the file. */
    public void readAll() {
        boolean more = true;
        while (more) {
            more = next() != Rec.NO_TICK;
        }
    }

    @Override
    public void close() throws IOException {
        reader.close();
    }
}

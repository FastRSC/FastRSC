package fastrsc.harness.compare;

import fastrsc.harness.compare.Normaliser.Part;
import java.util.List;

/** One failed check of one tick (record/replay design §5), in check order: control, bytes, digest. */
public sealed interface Finding {

    enum Check {
        CONTROL,
        BYTES,
        DIGEST
    }

    Check check();

    /** One line for the summary. */
    String summary();

    /** {@code tickOnce} returned false, or a side has no TICK_END for the tick. */
    record TickNotRun(long tick, String detail) implements Finding {
        public Check check() {
            return Check.CONTROL;
        }

        public String summary() {
            return "tick " + tick + " did not run: " + detail;
        }
    }

    /**
     * What one world of a deployment posted on the bus in a tick differs (§10.11): each side's messages as
     * {@code kind→to} in order, then the first differing message's index.
     */
    record Bus(long tick, String expected, String actual, int firstDiffering) implements Finding {
        public Check check() {
            return Check.CONTROL;
        }

        public String summary() {
            return "bus at tick " + tick + ": message " + firstDiffering + " differs; expected " + expected + ", actual " + actual;
        }
    }

    /** A connection-level event differs: accept order, close, join, login response. */
    record ConnEvent(int conn, String what, String expected, String actual) implements Finding {
        public Check check() {
            return Check.CONTROL;
        }

        public String summary() {
            return "conn #" + conn + " " + what + ": expected " + expected + ", actual " + actual;
        }
    }

    /**
     * The first differing byte of one connection's segment.
     *
     * @param streamOffset on the expected side
     * @param frameIndex 1-based, among the frames that start in {@code part}; 0 when outside any
     * @param frameOffset the byte's offset within the expected frame
     * @param expectedFrame label of the frame holding the byte on the expected side
     */
    record Bytes(
            int conn,
            long tick,
            Part part,
            int frameIndex,
            int frameCount,
            int opcode,
            String expectedFrame,
            String actualFrame,
            int frameOffset,
            long segmentOffset,
            long streamOffset,
            long expectedLength,
            long actualLength,
            String expectedHex,
            String actualHex)
            implements Finding {
        public Check check() {
            return Check.BYTES;
        }

        public String summary() {
            String where = frameIndex > 0
                    ? "frame " + frameIndex + "/" + frameCount + " (" + expectedFrame + "), byte " + frameOffset
                    : expectedFrame;
            return "conn #" + conn + " bytes differ, " + part.name().toLowerCase().replace('_', '-') + ", " + where
                    + " (segment offset " + segmentOffset + ", stream offset " + streamOffset + ")";
        }
    }

    /** A segment holds a bundle (79) whose last frame is not the empty 248. */
    record Bundle(int conn, long tick, String lastFrame) implements Finding {
        public Check check() {
            return Check.BYTES;
        }

        public String summary() {
            return "conn #" + conn + " bundle not ended by 248: last frame " + lastFrame;
        }
    }

    /**
     * A relabelled connection (docs/hosted-engine.md §4, the relabel replay) parts from what its recording says: its seat's
     * records against the custom client's reading of the recorded bytes, its login, its close, or a packet its seat could
     * not send.
     *
     * @param what the fact or event, as far as the field that differs
     */
    record Relabel(int conn, long tick, String player, String what, String expected, String actual) implements Finding {
        public Check check() {
            return Check.BYTES;
        }

        public String summary() {
            return "conn #" + conn + " (" + player + ", relabelled) at tick " + tick + ": " + what + ": expected " + expected
                    + ", actual " + actual;
        }
    }

    /** A saved character's digest differs, as the files closed; null categories when one side lacks it. */
    record Saved(String username, List<String> categories, boolean expectedHas, boolean actualHas) implements Finding {
        public Check check() {
            return Check.DIGEST;
        }

        public String summary() {
            if (!expectedHas || !actualHas) {
                return "saved character " + username + " only on the " + (expectedHas ? "expected" : "actual") + " side";
            }
            return "saved character " + username + " differs: " + String.join(", ", categories);
        }
    }

    /** What differs in the RNG part of the tick's span, in stream order. */
    sealed interface RngDiff {

        String purpose();

        String text();

        /**
         * A stream whose counter differs, where both sides kept the rows.
         *
         * @param expected null when that side did not draw it in the span
         */
        record Row(String purpose, long owner, Long expected, Long actual) implements RngDiff {

            public String text() {
                return purpose + "/" + owner + " " + (expected == null ? "-" : expected) + " / " + (actual == null ? "-" : actual);
            }
        }

        /**
         * A purpose whose draws differ, where a side kept only its summary (format 3's TICK_END): each side's count of
         * its streams drawn in the span, 0 when that side drew none. The streams themselves take a replay that keeps
         * the rows on both sides.
         */
        record Group(String purpose, int expectedStreams, int actualStreams) implements RngDiff {

            public String text() {
                return purpose + " " + expectedStreams + " / " + actualStreams + " streams"
                        + (expectedStreams == actualStreams ? ", their rows differ" : "");
            }
        }
    }

    /**
     * The digests after the tick differ.
     *
     * @param categories labels of the categories whose hashes differ
     * @param rng the streams whose counters differ, or the purposes whose draws differ where a side kept only
     *     summaries, in stream order, at most {@link #RNG_LISTED}
     * @param rngDiffering how many streams, or purposes, differ in all
     * @param notYetVisible the bytes of this tick agree: no player has seen the difference yet
     */
    record Digest(
            long tick,
            boolean tickLabel,
            long expectedNowMs,
            long actualNowMs,
            int expectedMask,
            int actualMask,
            List<String> categories,
            List<RngDiff> rng,
            int rngDiffering,
            boolean notYetVisible)
            implements Finding {

        public static final int RNG_LISTED = 20;

        public Check check() {
            return Check.DIGEST;
        }

        public String summary() {
            StringBuilder s = new StringBuilder(tick == Long.MIN_VALUE ? "INIT digest differs" : "digest differs");
            if (tickLabel) {
                s.append(", tick label");
            }
            if (expectedNowMs != actualNowMs) {
                s.append(", nowMs ").append(expectedNowMs).append(" / ").append(actualNowMs);
            }
            if (!categories.isEmpty()) {
                s.append(": ").append(String.join(", ", categories));
            }
            if (!rng.isEmpty()) {
                s.append(", rng ").append(rng.getFirst().text());
                if (rngDiffering > 1) {
                    s.append(" (first of ").append(rngDiffering)
                            .append(rng.getFirst() instanceof RngDiff.Group ? " purposes)" : " streams)");
                }
            }
            if (notYetVisible) {
                s.append(" (not yet visible)");
            }
            return s.toString();
        }
    }
}

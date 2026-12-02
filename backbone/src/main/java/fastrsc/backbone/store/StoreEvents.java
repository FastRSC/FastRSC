package fastrsc.backbone.store;

import jdk.jfr.Category;
import jdk.jfr.Description;
import jdk.jfr.Label;
import jdk.jfr.Name;
import jdk.jfr.StackTrace;
import jdk.jfr.Timespan;

/**
 * The store's calls for a flight recording: each begins when the call is made and ends when its future completes,
 * so its duration is what the caller waited, its lane's queue included. Nothing in the store reads them.
 */
final class StoreEvents {

    private StoreEvents() {}

    /** One write of a held character: a save, a final save, or the maximum, login stamp or cache alone. */
    @Name("fastrsc.StoreWrite")
    @Label("Store write")
    @Category("fastrsc")
    @StackTrace(false)
    static final class Write extends jdk.jfr.Event {
        @Label("Kind")
        String kind;

        @Label("Batch")
        @Description("The writes committed in its transaction")
        int batch;

        @Label("Queued")
        @Description("From the call to its transaction's start")
        @Timespan(Timespan.NANOSECONDS)
        long queued;

        @Label("Lost")
        @Description("Refused: this world no longer holds the session")
        boolean lost;

        @Label("Failed")
        boolean failed;
    }

    /** One transaction of writes: how many it committed, for how many characters. */
    @Name("fastrsc.StoreBatch")
    @Label("Store batch")
    @Category("fastrsc")
    @StackTrace(false)
    static final class Batch extends jdk.jfr.Event {
        @Label("Writes")
        int writes;

        @Label("Characters")
        int characters;

        @Label("Lost")
        int lost;
    }

    /** Any other call: a load, a login's read, a claim, a release, a registration, the security rows. */
    @Name("fastrsc.StoreCall")
    @Label("Store call")
    @Category("fastrsc")
    @StackTrace(false)
    static final class Call extends jdk.jfr.Event {
        @Label("Kind")
        String kind;

        @Label("Queued")
        @Description("From the call to its start on its lane")
        @Timespan(Timespan.NANOSECONDS)
        long queued;
    }
}

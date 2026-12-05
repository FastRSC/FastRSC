package fastrsc.harness.cli;

import fastrsc.harness.compare.OfflineDiff;
import fastrsc.harness.recording.Meta;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;

/** {@code rrec diff}: two recordings of the same inputs, compared tick by tick with no server. */
final class DiffCommand {

    private DiffCommand() {}

    static int run(List<String> argv, PrintStream out) throws IOException {
        Args args = new Args(argv, Set.of("json"), Set.of());
        if (args.positionals().size() != 2) {
            throw new Args.UsageException("diff takes two files: expected, then actual");
        }
        OfflineDiff.Result r = OfflineDiff.run(Path.of(args.positionals().get(0)), Path.of(args.positionals().get(1)), List.of());
        if (r.same()) {
            out.println("same: " + r.ticksCompared() + " ticks, SAVED " + (r.savedCompared() ? "compared" : "not compared"));
            return 0;
        }
        out.print(r.report().text());
        Path json = args.path("json");
        if (json != null) {
            Files.writeString(json, Meta.JSON.writerWithDefaultPrettyPrinter().writeValueAsString(r.report().json()));
        }
        return 1;
    }
}

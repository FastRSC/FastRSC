package fastrsc.server.ops;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/**
 * The crash reports of a world ({@link CrashReports}), from the command line:
 * {@code java -cp <server jar> fastrsc.server.ops.CrashTool list <crash_dir>} lists them oldest first, with their size and
 * what failed; {@code show <report>} prints one, or {@code show <crash_dir> last} the newest.
 */
public final class CrashTool {

    private CrashTool() {}

    public static void main(String[] args) throws IOException {
        System.exit(run(args, System.out));
    }

    static int run(String[] args, PrintStream out) throws IOException {
        if (args.length >= 2 && args[0].equals("list")) {
            List<CrashReports.Bundle> all = CrashReports.list(Path.of(args[1]));
            for (CrashReports.Bundle b : all) {
                out.printf("%s  %,d B  %s%n", b.path().getFileName(), b.bytes(), why(b.path()));
            }
            out.println(all.size() + " reports");
            return 0;
        }
        if (args.length >= 2 && args[0].equals("show")) {
            Path p = Path.of(args[1]);
            if (args.length == 3 && args[2].equals("last")) {
                List<CrashReports.Bundle> all = CrashReports.list(p);
                if (all.isEmpty()) {
                    out.println("no reports in " + p);
                    return 1;
                }
                p = all.getLast().path();
            }
            if (!Files.isRegularFile(p.resolve("crash.txt"))) {
                out.println("not a crash report: " + p);
                return 1;
            }
            for (String f : List.of("crash.txt", "state.txt", "inbound.txt")) {
                out.println("==== " + p.resolve(f));
                if (Files.isRegularFile(p.resolve(f))) {
                    out.print(Files.readString(p.resolve(f)));
                }
            }
            return 0;
        }
        out.println("usage: CrashTool list <crash_dir> | show <report> | show <crash_dir> last");
        return 2;
    }

    private static String why(Path report) throws IOException {
        Path crash = report.resolve("crash.txt");
        if (!Files.isRegularFile(crash)) {
            return "";
        }
        for (String line : Files.readAllLines(crash)) {
            if (line.startsWith("why: ")) {
                return line.substring(5);
            }
        }
        return "";
    }
}

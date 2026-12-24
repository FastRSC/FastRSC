package fastrsc.harness.cli;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Stream;

/** {@code rrec}: inspect, replay, compare and recompress {@code .rrec} recordings. */
public final class Rrec {

    static final String USAGE = """
            usage: rrec <command> [options]

              info <files…>                     what a recording holds
              dump [--from K] [--to K] [--type T,…] [--conn N] [--full] [--frames] <file>
                                                its records, one per line
              verify --target <jar | process:<executable> [--target-arg A…]> [--data-root <dir>…] <files or dirs…>
                     [--jobs N] [--out DIR] [--log-dir DIR] [--reference <jar>] [--shuffle SEED]
                     [--tick-timeout MS] [--read-timeout MS] [--no-data-check] [--no-dump] [--fresh-loaders]
                     [--live-view] [--relabel <names>|every-other|fraction=P [--relabel-seed S]
                     [--relabel-allow <kind>=<reason>…] [--relabel-interests <names>|none]]
                                                replay each into a fresh server of <jar>, compare tick by tick;
                                                each takes the data root its META names, or a --data-root of
                                                the same digest; --live-view runs fastrsc's view without the
                                                test capability's self-checks, as a live world does;
                                                process:<executable> is a server in a process of its own, asked
                                                over its standard streams (rrec-host <jar> is a jar's)
                                                --relabel plays the chosen custom-client players as hosted
                                                seats (docs/hosted-engine.md §4); kinds: opN, login-version,
                                                login-uid, login-limits, login-reconnect; the seats' bots
                                                care about --relabel-interests (§8: players, npcs, ground,
                                                chat, fx, social, requests, feeds), every one unless named
              verify-deployment --target <deployment jar> --data-root <dir> [--out DIR] [--log-dir DIR]
                     [--database <jdbc url> [--database-user U]] [--no-data-check] <manifest or its dir>
                                                replay a deployment's worlds together in lockstep on an empty
                                                database (an embedded Postgres without --database): bytes,
                                                digests, bus, saved characters and rows
              diff <expected.rrec> <actual.rrec> compare two recordings offline
              recompress [--level 19] [--out DIR] [--rng-groups] <files or dirs…>
                                                rewrite with every chunk in zstd (in place without --out); a
                                                directory keeps its layout, its index.jsonl the new sha256;
                                                --rng-groups writes format 3, each TICK_END's RNG rows
                                                summarised per purpose
              probe --target <jar> [--data-root <dir> [--conf uranium.conf] [--ticks N]]
                                                which contract calls a jar has; boot it and tick when it can
            """;

    private Rrec() {}

    public static void main(String[] argv) {
        System.exit(run(Arrays.asList(argv), System.out, System.err));
    }

    static int run(List<String> argv, PrintStream out, PrintStream err) {
        if (argv.isEmpty() || argv.getFirst().equals("--help") || argv.getFirst().equals("help")) {
            out.print(USAGE);
            return argv.isEmpty() ? 2 : 0;
        }
        List<String> rest = argv.subList(1, argv.size());
        try {
            return switch (argv.getFirst()) {
                case "info" -> InfoCommand.run(rest, out);
                case "dump" -> DumpCommand.run(rest, out);
                case "verify" -> VerifyCommand.run(rest, out, err);
                case "verify-deployment" -> VerifyDeploymentCommand.run(rest, out);
                case "diff" -> DiffCommand.run(rest, out);
                case "recompress" -> RecompressCommand.run(rest, out);
                case "probe" -> ProbeCommand.run(rest, out);
                default -> throw new Args.UsageException("unknown command " + argv.getFirst());
            };
        } catch (Args.UsageException e) {
            err.println("rrec: " + e.getMessage());
            err.print(USAGE);
            return 2;
        } catch (IOException e) {
            err.println("rrec: " + e);
            return 1;
        }
    }

    /** The recordings named: files as given, directories searched for {@code .rrec} and {@code .rrec.zst}. */
    static List<Path> recordings(List<String> names) throws IOException {
        List<Path> out = new ArrayList<>();
        for (String n : names) {
            Path p = Path.of(n);
            if (Files.isDirectory(p)) {
                try (Stream<Path> walk = Files.walk(p)) {
                    walk.filter(Files::isRegularFile)
                            .filter(f -> f.getFileName().toString().endsWith(".rrec") || f.getFileName().toString().endsWith(".rrec.zst"))
                            .sorted()
                            .forEach(out::add);
                }
            } else {
                out.add(p);
            }
        }
        if (out.isEmpty()) {
            throw new Args.UsageException("no recordings named");
        }
        return out;
    }
}

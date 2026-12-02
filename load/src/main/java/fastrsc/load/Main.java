package fastrsc.load;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;

/**
 * {@code bench --jar <deployment jar> --data-root <dir> --out <dir> [--realms authentic=uranium.conf:1,cabbage=rsccoleslaw.conf:5]
 * [--players 2000] [--rate 4] [--crowding 1.0] [--mix fight=22,mine=11,…] [--settle 60] [--window 120] [--windows 1]
 * [--server-cpus 6-9] [--server-heap 5g] [--server-jvm "<flags>"] [--pg-shared-buffers 1GB] [--memory-limit bytes]
 * [--guests <name>,… [--guest-at x,y]] [--hold-file <file> [--still-file <file>]] [--reference-jar <jar>] [--rsa <dir>]},
 * then its report. The worlds boot on a data root the bench assembles from the corpora's embedded jar
 * ({@code --reference-jar}, else {@code fastrsc-corpus/jars/}'s) with the login pair in {@code --rsa} (else a fresh one),
 * {@code --data-root}'s other files linked beside it; {@code report <out dir>} alone; or {@code atlas <data root> <conf>}, the sites a realm's players use.
 */
public final class Main {

    private Main() {}

    public static void main(String[] args) throws Exception {
        if (args.length == 0) {
            System.err.println("usage: bench --jar <deployment jar> --data-root <dir> --out <dir> [options] | report <dir> | atlas <root> <conf>");
            System.exit(2);
        }
        Map<String, String> opts = new HashMap<>();
        java.util.List<String> positional = new java.util.ArrayList<>();
        for (int i = 1; i < args.length; i++) {
            if (args[i].startsWith("--") && i + 1 < args.length) {
                opts.put(args[i].substring(2), args[++i]);
            } else if (args[i].startsWith("--")) {
                opts.put(args[i].substring(2), "true");
            } else {
                positional.add(args[i]);
            }
        }
        switch (args[0]) {
            case "bench" -> {
                new Bench(opts).run();
                report(Path.of(opts.get("out")));
            }
            case "report" -> report(Path.of(positional.getFirst()));
            case "atlas" -> atlas(Path.of(positional.get(0)), positional.get(1));
            case "persist" -> PersistBench.main(opts, positional.isEmpty() ? null : positional.getFirst());
            default -> throw new IllegalArgumentException(args[0]);
        }
    }

    private static void report(Path dir) throws Exception {
        String r = Report.run(dir.toAbsolutePath());
        Files.writeString(dir.resolve("report.md"), r);
        System.out.println(r);
    }

    private static void atlas(Path root, String conf) throws Exception {
        var config = fastrsc.world.config.ConfigParser.parse(fastrsc.world.config.ConfSettings.empty().read(root.resolve("connections.conf"))
                .read(root.resolve(conf)), root, conf);
        long t0 = System.nanoTime();
        Atlas a = new Atlas(fastrsc.world.WorldImage.build(root, config));
        System.out.println("built in " + (System.nanoTime() - t0) / 1_000_000 + " ms");
        System.out.print(a.summary());
        for (var e : a.sites.entrySet()) {
            System.out.println(e.getKey() + ":");
            for (int i = 0; i < Math.min(12, e.getValue().size()); i++) {
                Atlas.Site s = e.getValue().get(i);
                System.out.println("  " + s.name() + " start " + Grid.x(s.start()) + "," + Grid.y(s.start()) + " targets " + s.targets().size()
                        + " ids " + s.targets().stream().map(Atlas.Target::id).distinct().limit(6).toList() + " bank "
                        + (s.bankTile() < 0 ? "-" : Grid.x(s.bankTile()) + "," + Grid.y(s.bankTile()) + " in " + s.rank() + "/" + (s.toBank() == null ? 0 : s.toBank().length) + " wp"));
            }
        }
    }
}

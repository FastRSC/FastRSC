package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * The protocol differences of authentic-replays.md §5.2 (P1 to P8), each with its count over the
 * archives and example packets, for the report on upstream. Player chat and names are never read
 * into the report: a server message is reported by its colour string only, a friend update by its
 * status and world name.
 *
 * <p>Usage: {@code Protocol <archive root> <out dir>}; writes {@code protocol.tsv} (one row per
 * finding) and {@code protocol.md} (the distributions behind them).
 */
public final class Protocol {

    private final Map<String, Proof> findings = new LinkedHashMap<>();
    private final Map<String, Map<String, Integer>> distributions = new LinkedHashMap<>();
    private final Map<String, Long> totals = new TreeMap<>();
    private final List<String> timerSeries = new ArrayList<>();
    private int replays;

    private Protocol() {}

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path out = Path.of(args[1]);
        Protocol p = new Protocol();
        for (String key : List.of("P1 scenery sector clear (255, dx, dy)", "P1 scenery removal (id 60000)", "P1 boundary sector clear (255, dx, dy)",
            "P1 boundary removal (id 60000)", "P2 bubble packet with two or more entries", "P3 player update out of upstream's type order",
            "P4 appearance entries with differing appearance ids", "P5 npc update with damage before chat",
            "P6 message with its colour in the colour field (info bit 2)", "P6 message with a leading colour code inline and info 0",
            "P7 system-update timer step of 10 in 10 ticks", "P7 system-update timer step other than 10",
            "P8 friend status 4 (online, another world)", "P8 friend status 5 (online elsewhere, renamed)",
            "P8 friend status 6 (online, this world)", "P8 friend status 7 (this world, renamed)", "P8 friend status 0 or 1 (offline)")) {
            p.findings.put(key, new Proof());
        }
        Archive.each(Archive.unique(Archive.entries(root)), 4, res -> {
            if (res.replay() != null) {
                p.replays++;
                p.add(res.entry(), res.replay());
            }
        });
        Files.createDirectories(out);
        try (PrintStream tsv = new PrintStream(Files.newOutputStream(out.resolve("protocol.tsv")), false, "UTF-8");
             PrintStream md = new PrintStream(Files.newOutputStream(out.resolve("protocol.md")), false, "UTF-8")) {
            p.report(tsv, md);
        }
    }

    private void found(String key, Archive.Entry e, int index, Packet p) {
        findings.get(key).add(e, index, p);
    }

    private void dist(String key, String value) {
        distributions.computeIfAbsent(key, k -> new TreeMap<>()).merge(value, 1, Integer::sum);
    }

    private void total(String key) {
        totals.merge(key, 1L, Long::sum);
    }

    private void add(Archive.Entry e, Replay r) {
        int lastTimer = -1;
        int lastTimerFrame = 0;
        int lastSession = -1;
        StringBuilder series = new StringBuilder();
        for (int i = 0; i < r.server.size(); i++) {
            Packet p = r.server.get(i);
            if (p.connect()) {
                continue;
            }
            Payload d = p.read();
            try {
                switch (p.opcode()) {
                    case 48, 91 -> {
                        String what = p.opcode() == 48 ? "scenery" : "boundary";
                        int entry = p.opcode() == 48 ? 4 : 5;
                        total(what + " packets");
                        boolean clear = false;
                        boolean removal = false;
                        while (!d.done()) {
                            if (d.peek() == 255) {
                                d.skip(3);
                                clear = true;
                            } else {
                                int id = d.u16();
                                d.skip(entry - 2);
                                removal |= id == 60000;
                            }
                        }
                        if (clear) {
                            found("P1 " + what + " sector clear (255, dx, dy)", e, i, p);
                        }
                        if (removal) {
                            found("P1 " + what + " removal (id 60000)", e, i, p);
                        }
                    }
                    case 36 -> {
                        total("bubble packets");
                        if (p.payload().length > 3) {
                            found("P2 bubble packet with two or more entries", e, i, p);
                            dist("P2 entries per bubble packet", Integer.toString(p.payload().length / 3));
                        }
                    }
                    case 234 -> players(e, i, p, d);
                    case 104 -> {
                        total("npc update packets");
                        int n = d.u16();
                        int last = 0;
                        boolean sorted = true;
                        for (int k = 0; k < n; k++) {
                            d.u16();
                            int type = d.u8();
                            sorted &= type >= last;
                            last = type;
                            if (type == 1) {
                                d.u16();
                                d.rscString();
                            } else {
                                d.skip(3);
                            }
                        }
                        if (!sorted) {
                            found("P5 npc update with damage before chat", e, i, p);
                        }
                    }
                    case 131 -> {
                        total("server messages");
                        d.u8();
                        int info = d.u8();
                        String text = d.quoted();
                        if ((info & 1) != 0) {
                            continue;
                        }
                        if ((info & 2) != 0) {
                            String colour = d.quoted();
                            found("P6 message with its colour in the colour field (info bit 2)", e, i, p);
                            dist("P6 colour strings in the colour field", colour);
                        } else if (text.matches("^@[a-z0-9]{3}@.*")) {
                            found("P6 message with a leading colour code inline and info 0", e, i, p);
                            dist("P6 leading inline colour codes", text.substring(0, 5));
                        }
                    }
                    case 52 -> {
                        int v = d.u16();
                        if (lastTimer >= 0 && p.session() == lastSession && v < lastTimer) {
                            int ticks = Math.round((p.frame() - lastTimerFrame) / 32f);
                            int step = lastTimer - v;
                            dist("P7 timer steps (fall / ticks between packets)", step + " / " + ticks);
                            found(step == 10 && ticks == 10 ? "P7 system-update timer step of 10 in 10 ticks"
                                : "P7 system-update timer step other than 10", e, i, p);
                        }
                        if (series.length() < 120) {
                            series.append(series.isEmpty() ? "" : ", ").append(v);
                        }
                        lastTimer = v;
                        lastTimerFrame = p.frame();
                        lastSession = p.session();
                    }
                    case 149 -> {
                        d.quoted();
                        d.quoted();
                        int status = d.u8();
                        String world = d.done() ? "" : d.quoted();
                        String key = switch (status) {
                            case 4 -> "P8 friend status 4 (online, another world)";
                            case 5 -> "P8 friend status 5 (online elsewhere, renamed)";
                            case 6 -> "P8 friend status 6 (online, this world)";
                            case 7 -> "P8 friend status 7 (this world, renamed)";
                            default -> "P8 friend status 0 or 1 (offline)";
                        };
                        found(key, e, i, p);
                        dist("P8 friend status / world name", status + " / \"" + world.replaceAll("\\d+", "N") + "\"");
                    }
                    default -> { }
                }
            } catch (Payload.Overrun | Layouts.Invalid ex) {
                total("probe failures on opcode " + p.opcode());
            }
        }
        if (!series.isEmpty() && timerSeries.size() < 12) {
            timerSeries.add(e.id() + ": " + series);
        }
    }

    private void players(Archive.Entry e, int index, Packet p, Payload d) {
        total("player update packets");
        int n = d.u16();
        int last = -1;
        boolean upstreamOrder = true;
        List<Integer> ids = new ArrayList<>();
        for (int k = 0; k < n; k++) {
            d.u16();
            int type = d.u8();
            int rank = switch (type) {
                case 0 -> 0;
                case 1, 6 -> 1;
                case 2 -> 2;
                case 3, 4 -> 3;
                default -> 4;
            };
            upstreamOrder &= rank >= last;
            last = rank;
            switch (type) {
                case 0 -> d.skip(2);
                case 1 -> {
                    d.u8();
                    d.rscString();
                }
                case 2 -> d.skip(3);
                case 3, 4 -> d.skip(4);
                case 5 -> {
                    ids.add(d.u16());
                    d.quoted();
                    d.quoted();
                    d.skip(d.u8());
                    d.skip(6);
                }
                case 6 -> d.rscString();
                default -> throw new Layouts.Invalid("type " + type);
            }
        }
        if (!upstreamOrder) {
            found("P3 player update out of upstream's type order", e, index, p);
        }
        if (ids.size() > 1) {
            total("player update packets with two or more appearance entries");
            if (ids.stream().distinct().count() > 1) {
                found("P4 appearance entries with differing appearance ids", e, index, p);
            }
        }
    }

    private void report(PrintStream tsv, PrintStream md) {
        tsv.println("finding\tpackets\trecordings\texamples");
        findings.forEach((k, v) -> tsv.printf("%s\t%d\t%d\t%s%n", k, v.count, v.recordings.size(), v.cites()));
        md.printf("# Protocol differences: counts and distributions%n%n%d recordings.%n%n| Total | Packets |%n|---|---|%n", replays);
        totals.forEach((k, v) -> md.printf("| %s | %d |%n", k, v));
        md.println();
        distributions.forEach((k, m) -> {
            md.printf("## %s%n%n", k);
            m.entrySet().stream().sorted((a, b) -> b.getValue() - a.getValue()).limit(40)
                .forEach(x -> md.printf("- `%s`: %d%n", x.getKey(), x.getValue()));
            md.println();
        });
        md.printf("## P7 timer series (first values of each recording that shows one)%n%n");
        timerSeries.forEach(s -> md.printf("- %s%n", s));
    }
}

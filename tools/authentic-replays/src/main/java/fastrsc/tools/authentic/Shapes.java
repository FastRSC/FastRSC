package fastrsc.tools.authentic;

import java.io.IOException;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * The protocol oracle: every packet of every replay checked against upstream's 235 layout
 * ({@link Layouts}), with the authentic shapes upstream does not produce counted separately.
 *
 * <p>Usage: {@code Shapes <archive root> <out dir> [<upstream checkout>] [<replay limit>]}. Writes
 * {@code shapes.md}. Examples are hex only for opcodes that carry no chat or names.
 */
public final class Shapes {

    /** Opcodes whose payload can hold player chat or player names: never printed as hex. */
    private static final Set<Integer> PRIVATE_SERVER = Set.of(234, 120, 87, 131, 149, 109, 237, 20, 172);
    private static final Set<Integer> PRIVATE_CLIENT = Set.of(216, 218, 195, 167, 132, 241, 206, 38, 45, 0);

    private static final class Tally {
        final EnumMap<Layouts.Fit, Integer> fits = new EnumMap<>(Layouts.Fit.class);
        final TreeMap<Integer, Integer> lengths = new TreeMap<>();
        final Map<String, Integer> reasons = new TreeMap<>();
        final List<String> examples = new ArrayList<>();
        int rejected;
        final TreeMap<Integer, Integer> rejectedLengths = new TreeMap<>();
        int count;
    }

    private final Map<Integer, Tally> server = new TreeMap<>();
    private final Map<Integer, Tally> client = new TreeMap<>();
    private final Map<String, Long> facts = new LinkedHashMap<>();
    private final Map<String, Map<String, Integer>> distributions = new LinkedHashMap<>();
    private int replays;
    private int failed;
    private int copies;

    private Shapes() {}

    public static void main(String[] args) throws IOException {
        Path root = Archive.root(args[0]);
        Path out = Path.of(args[1]);
        Path upstream = Path.of(Dirs.of(args.length > 2 ? args[2] : null, "OPENRSC_UPSTREAM", "upstream's checkout as the third argument"));
        int limit = args.length > 3 ? Integer.parseInt(args[3]) : Integer.MAX_VALUE;
        Defs defs = Defs.read(upstream);
        Layouts.stackable(defs::isStackable);
        List<Archive.Entry> all = Archive.entries(root);
        List<Archive.Entry> entries = Archive.unique(all);
        if (entries.size() > limit) {
            entries = entries.subList(0, limit);
        }
        Shapes s = new Shapes();
        s.copies = all.size() - entries.size();
        Archive.each(entries, 4, res -> {
            if (res.replay() == null) {
                s.failed++;
                return;
            }
            s.replays++;
            s.add(res.replay());
        });
        Files.createDirectories(out);
        try (PrintStream p = new PrintStream(Files.newOutputStream(out.resolve("shapes.md")), false, "UTF-8")) {
            s.report(p);
        }
    }

    private void fact(String key, long n) {
        facts.merge(key, n, Long::sum);
    }

    private void dist(String key, String value) {
        distributions.computeIfAbsent(key, k -> new TreeMap<>()).merge(value, 1, Integer::sum);
    }

    private void add(Replay r) {
        HexFormat hex = HexFormat.of();
        for (Packet p : r.server) {
            if (p.connect()) {
                dist("login response", Integer.toString(p.payload()[0] & 0xFF));
                continue;
            }
            Tally t = server.computeIfAbsent(p.opcode(), k -> new Tally());
            tally(t, p, PRIVATE_SERVER.contains(p.opcode()), hex);
            probeServer(p);
        }
        int misfits = 0;
        for (Packet p : r.client) {
            if (!p.connect() && !p.scrubbed() && Layouts.check(p).fit() != Layouts.Fit.EXACT) {
                misfits++;
            }
        }
        fact("client streams", 1);
        if (misfits > 0) {
            fact("client streams left out: a packet fits no layout after the reader's repairs", 1);
            fact("... their packets that fit no layout", misfits);
            return;
        }
        if (r.out.scrubbed() + r.out.gaps() + r.out.resyncs() > 0) {
            fact("client streams the recorder damaged", 1);
        }
        fact("client packets whose opcode the recorder zeroed", r.out.scrubbed());
        fact("client runs the recorder zeroed past framing", r.out.gaps());
        fact("client resyncs after zeroed runs or unrecorded packets", r.out.resyncs());
        for (Packet p : r.client) {
            if (p.connect() || p.scrubbed()) {
                continue;
            }
            Tally t = client.computeIfAbsent(p.opcode(), k -> new Tally());
            tally(t, p, PRIVATE_CLIENT.contains(p.opcode()), hex);
            if (!Layouts.upstreamAccepts(p.opcode(), p.payload().length)) {
                t.rejected++;
                t.rejectedLengths.merge(p.payload().length, 1, Integer::sum);
            }
        }
    }

    private void tally(Tally t, Packet p, boolean secret, HexFormat hex) {
        t.count++;
        t.lengths.merge(p.payload().length, 1, Integer::sum);
        Layouts.Check c = Layouts.check(p);
        t.fits.merge(c.fit(), 1, Integer::sum);
        if (c.fit() != Layouts.Fit.EXACT && c.fit() != Layouts.Fit.NONE) {
            String reason = c.reason().replaceAll("\\d+", "N");
            t.reasons.merge(c.fit() + ": " + reason, 1, Integer::sum);
            if (t.examples.size() < 4) {
                t.examples.add(p.payload().length + " bytes, " + c.fit() + " (" + c.reason() + ")"
                    + (secret ? "" : ": " + hex.formatHex(p.payload(), 0, Math.min(48, p.payload().length))));
            }
        }
    }

    /** The authentic shapes upstream's generator does not produce, counted from the real packets. */
    private void probeServer(Packet p) {
        Payload r = p.read();
        try {
            switch (p.opcode()) {
                case 48, 91 -> {
                    int entry = p.opcode() == 48 ? 4 : 5;
                    int clears = 0;
                    int removals = 0;
                    int adds = 0;
                    while (!r.done()) {
                        if (r.peek() == 255) {
                            r.skip(3);
                            clears++;
                        } else {
                            int id = r.u16();
                            r.skip(entry - 2);
                            if (id == 60000) {
                                removals++;
                            } else {
                                adds++;
                            }
                        }
                    }
                    String what = p.opcode() == 48 ? "scenery" : "boundary";
                    fact(what + " packets", 1);
                    fact(what + " packets read exactly with 255-sector clears (3 bytes) beside id entries", 1);
                    fact(what + " 255-sector-clear entries", clears);
                    fact(what + " id-60000 removal entries", removals);
                    fact(what + " added entries", adds);
                    if (clears > 0) {
                        fact(what + " packets holding a 255-sector clear", 1);
                    }
                }
                case 99 -> {
                    while (!r.done()) {
                        if (r.peek() == 255) {
                            r.skip(3);
                            fact("ground-item 255-sector-clear entries", 1);
                        } else {
                            int id = r.u16();
                            r.skip(2);
                            fact((id & 0x8000) != 0 ? "ground-item removals (id + 32768)" : "ground-item adds", 1);
                        }
                    }
                }
                case 234 -> {
                    int n = r.u16();
                    StringBuilder order = new StringBuilder();
                    List<Integer> appearanceIds = new ArrayList<>();
                    int last = -1;
                    boolean upstreamOrder = true;
                    for (int i = 0; i < n; i++) {
                        r.u16();
                        int type = r.u8();
                        order.append(type);
                        int rank = switch (type) {
                            case 0 -> 0;
                            case 1, 6 -> 1;
                            case 2 -> 2;
                            case 3, 4 -> 3;
                            default -> 4;
                        };
                        if (rank < last) {
                            upstreamOrder = false;
                        }
                        last = rank;
                        switch (type) {
                            case 0 -> r.skip(2);
                            case 1 -> {
                                r.u8();
                                r.rscString();
                            }
                            case 2 -> r.skip(3);
                            case 3, 4 -> r.skip(4);
                            case 5 -> {
                                appearanceIds.add(r.u16());
                                r.quoted();
                                r.quoted();
                                r.skip(r.u8());
                                r.skip(6);
                            }
                            case 6 -> r.rscString();
                            default -> throw new Layouts.Invalid("type " + type);
                        }
                    }
                    fact("player-update packets", 1);
                    if (!upstreamOrder) {
                        fact("player-update packets out of upstream's type order (0, 1/6, 2, 3/4, 5)", 1);
                        dist("player-update type sequences out of upstream's order (first 12 types)",
                            order.length() > 12 ? order.substring(0, 12) + "..." : order.toString());
                    }
                    if (appearanceIds.size() > 1) {
                        fact("player-update packets with two or more appearance entries", 1);
                        if (appearanceIds.stream().distinct().count() > 1) {
                            fact("... whose appearance ids differ between entries", 1);
                        }
                    }
                }
                case 104 -> {
                    int n = r.u16();
                    StringBuilder order = new StringBuilder();
                    boolean sorted = true;
                    int last = 0;
                    for (int i = 0; i < n; i++) {
                        r.u16();
                        int type = r.u8();
                        order.append(type);
                        if (type < last) {
                            sorted = false;
                        }
                        last = type;
                        switch (type) {
                            case 1 -> {
                                r.u16();
                                r.rscString();
                            }
                            case 2 -> r.skip(3);
                            default -> throw new Layouts.Invalid("type " + type);
                        }
                        dist("npc-update types", Integer.toString(type));
                    }
                    if (!sorted) {
                        fact("npc-update packets with damage before chat (upstream sends all chat first)", 1);
                    }
                }
                case 131 -> {
                    int type = r.u8();
                    int info = r.u8();
                    dist("server-message type/info", type + "/" + info);
                }
                case 149 -> {
                    r.quoted();
                    r.quoted();
                    int status = r.u8();
                    dist("friend-update status / world string present", status + " / " + (!r.done()));
                }
                case 52 -> dist("system-update timer values (first seen)", Integer.toString(r.u16()));
                case 114 -> {
                    int v = r.u16();
                    dist("fatigue packet value range", v > 750 ? ">750" : v == 750 ? "750" : "<750");
                }
                case 206 -> dist("prayer packet length", Integer.toString(p.payload().length));
                case 5 -> dist("quest packet length", Integer.toString(p.payload().length));
                case 245 -> dist("menu option counts", Integer.toString(r.u8()));
                case 101 -> {
                    int n = r.u8();
                    dist("shop packets: length == 5 + 6 per item", Boolean.toString(p.payload().length == 5 + 6 * n));
                }
                default -> { }
            }
        } catch (Payload.Overrun | Layouts.Invalid e) {
            fact("probe failures on opcode " + p.opcode(), 1);
        }
    }

    private void report(PrintStream p) {
        p.printf("# Protocol-235 shapes against upstream%n%n%d recordings read (%d copies left out), %d unreadable.%n%n",
            replays, copies, failed);
        section(p, "Server packets", server, true);
        section(p, "Client packets", client, false);
        p.printf("## Authentic shapes%n%n| Fact | Count |%n|---|---|%n");
        facts.forEach((k, v) -> p.printf("| %s | %d |%n", k, v));
        p.println();
        distributions.forEach((k, m) -> {
            p.printf("### %s%n%n", k);
            m.entrySet().stream().sorted((a, b) -> b.getValue() - a.getValue()).limit(40)
                .forEach(e -> p.printf("- `%s`: %d%n", e.getKey(), e.getValue()));
            p.println();
        });
    }

    private void section(PrintStream p, String title, Map<Integer, Tally> tallies, boolean fromServer) {
        p.printf("## %s%n%n| Opcode | Name | Count | Exact | Overrun | Trailing | Invalid | No layout |%s Lengths |%n",
            title, fromServer ? "" : " Upstream rejects |");
        p.printf("|---|---|---|---|---|---|---|---|%s---|%n", fromServer ? "" : "---|");
        tallies.forEach((op, t) -> {
            String lengths = t.lengths.size() <= 6 ? t.lengths.keySet().toString()
                : t.lengths.firstKey() + ".." + t.lengths.lastKey() + " (" + t.lengths.size() + " distinct)";
            p.printf("| %d | %s | %d | %d | %d | %d | %d | %d |%s %s |%n", op,
                fromServer ? Opcodes.server(op) : Opcodes.client(op), t.count,
                t.fits.getOrDefault(Layouts.Fit.EXACT, 0), t.fits.getOrDefault(Layouts.Fit.OVERRUN, 0),
                t.fits.getOrDefault(Layouts.Fit.TRAILING, 0), t.fits.getOrDefault(Layouts.Fit.INVALID, 0),
                t.fits.getOrDefault(Layouts.Fit.NONE, 0),
                fromServer ? "" : " " + t.rejected + (t.rejected > 0 ? " " + t.rejectedLengths : "") + " |", lengths);
        });
        p.println();
        tallies.forEach((op, t) -> {
            if (t.reasons.isEmpty()) {
                return;
            }
            p.printf("### %d %s%n%n", op, fromServer ? Opcodes.server(op) : Opcodes.client(op));
            t.reasons.forEach((k, v) -> p.printf("- %s: %d%n", k, v));
            t.examples.forEach(e -> p.printf("  - e.g. %s%n", e));
            p.println();
        });
    }
}

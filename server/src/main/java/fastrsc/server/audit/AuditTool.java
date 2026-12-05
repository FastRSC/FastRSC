package fastrsc.server.audit;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * Reads a world's audit log ({@link AuditLog}): {@code AuditTool <dir> <world's name> [--from <time>] [--to <time>]
 * <command>}, a time an ISO instant or epoch ms. The commands:
 * <ul>
 *   <li>{@code trace <character> <item>}: the character's hand-overs of the item, each walked back to where the item
 *       came from and forward to where it went, pair by pair;</li>
 *   <li>{@code cluster <number>}: the hand-overs of a cluster flagged when the store split it, each member's save
 *       answers since, and what to take back or give back if they never settled;</li>
 *   <li>{@code conserve <item>}: what the funnels made and used up of the item, what was passed between characters and
 *       what was left to the world, and the passes stored for one side only;</li>
 *   <li>{@code check <character>}, or {@code check all}: the changes logged between each two committed saves of the
 *       character in one session against the change in what was saved, each answer matched to its own save by run,
 *       pass and cluster; a logout's save ends a session, as does a save answered {@code session-lost}, since what the
 *       character is stored with may change before it logs in again (on another world, or by an operator). It needs the
 *       world to log movements.</li>
 * </ul>
 * A line counts as stored only if a later committed save of its character, in the same run of the world, covers its
 * save pass; after a death the rest are void, and in a run still going they are pending.
 */
public final class AuditTool {

    /** One line of the log. {@code run} counts the boots before it; {@code seq} is its place in the whole reading. */
    static final class Line {
        char kind;
        long ms;
        long pass;
        int run;
        int seq;
        long who;
        String name;
        char container;
        int item;
        boolean noted;
        long amount;
        String cause;
        long pair;
        String flag;
        long cluster;
        long other;
        /** {@code T}: the save's kind; {@code A}: the store's answer. */
        String what;
        String members;
        String reason;
        String sum;
    }

    enum State { STORED, PENDING, VOID }

    private final List<Line> lines = new ArrayList<>();
    /** By run and character, the highest save pass committed. */
    private final Map<Long, Long> committed = new HashMap<>();
    private final Map<Long, String> names = new HashMap<>();
    private int runs;
    private final long from;
    private final long to;
    private final PrintStream out;

    private AuditTool(long from, long to, PrintStream out) {
        this.from = from;
        this.to = to;
        this.out = out;
    }

    public static void main(String[] args) throws IOException {
        System.exit(run(args, System.out));
    }

    /** The command line; 0, or 2 for one it cannot read. */
    public static int run(String[] args, PrintStream out) throws IOException {
        List<String> rest = new ArrayList<>();
        long from = Long.MIN_VALUE;
        long to = Long.MAX_VALUE;
        for (int i = 0; i < args.length; i++) {
            if (args[i].equals("--from") && i + 1 < args.length) {
                from = time(args[++i]);
            } else if (args[i].equals("--to") && i + 1 < args.length) {
                to = time(args[++i]);
            } else {
                rest.add(args[i]);
            }
        }
        if (rest.size() < 3) {
            out.println("AuditTool <dir> <world's name> [--from <time>] [--to <time>] trace <character> <item> | cluster <number>"
                    + " | conserve <item> | check <character or all>");
            return 2;
        }
        AuditTool t = new AuditTool(from, to, out);
        t.read(Path.of(rest.get(0)), rest.get(1).toLowerCase(java.util.Locale.ROOT).trim().replace(' ', '_'));
        String command = rest.get(2);
        if (command.equals("trace") && rest.size() == 5) {
            t.trace(rest.get(3), Integer.parseInt(rest.get(4)));
        } else if (command.equals("cluster") && rest.size() == 4) {
            t.cluster(Long.parseLong(rest.get(3)));
        } else if (command.equals("conserve") && rest.size() == 4) {
            t.conserve(Integer.parseInt(rest.get(3)));
        } else if (command.equals("check") && rest.size() == 4) {
            t.check(rest.get(3));
        } else {
            out.println("not a command: " + String.join(" ", rest.subList(2, rest.size())));
            return 2;
        }
        return 0;
    }

    private static long time(String s) {
        return s.chars().allMatch(Character::isDigit) ? Long.parseLong(s) : Instant.parse(s).toEpochMilli();
    }

    // ---- reading ----

    /**
     * Every file of the world in {@code dir}, in hour order, a compressed one before the plain one of its hour. Lines
     * before {@code from} are left out; those after {@code to} are kept, since a save after the range may cover a line
     * in it.
     */
    private void read(Path dir, String stem) throws IOException {
        List<Path> files = new ArrayList<>();
        try (var found = Files.newDirectoryStream(dir, stem + "-*.audit*")) {
            for (Path p : found) {
                String n = p.getFileName().toString();
                if (n.endsWith(".audit") || n.endsWith(".audit.gz")) {
                    files.add(p);
                }
            }
        }
        files.sort(java.util.Comparator.comparing((Path p) -> p.getFileName().toString().replace(".gz", ""))
                .thenComparing(p -> p.getFileName().toString().endsWith(".gz") ? 0 : 1));
        Map<Path, Gz> read = new HashMap<>();
        for (Path p : files) {
            if (p.getFileName().toString().endsWith(".gz")) {
                read.put(p, readGz(p, 0));
                continue;
            }
            Path gz = AuditLog.gz(p);
            Gz before = read.get(gz);
            try {
                readPlain(p, before == null ? List.of() : before.members());
            } catch (java.nio.file.NoSuchFileException e) {
                // Compressed since it was listed: its hour is in the .gz, as far as it was not read before. An append
                // writes the old .gz's bytes first, so those read are where the new ones start.
                if (Files.exists(gz)) {
                    readGz(gz, before == null ? 0 : before.length());
                }
            }
        }
    }

    /** A {@code .gz} as read: its whole members' CRC-32s and lengths in order, and its length. */
    private record Gz(List<long[]> members, int length) {}

    /**
     * A plain hour's lines, past those its {@code .gz} already holds: a death between the {@code .gz}'s rename and the
     * file's delete, or a reading between the two, leaves both.
     */
    private void readPlain(Path p, List<long[]> gzMembers) throws IOException {
        long held = AuditLog.held(gzMembers, p);
        try (InputStream in = Files.newInputStream(p)) {
            in.skipNBytes(held);
            BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.ISO_8859_1), 1 << 16);
            for (String s; (s = r.readLine()) != null;) {
                Line l = parse(s);
                if (l != null) {
                    take(l);
                }
            }
        }
    }

    /**
     * A compressed hour's members in order, each checked against its trailer. A member cut short or corrupt is reported
     * on a line of its own starting {@code BROKEN}, its complete lines kept as far as they are the log's own, and the
     * reading goes on at the next whole member after it. Read from byte {@code from}; the whole members after the last
     * broken one are the members returned.
     */
    private Gz readGz(Path p, int from) throws IOException {
        byte[] b = Files.readAllBytes(p);
        List<long[]> whole = new ArrayList<>();
        int at = from;
        while (at < b.length) {
            Member m = member(b, at, b.length);
            if (m.why == null) {
                lines(m.data, m.data.length);
                at = m.end;
                whole.add(AuditLog.trailer(b, at));
                continue;
            }
            int next = -1;
            Member after = null;
            for (int i = at + 1; i + 2 < b.length && next < 0; i++) {
                if ((b[i] & 0xff) == 0x1f && (b[i + 1] & 0xff) == 0x8b && b[i + 2] == 8 && (after = member(b, i, b.length)).why == null) {
                    next = i;
                }
            }
            // Decoded again up to the next whole member: read on into it, the broken one's back-references copy its own
            // lines into what looks like clean text.
            m = member(b, at, next < 0 ? b.length : next);
            int clean = m.data == null ? 0 : clean(m.data);
            // A copy cut short and then made again whole, as an append killed and retried left it, is read once.
            boolean again = next >= 0 && clean > 0 && after.data.length >= clean
                    && java.util.Arrays.equals(m.data, 0, clean, after.data, 0, clean);
            int kept = again || m.data == null ? 0 : lines(m.data, clean);
            out.println("BROKEN " + p + ": the gzip member at byte " + at + " is " + m.why + "; "
                    + (again ? "the member after it starts with its " + clean + " clean bytes, read there" : kept + " complete line(s) of it read")
                    + (next < 0 ? ", and nothing after it" : ", reading on at byte " + next));
            whole.clear();
            if (next < 0) {
                return new Gz(whole, b.length);
            }
            at = next;
        }
        return new Gz(whole, b.length);
    }

    /** A member decoded: its bytes, where the next starts, and why it is not whole (null when it is). */
    record Member(byte[] data, int end, String why) {}

    /** The gzip member (RFC 1952) at {@code at} in {@code b}, read no further than {@code limit}. */
    static Member member(byte[] b, int at, int limit) {
        if (at + 18 > limit || (b[at] & 0xff) != 0x1f || (b[at + 1] & 0xff) != 0x8b || b[at + 2] != 8) {
            return new Member(null, at, "not a gzip member");
        }
        int flags = b[at + 3] & 0xff;
        int i = at + 10;
        try {
            if ((flags & 4) != 0) {
                i += 2 + ((b[i] & 0xff) | (b[i + 1] & 0xff) << 8);
            }
            for (int f : new int[] {8, 16}) {
                if ((flags & f) != 0) {
                    while (b[i] != 0) {
                        i++;
                    }
                    i++;
                }
            }
            if ((flags & 2) != 0) {
                i += 2;
            }
        } catch (ArrayIndexOutOfBoundsException e) {
            return new Member(null, at, "cut short in its header");
        }
        if (i >= limit) {
            return new Member(null, at, "cut short in its header");
        }
        java.util.zip.Inflater inf = new java.util.zip.Inflater(true);
        java.io.ByteArrayOutputStream data = new java.io.ByteArrayOutputStream();
        try {
            inf.setInput(b, i, limit - i);
            byte[] buf = new byte[1 << 16];
            while (!inf.finished()) {
                int n = inf.inflate(buf);
                data.write(buf, 0, n);
                if (n == 0 && (inf.needsInput() || inf.needsDictionary())) {
                    return new Member(data.toByteArray(), at, "cut short");
                }
            }
            int trailer = limit - inf.getRemaining();
            if (trailer + 8 > limit) {
                return new Member(data.toByteArray(), at, "cut short in its trailer");
            }
            java.util.zip.CRC32 crc = new java.util.zip.CRC32();
            byte[] out = data.toByteArray();
            crc.update(out);
            long want = (b[trailer] & 0xffL) | (b[trailer + 1] & 0xffL) << 8 | (b[trailer + 2] & 0xffL) << 16 | (b[trailer + 3] & 0xffL) << 24;
            long size = (b[trailer + 4] & 0xffL) | (b[trailer + 5] & 0xffL) << 8 | (b[trailer + 6] & 0xffL) << 16 | (b[trailer + 7] & 0xffL) << 24;
            if (crc.getValue() != want || (out.length & 0xffffffffL) != size) {
                return new Member(out, at, "corrupt (its trailer does not match)");
            }
            return new Member(out, trailer + 8, null);
        } catch (java.util.zip.DataFormatException e) {
            return new Member(data.toByteArray(), at, "corrupt (" + e.getMessage() + ")");
        } finally {
            inf.end();
        }
    }

    /** How many of {@code data}'s first bytes are whole lines of plain ASCII text, the only bytes the log writes. */
    private static int clean(byte[] data) {
        int lineStart = 0;
        for (int i = 0; i < data.length; i++) {
            int c = data[i] & 0xff;
            if (c == '\n') {
                lineStart = i + 1;
            } else if (c != '\t' && (c < 0x20 || c > 0x7e)) {
                break;
            }
        }
        return lineStart;
    }

    /** The lines in {@code data}'s first {@code n} bytes taken; how many there were. */
    private int lines(byte[] data, int n) {
        int count = 0;
        int start = 0;
        for (int i = 0; i <= n; i++) {
            if (i == n || data[i] == '\n') {
                if (i > start) {
                    count++;
                    Line l = parse(new String(data, start, i - start, StandardCharsets.ISO_8859_1));
                    if (l != null) {
                        take(l);
                    }
                }
                start = i + 1;
            }
        }
        return count;
    }

    /** A line as its columns have it; null for one cut short or not a line of the log. */
    static Line parse(String s) {
        String[] c = s.split("\t", -1);
        if (c.length < 5 || c[0].length() != 1) {
            return null;
        }
        try {
            Line l = new Line();
            l.kind = c[0].charAt(0);
            l.ms = Long.parseLong(c[1]);
            l.pass = Long.parseLong(c[2]);
            switch (l.kind) {
                case 'H', 'M', 'F' -> {
                    if (c.length < (l.kind == 'F' ? 15 : 12)) {
                        return null;
                    }
                    l.who = Long.parseLong(c[4]);
                    l.name = c[5];
                    l.container = c[6].charAt(0);
                    l.item = Integer.parseInt(c[7]);
                    l.noted = c[8].equals("1");
                    l.amount = Long.parseLong(c[9]);
                    l.cause = c[10];
                    l.pair = Long.parseLong(c[11]);
                    if (l.kind == 'F') {
                        l.flag = c[12];
                        l.cluster = Long.parseLong(c[13]);
                        l.other = Long.parseLong(c[14]);
                    }
                }
                case 'T' -> {
                    if (c.length < 10) {
                        return null;
                    }
                    l.who = Long.parseLong(c[4]);
                    l.name = c[5];
                    l.what = c[6];
                    l.cluster = Long.parseLong(c[7]);
                    l.members = c[8];
                    l.sum = c[9];
                }
                case 'A' -> {
                    if (c.length < 9) {
                        return null;
                    }
                    l.who = Long.parseLong(c[4]);
                    l.name = c[5];
                    l.what = c[6];
                    l.cluster = Long.parseLong(c[7]);
                    l.reason = c[8];
                }
                case 'C' -> {
                    if (c.length < 8) {
                        return null;
                    }
                    l.cluster = Long.parseLong(c[4]);
                    l.what = c[5];
                    l.members = c[6];
                    l.reason = c[7];
                }
                case 'B', 'Z' -> { }
                default -> {
                    return null;
                }
            }
            return l;
        } catch (RuntimeException e) {
            return null;
        }
    }

    private void take(Line l) {
        if (l.kind == 'B') {
            runs++;
        }
        if (l.ms < from) {
            return;
        }
        l.run = runs;
        l.seq = lines.size();
        lines.add(l);
        if (l.name != null) {
            names.put(l.who, l.name);
        }
        if (l.kind == 'A' && l.what.equals("committed")) {
            committed.merge(key(l.run, l.who), l.pass, Math::max);
        }
    }

    private static long key(int run, long who) {
        return (long) run << 40 ^ who;
    }

    private State state(Line l) {
        Long pass = committed.get(key(l.run, l.who));
        if (pass != null && pass >= l.pass) {
            return State.STORED;
        }
        return l.run == runs ? State.PENDING : State.VOID;
    }

    private boolean inRange(Line l) {
        return l.ms <= to;
    }

    private long character(String who) {
        if (who.chars().allMatch(Character::isDigit)) {
            return Long.parseLong(who);
        }
        for (Map.Entry<Long, String> e : names.entrySet()) {
            if (e.getValue().equalsIgnoreCase(who)) {
                return e.getKey();
            }
        }
        return -1;
    }

    private String name(long who) {
        String n = names.get(who);
        return n == null ? "#" + who : n + " (#" + who + ")";
    }

    /** An auction's pairs are the auction house's ids, every other pair the world's own numbers. */
    private static String pairKey(Line l) {
        return (l.cause.startsWith("auction") ? "a" : "p") + l.pair;
    }

    private String show(Line l) {
        return Instant.ofEpochMilli(l.ms) + " pass " + l.pass + " " + name(l.who) + " " + (l.amount > 0 ? "+" : "") + l.amount + " of "
                + l.item + (l.noted ? " noted" : "") + " " + l.cause + " pair " + l.pair + " [" + state(l).name().toLowerCase(java.util.Locale.ROOT)
                + "]";
    }

    // ---- trace ----

    private void trace(String who, int item) {
        long id = character(who);
        Map<String, List<Line>> pairs = new HashMap<>();
        Map<Long, List<Line>> byWho = new HashMap<>();
        for (Line l : lines) {
            if (l.kind == 'H' && l.item == item) {
                pairs.computeIfAbsent(pairKey(l), k -> new ArrayList<>()).add(l);
                byWho.computeIfAbsent(l.who, k -> new ArrayList<>()).add(l);
            }
        }
        out.println("trace of item " + item + " for " + name(id));
        List<Line> own = byWho.getOrDefault(id, List.of());
        int shown = 0;
        for (Line l : own) {
            if (!inRange(l)) {
                continue;
            }
            shown++;
            out.println(show(l));
            Set<Line> seen = new HashSet<>();
            seen.add(l);
            if (l.amount > 0) {
                back(l, pairs, byWho, seen, 1);
            } else {
                forward(l, pairs, byWho, seen, 1);
            }
        }
        if (shown == 0) {
            out.println("no hand-over of it in the range");
        }
    }

    /** Where what {@code got} received came from: the givers of its pair, and what each of them received before. */
    private void back(Line got, Map<String, List<Line>> pairs, Map<Long, List<Line>> byWho, Set<Line> seen, int depth) {
        boolean any = false;
        for (Line gave : pairs.get(pairKey(got))) {
            if (gave.amount >= 0 || gave.who == got.who || !seen.add(gave)) {
                continue;
            }
            any = true;
            out.println("  ".repeat(depth) + "from " + show(gave));
            Line before = null;
            for (Line l : byWho.get(gave.who)) {
                if (l.seq < gave.seq && l.amount > 0) {
                    before = l;
                }
            }
            if (before != null && depth < 32 && seen.add(before)) {
                out.println("  ".repeat(depth + 1) + "which had " + show(before));
                back(before, pairs, byWho, seen, depth + 2);
            }
        }
        if (!any) {
            out.println("  ".repeat(depth) + "from the world, or from before the range");
        }
    }

    /** Where what {@code gave} gave went: the takers of its pair, and what each of them gave next. */
    private void forward(Line gave, Map<String, List<Line>> pairs, Map<Long, List<Line>> byWho, Set<Line> seen, int depth) {
        boolean any = false;
        for (Line got : pairs.get(pairKey(gave))) {
            if (got.amount <= 0 || got.who == gave.who || !seen.add(got)) {
                continue;
            }
            any = true;
            out.println("  ".repeat(depth) + "to " + show(got));
            for (Line l : byWho.get(got.who)) {
                if (l.seq > got.seq && l.amount < 0 && depth < 32 && seen.add(l)) {
                    out.println("  ".repeat(depth + 1) + "which then " + show(l));
                    forward(l, pairs, byWho, seen, depth + 2);
                    break;
                }
            }
        }
        if (!any) {
            out.println("  ".repeat(depth) + "to the world: nobody else took it");
        }
    }

    // ---- cluster ----

    private void cluster(long number) {
        Set<Long> members = new java.util.LinkedHashSet<>();
        int first = -1;
        List<Line> flagged = new ArrayList<>();
        for (Line l : lines) {
            if (l.cluster != number) {
                continue;
            }
            if (l.kind == 'T') {
                first = first < 0 ? l.seq : first;
                for (String m : l.members.split(",")) {
                    if (!m.isEmpty()) {
                        members.add(Long.parseLong(m));
                    }
                }
            } else if (l.kind == 'F') {
                flagged.add(l);
            } else if (l.kind == 'C') {
                out.println("cluster " + number + " was split: committed " + l.members + ", refused " + l.reason);
            }
        }
        if (first < 0 && flagged.isEmpty()) {
            out.println("no cluster " + number + " in the range");
            return;
        }
        out.println("cluster " + number + ": " + members.stream().map(this::name).collect(java.util.stream.Collectors.joining(", ")));
        out.println("save answers since:");
        for (long m : members) {
            Map<String, Integer> answers = new LinkedHashMap<>();
            String last = "none";
            for (Line l : lines) {
                if (l.kind == 'A' && l.who == m && l.seq > first) {
                    answers.merge(l.what, 1, Integer::sum);
                    last = l.what + (l.reason.isEmpty() ? "" : " (" + l.reason + ")") + " at " + Instant.ofEpochMilli(l.ms);
                }
            }
            out.println("  " + name(m) + ": " + answers + ", last " + last);
        }
        out.println("flagged hand-overs:");
        int open = 0;
        for (Line f : flagged) {
            boolean settled = false;
            for (Line l : lines) {
                settled |= l.kind == 'A' && l.who == f.who && l.run == f.run && l.seq > f.seq && l.what.equals("committed") && l.pass >= f.pass;
            }
            boolean dead = f.run != runs;
            out.println("  " + f.flag + ": " + show(f).replace(" [" + state(f).name().toLowerCase(java.util.Locale.ROOT) + "]", "") + " with "
                    + name(f.other) + (settled ? " [settled: its save went through]" : dead ? " [never settled: the world died]" : " [open]"));
            if (!settled) {
                open++;
                long n = Math.abs(f.amount);
                String what = n + " of " + f.item + (f.noted ? " noted" : "");
                if (f.flag.equals("possible-duplicate")) {
                    out.println("    " + (dead ? "" : "if the world dies before it settles: ") + "take " + what + " back from " + name(f.other)
                            + ", or from " + name(f.who) + ": both are stored with it");
                } else {
                    out.println("    " + (dead ? "" : "if the world dies before it settles: ") + "give " + what + " back to " + name(f.who)
                            + ", or to " + name(f.other) + ": neither is stored with it");
                }
            }
        }
        out.println(flagged.size() + " flagged, " + open + " not settled");
    }

    // ---- conserve ----

    private void conserve(int item) {
        Map<String, long[]> byCause = new TreeMap<>();
        long moved = 0;
        long handed = 0;
        boolean movements = false;
        Map<String, List<Line>> pairs = new LinkedHashMap<>();
        for (Line l : lines) {
            if (l.item != item || !inRange(l)) {
                continue;
            }
            if (l.kind == 'M') {
                movements = true;
                moved += l.amount;
                long[] t = byCause.computeIfAbsent(l.cause, k -> new long[2]);
                t[l.amount > 0 ? 0 : 1] += l.amount;
            } else if (l.kind == 'H') {
                handed += l.amount;
                pairs.computeIfAbsent(pairKey(l), k -> new ArrayList<>()).add(l);
            }
        }
        out.println("item " + item + (from == Long.MIN_VALUE ? "" : " from " + Instant.ofEpochMilli(from))
                + (to == Long.MAX_VALUE ? "" : " to " + Instant.ofEpochMilli(to)));
        if (movements) {
            out.println("at the funnels, by cause (in, out):");
            for (Map.Entry<String, long[]> e : byCause.entrySet()) {
                out.println("  " + e.getKey() + ": +" + e.getValue()[0] + " " + e.getValue()[1]);
            }
            out.println("made less used up, the hand-overs taken out: " + (moved - handed));
        } else {
            out.println("no movement lines: what was made and used up is not logged (audit_movements)");
        }
        long passed = 0;
        long toWorld = 0;
        long fromWorld = 0;
        long inStored = 0;
        long outStored = 0;
        List<String> duplicates = new ArrayList<>();
        List<String> losses = new ArrayList<>();
        List<String> pending = new ArrayList<>();
        for (Map.Entry<String, List<Line>> e : pairs.entrySet()) {
            long gave = 0;
            long got = 0;
            long gaveStored = 0;
            long gotStored = 0;
            boolean open = false;
            for (Line l : e.getValue()) {
                State s = state(l);
                open |= s == State.PENDING;
                if (l.amount < 0) {
                    gave -= l.amount;
                    gaveStored += s == State.STORED ? -l.amount : 0;
                } else {
                    got += l.amount;
                    gotStored += s == State.STORED ? l.amount : 0;
                }
            }
            long between = Math.min(gave, got);
            passed += between;
            toWorld += gave - between;
            fromWorld += got - between;
            long in = Math.min(gotStored, between);
            // What the givers are stored without, of what was taken: the part left to the world is taken off first.
            long outOf = Math.max(0, Math.min(between, gaveStored - (gave - between)));
            inStored += in;
            outStored += outOf;
            if (in != outOf) {
                String line = "  pair " + e.getKey().substring(1) + ": in stored " + in + ", out stored " + outOf;
                for (Line l : e.getValue()) {
                    line += "\n    " + show(l);
                }
                (open ? pending : in > outOf ? duplicates : losses).add(line);
            }
        }
        out.println("passed between characters: " + passed);
        out.println("left to the world (dropped or sold and not taken): " + toWorld);
        if (fromWorld != 0) {
            out.println("taken under a pair above what its givers gave: " + fromWorld);
        }
        out.println("in from characters, stored: " + inStored);
        out.println("out to characters, stored: " + outStored);
        out.println("duplicates (stored for the taker, not for the giver): " + duplicates.size());
        duplicates.forEach(out::println);
        out.println("losses, or what the world kept when it died (stored for the giver, not for the taker): " + losses.size());
        losses.forEach(out::println);
        out.println("not settled yet in the run still going: " + pending.size());
        pending.forEach(out::println);
    }

    // ---- check ----

    private void check(String who) {
        if (!who.equals("all")) {
            check(character(who), true);
            return;
        }
        int wrong = 0;
        for (long id : new java.util.TreeSet<>(names.keySet())) {
            wrong += check(id, false);
        }
        out.println(names.size() + " characters, " + wrong + " spans that the logged changes do not explain");
    }

    /** A save as its taking's line and its answer's both name it. */
    private record Taking(int run, long pass, long cluster) {}

    /** The spans of the character's that do not add up, each printed; with {@code summary}, its count of spans too. */
    private int check(long id, boolean summary) {
        // By save, its run, pass and cluster, as its answer names it: the save's sum, and the changes logged before its
        // taking, which are the ones it covers. A pass number starts over at each boot, and an auction house operation's
        // answer, whose rows' line carries no sum, comes at a pass of its own that a save's may share.
        Map<Taking, String> sums = new HashMap<>();
        Map<Taking, long[]> taken = new HashMap<>();
        Map<Taking, String> kinds = new HashMap<>();
        // A logout's committed save ends the session, and so does a save refused as its session lost: until the next login
        // another world, a hop's, or an operator may change what the character is stored with, which no line of this log
        // shows.
        boolean loggedOut = false;
        boolean any = false;
        boolean have = false;
        long moved = 0;
        int count = 0;
        long saved = 0;
        long savedMoved = 0;
        int savedCount = 0;
        int run = -1;
        long since = 0;
        int spans = 0;
        int wrong = 0;
        for (Line l : lines) {
            if (l.who != id) {
                continue;
            }
            if (l.kind == 'M') {
                any = true;
                moved += l.amount * AuditLog.weight(l.container, l.item, l.noted);
                count++;
            } else if (l.kind == 'T' && !l.sum.isEmpty()) {
                Taking k = new Taking(l.run, l.pass, l.cluster);
                sums.put(k, l.sum);
                taken.put(k, new long[] {moved, count});
                kinds.put(k, l.what);
            } else if (l.kind == 'A' && l.what.equals("committed") && sums.containsKey(new Taking(l.run, l.pass, l.cluster))) {
                Taking k = new Taking(l.run, l.pass, l.cluster);
                long now = Long.parseUnsignedLong(sums.get(k), 16);
                long[] at = taken.get(k);
                if (have && run == l.run && !loggedOut && inRange(l)) {
                    spans++;
                    long diff = now - saved - (at[0] - savedMoved);
                    if (diff != 0) {
                        wrong++;
                        out.println(name(id) + " from " + Instant.ofEpochMilli(since) + " to " + Instant.ofEpochMilli(l.ms) + " (pass " + l.pass + "): the "
                                + (at[1] - savedCount) + " changes logged do not add up to the change in what was saved" + guess(diff));
                    }
                }
                have = true;
                loggedOut = "logout".equals(kinds.get(k));
                run = l.run;
                saved = now;
                savedMoved = at[0];
                savedCount = (int) at[1];
                since = l.ms;
            } else if (l.kind == 'A' && l.what.equals("session-lost")) {
                // The world holds the session no more, so the session ends here as at a logout's save.
                loggedOut = true;
            }
        }
        if (!summary) {
            return wrong;
        }
        if (!any && spans == 0) {
            out.println("no movement lines of " + name(id) + ": the world does not log them (audit_movements), or it is not in the range");
            return wrong;
        }
        out.println(name(id) + ": " + spans + " spans between committed saves, " + wrong + " that the logged changes do not explain");
        return wrong;
    }

    /** The one item whose amount alone explains {@code diff}, if there is one with an amount an int holds. */
    private static String guess(long diff) {
        for (char container : new char[] {AuditLog.INVENTORY, AuditLog.BANK, AuditLog.EQUIPMENT}) {
            for (int item = 0; item < 8192; item++) {
                for (int noted = 0; noted < 2; noted++) {
                    long amount = diff * inverse(AuditLog.weight(container, item, noted == 1));
                    if (amount != 0 && Math.abs(amount) <= Integer.MAX_VALUE) {
                        return ": " + (amount > 0 ? "+" : "") + amount + " of item " + item + (noted == 1 ? " noted" : "") + " in "
                                + (container == AuditLog.INVENTORY ? "the inventory" : container == AuditLog.BANK ? "the bank" : "the equipment")
                                + " was not logged";
                    }
                }
            }
        }
        return ": more than one item's worth was not logged";
    }

    /** The inverse of an odd number modulo 2^64. */
    private static long inverse(long odd) {
        long x = odd;
        for (int i = 0; i < 6; i++) {
            x *= 2 - odd * x;
        }
        return x;
    }
}

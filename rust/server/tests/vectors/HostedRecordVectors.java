import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.HostedFacts;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.PrintStream;
import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.RecordComponent;
import java.lang.reflect.Type;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HexFormat;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.function.IntPredicate;
import java.util.zip.GZIPInputStream;

/**
 * Writes the vectors tests/hosted_records.rs holds the Rust hosted seat's records and their facts to, from the Java
 * server's own {@code HostedGenerator} and {@code HostedFacts} (docs/hosted-engine.md §3). The records are the custom
 * family's outbound corpus the protocol tests rebuild ({@code tests/vectors/protocol/outbound-CUSTOM.tsv.gz}, each
 * record's text parsed back here), each as {@code HostedGeneratorTest} serves it where that differs, a friend list's
 * updates, and {@code HostedGeneratorTest}'s own samples of the custom client's records.
 *
 * <p>A line a record: its text; its interest; the bytes a fresh outbox in the custom framing with the hosted generator
 * of each interests value (ALL, none, then each bit from 1 to 128) takes after it, {@code -} for none; the facts of
 * the records of ALL ({@code HostedFacts.hosted}); the facts of the custom client's packets for it
 * ({@code HostedFacts.custom}, the items that stack those of an id 1 more than a multiple of 3, the offers' noted byte
 * as the record has it). Facts are a list of quoted strings; a throw is {@code !} and the exception's class.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/HostedRecordVectors.java
 * rust/server/tests/vectors/protocol/outbound-CUSTOM.tsv.gz | gzip -n > rust/server/tests/vectors/hosted/records.tsv.gz}
 */
public final class HostedRecordVectors {

    static final int[] INTERESTS = {HostedGenerator.ALL, 0, 1, 2, 4, 8, 16, 32, 64, 128};
    static final IntPredicate STACKS = id -> id % 3 == 1;
    static final HexFormat HEX = HexFormat.of();

    public static void main(String[] args) throws Exception {
        List<Outbound> records = new ArrayList<>();
        try (InputStream in = new GZIPInputStream(Files.newInputStream(Path.of(args[0])))) {
            for (String line : new String(in.readAllBytes(), StandardCharsets.UTF_8).split("\n")) {
                if (line.isEmpty()) {
                    continue;
                }
                String text = line.substring(0, line.indexOf('\t'));
                Outbound p = (Outbound) new Parser(text).value(Outbound.class);
                if (!text(p).equals(text)) {
                    throw new IllegalStateException("parsed " + text + " as " + text(p));
                }
                records.add(p);
            }
        }
        records.addAll(customOnly());
        Set<String> written = new LinkedHashSet<>();
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        for (Outbound p : records) {
            List<Outbound> all = new ArrayList<>();
            all.add(p);
            Outbound s = served(p);
            if (s != null) {
                all.add(s);
            }
            if (p instanceof Outbound.FriendList l) {
                all.addAll(l.friends());
            }
            for (Outbound q : all) {
                String line = line(q);
                if (written.add(line)) {
                    out.print(line);
                    out.print('\n');
                }
            }
        }
        out.flush();
    }

    static String line(Outbound p) {
        StringBuilder b = new StringBuilder(text(p)).append('\t').append(HostedGenerator.interestOf(p));
        byte[] whole = null;
        String wholeText = null;
        for (int interests : INTERESTS) {
            String sent;
            try {
                Outbox o = new Outbox();
                o.plain(Codecs.Framing.CUSTOM, HostedGenerator.of(interests));
                o.send(p);
                byte[] taken = o.take();
                sent = taken.length == 0 ? "-" : HEX.formatHex(taken);
                if (interests == HostedGenerator.ALL) {
                    whole = taken;
                }
            } catch (RuntimeException e) {
                sent = thrown(e);
                if (interests == HostedGenerator.ALL) {
                    wholeText = sent;
                }
            }
            b.append('\t').append(sent);
        }
        b.append('\t');
        if (whole == null) {
            b.append(wholeText);
        } else {
            try {
                List<String> facts = new ArrayList<>();
                for (HostedFacts.Frame f : HostedFacts.frames(whole)) {
                    facts.add(HostedFacts.hosted(f));
                }
                b.append(text(facts));
            } catch (RuntimeException e) {
                b.append(thrown(e));
            }
        }
        b.append('\t');
        try {
            Outbox o = new Outbox();
            o.send(p);
            boolean notes = switch (p) {
                case Outbound.TradeItems t -> t.notes();
                case Outbound.TradeConfirm t -> t.theirNotes();
                case Outbound.DuelOpponentItems d -> d.notes();
                case Outbound.DuelConfirm d -> d.notes();
                default -> false;
            };
            HostedFacts.Reading at = new HostedFacts.Reading(STACKS, notes);
            List<String> facts = new ArrayList<>();
            for (HostedFacts.Frame f : HostedFacts.frames(o.take())) {
                facts.addAll(HostedFacts.custom(f, at));
            }
            b.append(text(facts));
        } catch (RuntimeException e) {
            b.append(thrown(e));
        }
        return b.toString();
    }

    static String thrown(RuntimeException e) {
        return "!" + e.getClass().getName();
    }

    /** {@code HostedGeneratorTest.served}: {@code p} as the server makes it; null where that is {@code p} or none. */
    static Outbound served(Outbound p) {
        Outbound s = switch (p) {
            case Outbound.Inventory i -> new Outbound.Inventory(i.items().stream().map(HostedRecordVectors::shown).toList());
            case Outbound.InventoryAfterWithdraw w -> new Outbound.InventoryAfterWithdraw(
                    new Outbound.Inventory(w.inventory().items().stream().map(HostedRecordVectors::shown).toList()));
            case Outbound.InventoryUpdateItem u -> u.item().id() == 0 && u.item().amount() == 0 ? u
                    : new Outbound.InventoryUpdateItem(u.slot(), shown(u.item()));
            case Outbound.TradeConfirm t when t.theirNotes() != t.myNotes() -> null;
            case Outbound.SleepFatigue f -> new Outbound.SleepFatigue(f.serverFatigue(),
                    fastrsc.server.player.Sleep.fatigueBytes(f.serverFatigue()));
            default -> p;
        };
        return s == null || text(s).equals(text(p)) ? null : s;
    }

    static Outbound.Shown shown(Outbound.Shown s) {
        int id = s.id() & 0x7FFF;
        boolean sent = STACKS.test(id) || s.noted();
        return new Outbound.Shown(id, sent ? Math.max(s.amount(), 1) : 0, s.noted(), s.wielded());
    }

    /** {@code HostedGeneratorTest.customOnly}: the custom client's own records, and the built packets a seat is sent. */
    static List<Outbound> customOnly() {
        List<Outbound> out = new ArrayList<>();
        String[] names = {"", "Zezima", "naïve €", "y".repeat(300)};
        for (boolean b : new boolean[] {false, true}) {
            out.add(new Outbound.OnBlackHole(b));
            out.add(new Outbound.ExperienceToggle(b));
        }
        for (int v : new int[] {0, 1, 3, 255}) {
            out.add(new Outbound.CombatStyle(v));
            out.add(new Outbound.ExpShared(v * 257));
        }
        for (int v : new int[] {0, 1, 31, 32, 600, 41942}) {
            out.add(new Outbound.SystemUpdate(v, v * 50 / 32));
        }
        out.add(new Outbound.AuctionClear());
        out.add(new Outbound.AuctionChunk(List.of()));
        out.add(new Outbound.AuctionChunk(List.of(new Outbound.AuctionListing(7, 10, 5000, 3, true, "Zezima", 48),
                new Outbound.AuctionListing(-1, 1277, 1, Integer.MAX_VALUE, false, "naïve €", 0))));
        for (String n : names) {
            out.add(new Outbound.PartyInvitation(n, "The " + n));
            out.add(new Outbound.ClanInvitation(n, "Clan " + n));
            out.add(new Outbound.IgnoreRenamed(n, "Old", true));
            out.add(new Outbound.IgnoreRenamed("New", n, false));
            out.add(new Outbound.KillAnnouncement(n, "Bob", 3));
        }
        out.add(new Outbound.PartyLeave());
        out.add(new Outbound.ClanLeave());
        out.add(new Outbound.PartyInfo("Zezima", true, List.of()));
        out.add(new Outbound.PartyInfo("Bob", false, List.of(new Outbound.PartyRow("Bob", 1, true, 10, 12, 30, 0, 0, 1, 2, 0, 1, 1234L),
                new Outbound.PartyRow("naïve €", 0, false, 255, 255, 126, 1, 1, 0, 2, 1, 0, -1L))));
        out.add(new Outbound.PartySettings(0, 1, 2, true, false));
        out.add(new Outbound.PartyList(List.of()));
        out.add(new Outbound.PartyList(List.of(new Outbound.PartyListed(3, 2, 1, 40), new Outbound.PartyListed(65535, 255, 0, -1))));
        out.add(new Outbound.ClanInfo("Clan", "CL", "Zezima", true, List.of()));
        out.add(new Outbound.ClanInfo("Clan", "", "Bob", false, List.of(new Outbound.ClanRow("Bob", 1, true),
                new Outbound.ClanRow("naïve €", 0, false))));
        out.add(new Outbound.ClanSettings(2, 1, 0, false, true));
        out.add(new Outbound.ClanList(List.of(new Outbound.ClanListed(1, "Clan", "CL", 5, 1, 100),
                new Outbound.ClanListed(2, "", "", 0, 0, 0))));
        for (int[] k : new int[][] {{0, -1, 0}, {1234, 51, 7}, {Integer.MAX_VALUE, 0, -1}}) {
            out.add(new Outbound.NpcKills(k[0], k[1], k[2]));
        }
        for (long v : new long[] {0, 1, Long.MAX_VALUE, -1}) {
            out.add(new Outbound.OpenPkPoints(v));
        }
        out.add(new Outbound.UnlockedAppearances(new boolean[0]));
        out.add(new Outbound.UnlockedAppearances(new boolean[] {true, false, true, true, false, false, true, false, true}));
        out.add(new Outbound.Equipment(0, List.of()));
        out.add(new Outbound.Equipment(3, List.of(new int[] {0, 1277, 0}, new int[] {4, 10, 500}, new int[] {12, 13, 1})));
        out.add(new Outbound.EquipmentUpdate(4, 0xFFFF, 0));
        out.add(new Outbound.EquipmentUpdate(4, 1277, 0));
        out.add(new Outbound.EquipmentUpdate(13, 10, 1_000_000));
        List<Outbound.Shown> pack = new ArrayList<>();
        List<Outbound.Shown> worn = new ArrayList<>();
        for (int i = 0; i < 30; i++) {
            pack.add(i % 4 == 0 ? null : i % 4 == 1 ? new Outbound.Shown(10, 25 + i, false, false)
                    : i % 4 == 2 ? new Outbound.Shown(1277, 0, false, false) : new Outbound.Shown(546, 3, true, false));
        }
        for (int i = 0; i < 14; i++) {
            worn.add(i % 3 == 0 ? null : i % 3 == 1 ? new Outbound.Shown(1277, 0, false, true) : new Outbound.Shown(10, 7, false, true));
        }
        out.add(new Outbound.BankPreset(0, pack, worn));
        out.add(new Outbound.BankPreset(1, Collections.nCopies(30, null), Collections.nCopies(14, null)));
        out.add(new Outbound.InventoryAfterWithdraw(new Outbound.Inventory(List.of(new Outbound.Shown(10, 5, false, false),
                new Outbound.Shown(1277, 0, false, true)))));
        List<Outbound.Offered> theirs = List.of(new Outbound.Offered(10, 100, false), new Outbound.Offered(546, 2, true));
        List<Outbound.Offered> mine = List.of(new Outbound.Offered(1277, 1, false));
        out.add(new Outbound.TradeItems(theirs, mine, true));
        out.add(new Outbound.TradeConfirm("Bob", theirs, true, mine, true));
        out.add(new Outbound.DuelOpponentItems(theirs, true));
        out.add(new Outbound.DuelConfirm("Bob", theirs, mine, true, new boolean[] {true, false, false, true}));
        out.add(new Outbound.Built(59, new byte[0]));
        out.add(new Outbound.Built(83, new byte[0]));
        out.add(new Outbound.Built(117, new byte[] {1, 2, 3, (byte) 0xFF}));
        out.add(new Outbound.Built(117, new byte[0]));
        for (int op : new int[] {137, 194, 203, 224, 232, 252}) {
            out.add(new Outbound.Built(op, new byte[0]));
        }
        out.add(new Outbound.Built(36, new byte[] {1, 2, (byte) -3}));
        out.add(new Outbound.Built(36, new byte[] {0, (byte) -16, 15}));
        out.add(new Outbound.Built(135, new byte[] {1}));
        out.add(new Outbound.Built(135, new byte[] {0}));
        out.add(new Outbound.Built(133, new byte[] {6, 0}));
        out.add(new Outbound.Built(133, new byte[] {6, 1, 0, 40, 1, 2, 9, 1}));
        out.add(new Outbound.Built(133, new byte[] {6, 1, (byte) 0xFF, (byte) 0xFF, 0, 0, 0, 0}));
        out.add(new Outbound.Built(133, new byte[] {6, 2}));
        out.add(new Outbound.Built(136, new byte[] {0, 0}));
        ByteArrayOutputStream online = new ByteArrayOutputStream();
        online.writeBytes(new byte[] {0, 3});
        for (String[] p : new String[][] {{"Alice", "Lumbridge"}, {"naïve €", ""}}) {
            online.writeBytes((p[0] + "\n").getBytes(StandardCharsets.UTF_8));
            online.writeBytes(new byte[] {0, 0, 0, 2});
            online.writeBytes((p[1] + "\n").getBytes(StandardCharsets.UTF_8));
        }
        out.add(new Outbound.Built(136, online.toByteArray()));
        // The built packets' edges: a trawler and an online list cut short, a recovery screen's payload.
        out.add(new Outbound.Built(133, new byte[] {6}));
        out.add(new Outbound.Built(133, new byte[] {6, 1, 0, 40}));
        out.add(new Outbound.Built(136, new byte[] {0}));
        out.add(new Outbound.Built(136, new byte[] {0, 1, 'A', '\n', 0, 0}));
        out.add(new Outbound.Built(136, new byte[] {0, 1, 'A'}));
        return out;
    }

    /** {@code ProtocolVectors.text}: a value's text. */
    static String text(Object v) {
        StringBuilder out = new StringBuilder();
        text(out, v);
        return out.toString();
    }

    static void text(StringBuilder out, Object v) {
        if (v == null) {
            out.append("null");
        } else if (v instanceof String s) {
            out.append(quote(s));
        } else if (v instanceof byte[] b) {
            out.append('x').append(HEX.formatHex(b));
        } else if (v.getClass().isArray()) {
            out.append('[');
            for (int i = 0, n = Array.getLength(v); i < n; i++) {
                if (i > 0) {
                    out.append(',');
                }
                text(out, Array.get(v, i));
            }
            out.append(']');
        } else if (v instanceof List<?> l) {
            out.append('[');
            for (int i = 0; i < l.size(); i++) {
                if (i > 0) {
                    out.append(',');
                }
                text(out, l.get(i));
            }
            out.append(']');
        } else if (v instanceof Record r) {
            out.append(r.getClass().getSimpleName()).append('(');
            RecordComponent[] cs = r.getClass().getRecordComponents();
            for (int i = 0; i < cs.length; i++) {
                if (i > 0) {
                    out.append(',');
                }
                try {
                    text(out, cs[i].getAccessor().invoke(r));
                } catch (ReflectiveOperationException e) {
                    throw new IllegalStateException(e);
                }
            }
            out.append(')');
        } else if (v instanceof Integer || v instanceof Long || v instanceof Boolean || v instanceof Byte || v instanceof Short) {
            out.append(v);
        } else {
            throw new IllegalArgumentException("no text for a " + v.getClass());
        }
    }

    /** {@code ProtocolVectors.quote}. */
    static String quote(String s) {
        StringBuilder out = new StringBuilder(s.length() + 2).append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '"' || c == '\\') {
                out.append('\\').append(c);
            } else if (c < 0x20 || c > 0x7e) {
                out.append(String.format("\\u%04x", (int) c));
            } else {
                out.append(c);
            }
        }
        return out.append('"').toString();
    }

    /** A value's text read back into the type a record's component has. */
    static final class Parser {
        private final String s;
        private int at;

        Parser(String s) {
            this.s = s;
        }

        Object value(Type type) throws ReflectiveOperationException {
            if (s.startsWith("null", at)) {
                at += 4;
                return null;
            }
            Class<?> raw = type instanceof ParameterizedType p ? (Class<?>) p.getRawType() : (Class<?>) type;
            if (raw == int.class || raw == Integer.class) {
                return (int) number();
            }
            if (raw == long.class || raw == Long.class) {
                return number();
            }
            if (raw == boolean.class || raw == Boolean.class) {
                if (s.startsWith("true", at)) {
                    at += 4;
                    return true;
                }
                expect("false");
                return false;
            }
            if (raw == String.class) {
                return string();
            }
            if (raw == byte[].class) {
                expect("x");
                int from = at;
                while (at < s.length() && Character.digit(s.charAt(at), 16) >= 0) {
                    at++;
                }
                return HEX.parseHex(s, from, at);
            }
            if (raw.isArray()) {
                List<Object> items = list(raw.getComponentType());
                Object a = Array.newInstance(raw.getComponentType(), items.size());
                for (int i = 0; i < items.size(); i++) {
                    Array.set(a, i, items.get(i));
                }
                return a;
            }
            if (raw == List.class) {
                return list(((ParameterizedType) type).getActualTypeArguments()[0]);
            }
            int open = s.indexOf('(', at);
            String name = s.substring(at, open);
            at = open + 1;
            Class<?> record = record(name);
            RecordComponent[] cs = record.getRecordComponents();
            Object[] values = new Object[cs.length];
            Class<?>[] types = new Class<?>[cs.length];
            for (int i = 0; i < cs.length; i++) {
                if (i > 0) {
                    expect(",");
                }
                values[i] = value(cs[i].getGenericType());
                types[i] = cs[i].getType();
            }
            expect(")");
            Constructor<?> c = record.getDeclaredConstructor(types);
            c.setAccessible(true);
            return c.newInstance(values);
        }

        private static Class<?> record(String name) {
            for (Class<?> c : Outbound.class.getDeclaredClasses()) {
                if (c.getSimpleName().equals(name)) {
                    return c;
                }
            }
            throw new IllegalArgumentException("no record " + name);
        }

        private List<Object> list(Type item) throws ReflectiveOperationException {
            expect("[");
            List<Object> out = new ArrayList<>();
            if (s.charAt(at) == ']') {
                at++;
                return out;
            }
            while (true) {
                out.add(value(item));
                if (s.charAt(at) == ']') {
                    at++;
                    return out;
                }
                expect(",");
            }
        }

        private long number() {
            int from = at;
            if (s.charAt(at) == '-') {
                at++;
            }
            while (at < s.length() && Character.isDigit(s.charAt(at))) {
                at++;
            }
            return Long.parseLong(s.substring(from, at));
        }

        private String string() {
            expect("\"");
            StringBuilder out = new StringBuilder();
            while (true) {
                char c = s.charAt(at++);
                if (c == '"') {
                    return out.toString();
                }
                if (c == '\\') {
                    char e = s.charAt(at++);
                    if (e == 'u') {
                        out.append((char) Integer.parseInt(s.substring(at, at + 4), 16));
                        at += 4;
                    } else {
                        out.append(e);
                    }
                } else {
                    out.append(c);
                }
            }
        }

        private void expect(String token) {
            if (!s.startsWith(token, at)) {
                throw new IllegalArgumentException("wanted " + token + " at " + at + " of " + s);
            }
            at += token.length();
        }
    }
}

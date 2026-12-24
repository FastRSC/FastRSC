package fastrsc.server.protocol.rev235;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.BothParsers;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.ProtocolVectors;
import fastrsc.server.protocol.Reference;
import fastrsc.testing.TestInputs;
import fastrsc.tools.authentic.Archive;
import fastrsc.tools.authentic.Packet;
import fastrsc.tools.authentic.Replay;
import java.io.BufferedWriter;
import java.io.IOException;
import java.io.OutputStreamWriter;
import java.io.UncheckedIOException;
import java.lang.reflect.Array;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.lang.reflect.RecordComponent;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.GZIPOutputStream;

/**
 * The packets {@link AuthenticRecordingsDifferentialTest} reads, as the reference reads them, for the Rust server's
 * parser to be held to (rust/server/tests/authentic.rs, {@code :rust:authenticTest}): the same sample of recordings
 * ({@code server.replays}, default 200), each real 235 client packet through {@code Payload235Parser} on a player of
 * each of the test's two flag sets, and each one-byte-length frame through {@code isPossiblyValid}.
 *
 * <p>The file holds the packets and what the reference made of them, real players' chat and names among them: it
 * stays in the build directory, and this prints only counts. Each reading is written in the terms
 * {@link BothParsers#differences} compares in, by the fastrsc record of the struct's name, so the Rust side compares
 * its own record to it as BothParsers compares the Java record: a gzipped TSV of
 * <ul>
 * <li>{@code rsa}, the modulus and private exponent of the pair the security blocks are deciphered with;
 * <li>{@code spell}, an id and the {@code Spells} constant {@code Constants.spellToEnum} gives it, for each id that
 * gives one;
 * <li>{@code record}, a record's name and its components' after {@code op};
 *  * <li>{@code packet}, an opcode, its name, the payload in hex ({@code -} for none), and the reference's
 * {@code isPossiblyValid} of the frame, {@code 1} or {@code 0}, {@code -} past a one-byte length; then a line for each
 * flag set, {@code 0} or {@code 1} and the reading: {@code threw} and the class, {@code null}, or {@code read}, the
 * struct's class, its op, the struct's own fields the record lacks ({@code -} for none), and each component's value
 * as it compares;
 * <li>last, {@code recordings}: those read, sampled, unreadable, and not 235 or without a client stream.
 * </ul>
 *
 * <p>A value as it compares: {@code null}; a number as its {@code long}; {@code true} or {@code false}; a string quoted
 * as {@link ProtocolVectors#quote} quotes it; a point {@code P(x,y)}; an array's or a list's elements in brackets, a
 * component's only where the record's is of the same kind; {@code spell} as {@code S:} and the constant's name or
 * {@code null}; {@code chosenClass} as the ordinal, -1 for null; and {@code !J} for what equals no record's value.
 *
 * <p>{@code java ... AuthenticPackets <out.tsv.gz>}, with {@code -Dreplays.root} and {@code -Dserver.referenceJar}.
 */
public final class AuthenticPackets {

    private AuthenticPackets() {}

    public static void main(String[] args) throws Exception {
        Path out = Path.of(args[0]);
        Path root = TestInputs.dir("replays.root");
        int wanted = Integer.parseInt(System.getProperty("server.replays", "200"));
        List<Archive.Entry> all = Archive.unique(Archive.entries(root));
        List<Archive.Entry> sample = new ArrayList<>();
        for (int i = 0; i < wanted && i < all.size(); i++) {
            sample.add(all.get((int) ((long) i * all.size() / Math.min(wanted, all.size()))));
        }
        Map<String, RecordComponent[]> records = new LinkedHashMap<>();
        for (Class<?> c : Inbound.class.getPermittedSubclasses()) {
            RecordComponent[] cs = c.getRecordComponents();
            if (cs.length == 0 || !cs[0].getName().equals("op")) {
                throw new IllegalStateException(c.getSimpleName() + " does not begin with its op");
            }
            records.put(c.getSimpleName(), cs);
        }
        Files.createDirectories(out.toAbsolutePath().getParent());
        RsaKeys keys = ProtocolVectors.keys();
        long packets = 0;
        int[] replays = new int[3];
        try (Reference ref = new Reference(Reference.jar());
                BufferedWriter w = new BufferedWriter(new OutputStreamWriter(new GZIPOutputStream(Files.newOutputStream(out)),
                        StandardCharsets.UTF_8))) {
            BothParsers both = new BothParsers(ref);
            both.keys(keys);
            Dump d = new Dump(ref, w, records);
            d.line("rsa", ProtocolVectors.MODULUS, ProtocolVectors.PRIVATE_EXPONENT);
            for (int id = Short.MIN_VALUE; id <= 0xFFFF; id++) {
                Object spell;
                try {
                    spell = ref.callStatic("com.openrsc.server.constants.Constants", "spellToEnum", id);
                } catch (Reference.Thrown none) {
                    continue;
                }
                if (spell != null) {
                    d.line("spell", id, ((Enum<?>) spell).name());
                }
            }
            for (Map.Entry<String, RecordComponent[]> e : records.entrySet()) {
                List<Object> fields = new ArrayList<>(List.of("record", e.getKey()));
                for (int i = 1; i < e.getValue().length; i++) {
                    fields.add(e.getValue()[i].getName());
                }
                d.line(fields.toArray());
            }
            BothParsers.Context[] contexts = {new BothParsers.Context(true, false, false, false, false, keys),
                new BothParsers.Context(true, false, true, true, true, keys)};
            Object[] players = {both.player(contexts[0]), both.player(contexts[1])};
            Object parser = ref.make("com.openrsc.server.net.rsc.parsers.impl.Payload235Parser");
            long[] counted = new long[1];
            Archive.each(sample, 2, res -> {
                if (res.replay() == null) {
                    replays[1]++;
                    return;
                }
                Replay r = res.replay();
                if (r.revision != 235 || r.client.isEmpty()) {
                    replays[2]++;
                    return;
                }
                replays[0]++;
                for (Packet p : r.client) {
                    if (p.connect() || p.scrubbed()) {
                        continue;
                    }
                    counted[0]++;
                    int length = p.payload().length + 1;
                    String valid = "-";
                    if (length < 160) {
                        String cls = "com.openrsc.server.net.rsc.parsers.impl.Payload235Parser";
                        valid = (boolean) ref.callStatic(cls, "isPossiblyValid", p.opcode(), length, 235)
                                || (boolean) ref.callStatic(cls, "isPossiblyValid", p.opcode(), length, 175) ? "1" : "0";
                    }
                    d.line("packet", p.opcode(), p.name(), ProtocolVectors.hex(p.payload()), valid);
                    for (int i = 0; i < 2; i++) {
                        d.reading(i, parser, p.opcode(), p.payload(), players[i]);
                    }
                }
            });
            d.line("recordings", replays[0], sample.size(), replays[1], replays[2]);
            packets = counted[0];
        }
        System.out.printf("%d recordings read of %d sampled (%d unreadable, %d not 235 or without a client stream), %d packets%n",
                replays[0], sample.size(), replays[1], replays[2], packets);
    }

    private record Dump(Reference ref, BufferedWriter w, Map<String, RecordComponent[]> records) {

        void line(Object... fields) {
            StringBuilder s = new StringBuilder();
            for (Object f : fields) {
                if (!s.isEmpty()) {
                    s.append('\t');
                }
                s.append(f);
            }
            try {
                w.write(s.append('\n').toString());
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }

        /** The reference's reading of the packet on the player, as BothParsers.compare takes it. */
        void reading(int context, Object parser, int opcode, byte[] payload, Object player) {
            Object struct;
            try {
                struct = Reference.call(parser, "parse", ref.packet235(opcode, payload), player);
            } catch (Reference.Thrown e) {
                line(context, "threw", e.getCause().getClass().getSimpleName());
                return;
            }
            if (struct == null) {
                line(context, "null");
                return;
            }
            List<Object> fields = new ArrayList<>(List.of(context, "read", struct.getClass().getSimpleName(),
                    String.valueOf(Reference.call(struct, "getOpcode"))));
            RecordComponent[] cs = records.getOrDefault(struct.getClass().getSimpleName().replace("Struct", ""),
                    new RecordComponent[0]);
            List<String> names = new ArrayList<>();
            for (RecordComponent rc : cs) {
                names.add(rc.getName());
            }
            List<String> lacks = new ArrayList<>();
            for (Field f : struct.getClass().getDeclaredFields()) {
                if (!Modifier.isStatic(f.getModifiers()) && !names.contains(f.getName())) {
                    lacks.add(f.getName());
                }
            }
            fields.add(lacks.isEmpty() ? "-" : String.join(",", lacks));
            for (int i = 1; i < cs.length; i++) {
                fields.add(component(struct, cs[i]));
            }
            line(fields.toArray());
        }

        /** The struct's field of the component's name, as BothParsers.same compares it to the component. */
        String component(Object struct, RecordComponent rc) {
            Object theirs;
            try {
                theirs = Reference.get(struct, rc.getName());
            } catch (IllegalArgumentException noField) {
                return "!J";
            }
            if (rc.getName().equals("spell")) {
                return "S:" + (theirs == null ? "null" : ((Enum<?>) theirs).name());
            }
            if (rc.getName().equals("chosenClass")) {
                return theirs == null ? "-1" : String.valueOf(((Enum<?>) theirs).ordinal());
            }
            if (theirs != null && (theirs.getClass().isArray() != rc.getType().isArray()
                    || theirs instanceof List<?> != List.class.isAssignableFrom(rc.getType()))) {
                return "!J";
            }
            StringBuilder s = new StringBuilder();
            value(s, theirs);
            return s.toString();
        }

        void value(StringBuilder s, Object v) {
            if (v == null) {
                s.append("null");
            } else if (v.getClass().getName().equals("com.openrsc.server.model.Point")) {
                s.append("P(").append(Reference.call(v, "getX")).append(',').append(Reference.call(v, "getY")).append(')');
            } else if (v instanceof Number n) {
                s.append(n.longValue());
            } else if (v instanceof Boolean b) {
                s.append(b);
            } else if (v instanceof String t) {
                s.append(ProtocolVectors.quote(t));
            } else if (v.getClass().isArray() || v instanceof List<?>) {
                List<?> l = v instanceof List<?> list ? list : arrayList(v);
                s.append('[');
                for (int i = 0; i < l.size(); i++) {
                    if (i > 0) {
                        s.append(',');
                    }
                    value(s, l.get(i));
                }
                s.append(']');
            } else {
                s.append("!J");
            }
        }

        private static List<Object> arrayList(Object array) {
            List<Object> out = new ArrayList<>();
            for (int i = 0; i < Array.getLength(array); i++) {
                out.add(Array.get(array, i));
            }
            return out;
        }
    }
}

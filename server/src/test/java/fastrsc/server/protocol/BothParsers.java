package fastrsc.server.protocol;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.protocol.rev203.Parser;
import fastrsc.server.protocol.rev203.Revision;
import java.lang.reflect.Array;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.lang.reflect.RecordComponent;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.stream.Collectors;

/**
 * One client packet through a reference parser ({@code PayloadCustomParser}, {@code Payload235Parser} or one of 196 to
 * 203) and through fastrsc's parser of the same family: equal when both parse to null, both throw, or fastrsc's record
 * holds the struct's op and every one of its fields under the same name; else what differs.
 */
public final class BothParsers {

    public enum Family { CUSTOM, REV235 }

    public enum Kind { EQUAL, BOTH_THREW, DIFFERENT }

    /** One difference: {@code what} names the field or the outcome, {@code values} what each side holds. */
    public record Difference(String what, String values) {}

    public record Outcome(Kind kind, List<Difference> differences) {
        /** The differences without their values, for packets whose fields may hold chat or names. */
        public String named() {
            return differences.stream().map(Difference::what).collect(Collectors.joining("; "));
        }

        public String detailed() {
            return differences.stream().map(d -> d.what() + ": " + d.values()).collect(Collectors.joining("; "));
        }
    }

    /** The parse context the reference player's state and flags make. */
    public record Context(boolean loggedIn, boolean duelDeclinable, boolean wantBankNotes, boolean wantDropX, boolean wantEquipmentTab,
            RsaKeys keys) implements ParseContext {
        public byte[] decryptRsa(byte[] block) {
            return keys.decrypt(block);
        }
    }

    private static final Outcome EQUAL = new Outcome(Kind.EQUAL, List.of());
    private static final Outcome BOTH_THREW = new Outcome(Kind.BOTH_THREW, List.of());

    private final Reference ref;
    private final Object parser235;
    private final Object parserCustom;
    private final Map<Revision, Object> legacy = new EnumMap<>(Revision.class);

    public BothParsers(Reference ref) {
        this.ref = ref;
        this.parser235 = ref.make("com.openrsc.server.net.rsc.parsers.impl.Payload235Parser");
        this.parserCustom = ref.make("com.openrsc.server.net.rsc.parsers.impl.PayloadCustomParser");
    }

    /** {@code Crypto}'s pair, which the reference's security packets decrypt with. */
    public void keys(RsaKeys keys) {
        Class<?> crypto = ref.type("com.openrsc.server.net.rsc.Crypto");
        Reference.setStatic(crypto, "publicKey", keys.publicKey());
        Reference.setStatic(crypto, "privateKey", keys.privateKey());
    }

    /** A reference player in the context's state, with the context's world flags. */
    public Object player(Context c) {
        Object player = ref.player(c.loggedIn(), c.wantBankNotes(), c.wantDropX(), c.wantEquipmentTab());
        if (c.duelDeclinable()) {
            Object duel = Reference.get(player, "duel");
            Reference.set(duel, "duelRecipient", ref.player(true, false, false, false));
            Reference.set(duel, "duelActive", true);
        }
        return player;
    }

    /** A packet of a family from 196 to 203, framed as the authentic decoder hands it on; fastrsc's parser never throws. */
    public Outcome compareLegacy(Revision r, int op, byte[] p, Object player) {
        Object parser = legacy.computeIfAbsent(r, k -> ref.make("com.openrsc.server.net.rsc.parsers.impl.Payload" + k.name().substring(1) + "Parser"));
        Object theirs;
        try {
            theirs = Reference.call(parser, "parse", ref.packet235(op, p), player);
        } catch (Reference.Thrown e) {
            Inbound mine = Parser.parse(r, op, p);
            return different("the reference threw " + e.getCause().getClass().getSimpleName() + ", fastrsc read " + describe(mine),
                    e.getMessage() + " vs " + mine);
        }
        Inbound mine = Parser.parse(r, op, p);
        if (theirs == null || mine == null) {
            return theirs == null && mine == null ? EQUAL
                    : different("the reference read " + describe(theirs) + ", fastrsc " + describe(mine), String.valueOf(mine));
        }
        List<Difference> d = differences(theirs, mine);
        return d.isEmpty() ? EQUAL : new Outcome(Kind.DIFFERENT, d);
    }

    public Outcome compare(Family family, int op, byte[] p, Object player, Context c) {
        Object theirs;
        RuntimeException theirError = null;
        try {
            theirs = family == Family.REV235
                    ? Reference.call(parser235, "parse", ref.packet235(op, p), player)
                    : Reference.call(parserCustom, "parse", ref.packetCustom(op, p), player);
        } catch (Reference.Thrown e) {
            theirs = null;
            theirError = e;
        }
        Inbound mine;
        RuntimeException myError = null;
        try {
            mine = family == Family.REV235
                    ? fastrsc.server.protocol.rev235.Parser.parse(op, p, p.length + 1 < 160 ? p.length + 1 : p.length, c)
                    : fastrsc.server.protocol.custom.Parser.parse(op, p, p.length, c);
        } catch (RuntimeException e) {
            mine = null;
            myError = e;
        }
        if (theirError != null || myError != null) {
            if (theirError != null && myError != null) {
                return BOTH_THREW;
            }
            return theirError != null
                    ? different("the reference threw " + theirError.getCause().getClass().getSimpleName() + ", fastrsc read "
                            + describe(mine), theirError.getMessage() + " vs " + mine)
                    : different("fastrsc threw " + myError.getClass().getSimpleName() + ", the reference read " + describe(theirs),
                            String.valueOf(myError.getMessage()));
        }
        if (theirs == null || mine == null) {
            return theirs == null && mine == null ? EQUAL
                    : different("the reference read " + describe(theirs) + ", fastrsc " + describe(mine), String.valueOf(mine));
        }
        List<Difference> d = differences(theirs, mine);
        return d.isEmpty() ? EQUAL : new Outcome(Kind.DIFFERENT, d);
    }

    /** The struct's op, record and fields against the record's components of the same names. */
    public List<Difference> differences(Object struct, Inbound mine) {
        List<Difference> d = new ArrayList<>();
        String theirOp = String.valueOf(Reference.call(struct, "getOpcode"));
        if (!theirOp.equals(mine.op().name())) {
            d.add(new Difference("op", theirOp + " vs " + mine.op()));
        }
        String expected = struct.getClass().getSimpleName().replace("Struct", "");
        if (!expected.equals(mine.getClass().getSimpleName())) {
            d.add(new Difference("record", struct.getClass().getSimpleName() + " vs " + mine.getClass().getSimpleName()));
            return d;
        }
        Set<String> components = new HashSet<>();
        for (RecordComponent rc : mine.getClass().getRecordComponents()) {
            if (rc.getName().equals("op")) {
                continue;
            }
            components.add(rc.getName());
            Object value;
            try {
                value = rc.getAccessor().invoke(mine);
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
            compare(rc.getName(), Reference.get(struct, rc.getName()), value, d);
        }
        for (Field f : struct.getClass().getDeclaredFields()) {
            if (!Modifier.isStatic(f.getModifiers()) && !components.contains(f.getName())) {
                d.add(new Difference(f.getName(), "a struct field the record lacks"));
            }
        }
        return d;
    }

    private void compare(String field, Object theirs, Object mine, List<Difference> d) {
        if (!same(field, theirs, mine)) {
            d.add(new Difference(field, show(theirs) + " vs " + show(mine)));
        }
    }

    private boolean same(String field, Object theirs, Object mine) {
        if (field.equals("spell")) {
            // The record keeps the id as sent, the struct Constants.spellToEnum of it; a retro book's spell is its name.
            int id = (Integer) mine;
            if (id >= Inbound.Spell.RETRO && id < Inbound.Spell.RETRO + Inbound.Spell.RETRO_SPELLS.size()) {
                return theirs != null && ((Enum<?>) theirs).name().equals(Inbound.Spell.RETRO_SPELLS.get(id - Inbound.Spell.RETRO));
            }
            return theirs == ref.callStatic("com.openrsc.server.constants.Constants", "spellToEnum", mine);
        }
        if (field.equals("chosenClass")) {
            return theirs == null ? Objects.equals(mine, -1) : Objects.equals(((Enum<?>) theirs).ordinal(), mine);
        }
        if (theirs == null || mine == null) {
            return theirs == null && mine == null;
        }
        if (theirs.getClass().getName().equals("com.openrsc.server.model.Point")) {
            return mine instanceof Inbound.Point pt && pt.x() == (int) Reference.call(theirs, "getX") && pt.y() == (int) Reference.call(theirs, "getY");
        }
        if (theirs instanceof Number a && mine instanceof Number b) {
            return a.longValue() == b.longValue();
        }
        if (theirs.getClass().isArray() && mine.getClass().isArray()) {
            int n = Array.getLength(theirs);
            if (n != Array.getLength(mine)) {
                return false;
            }
            for (int i = 0; i < n; i++) {
                if (!same(field + "[]", Array.get(theirs, i), Array.get(mine, i))) {
                    return false;
                }
            }
            return true;
        }
        if (theirs instanceof List<?> a && mine instanceof List<?> b) {
            if (a.size() != b.size()) {
                return false;
            }
            for (int i = 0; i < a.size(); i++) {
                if (!same(field + "[]", a.get(i), b.get(i))) {
                    return false;
                }
            }
            return true;
        }
        return theirs.equals(mine);
    }

    private static Outcome different(String what, String values) {
        return new Outcome(Kind.DIFFERENT, List.of(new Difference(what, values)));
    }

    private static String show(Object o) {
        if (o != null && o.getClass().isArray()) {
            StringBuilder s = new StringBuilder("[");
            for (int i = 0; i < Array.getLength(o); i++) {
                s.append(i == 0 ? "" : ", ").append(show(Array.get(o, i)));
            }
            return s.append(']').toString();
        }
        return String.valueOf(o);
    }

    private static String describe(Object o) {
        return o == null ? "null" : o.getClass().getSimpleName();
    }
}

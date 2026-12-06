package fastrsc.backbone.admin;

import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Predicate;

/**
 * A staff list's orders, a page at a time: the columns it sorts by, each its SQL keys from the list's own fixed set (no
 * request text reaches the SQL), and its unique tiebreak. A page's cursor names its order and holds its last row's keys,
 * so the next page starts exactly after that row: no row repeated or skipped, ties included. Reversed, every key turns
 * round, the tiebreak too, so the whole order is the other way round.
 *
 * <p>An empty value (SQL null) is last in its column's first way and first reversed: a key that may be null is taken as
 * whether it is, then its value.
 */
public final class Order {

    private Order() {}

    /** A key's type: how its cursor value is read, written and bound. */
    public enum Type {
        LONG("0"),
        TEXT("''"),
        BOOL("false"),
        /** A {@code timestamptz}, its cursor value the epoch microseconds. */
        TIME("timestamptz 'epoch'"),
        /** An {@code inet}, its cursor value its text. */
        INET("'0.0.0.0'::inet");

        private final String zero;

        Type(String zero) {
            this.zero = zero;
        }
    }

    /** One SQL expression a list sorts by; {@code nullable} where it may be null. */
    public record Key(String sql, Type type, boolean nullable) {}

    public static Key key(String sql, Type type) {
        return new Key(sql, type, false);
    }

    public static Key orEmpty(String sql, Type type) {
        return new Key(sql, type, true);
    }

    /**
     * A column of a list: its name as the pages ask for it, whether its first way is the most first (a count, a time)
     * rather than the lowest (a name, a number), and its keys, a nullable one taken as two that are not.
     */
    public record Column(String name, boolean firstDesc, List<Key> keys) {

        public Column {
            List<Key> out = new ArrayList<>();
            for (Key k : keys) {
                if (k.nullable()) {
                    out.add(key("(" + k.sql() + (firstDesc ? ") IS NOT NULL" : ") IS NULL"), Type.BOOL));
                    out.add(key("coalesce(" + k.sql() + ", " + k.type().zero + ")", k.type()));
                } else {
                    out.add(k);
                }
            }
            keys = List.copyOf(out);
        }
    }

    public static Column column(String name, boolean firstDesc, Key... keys) {
        return new Column(name, firstDesc, List.of(keys));
    }

    /** A list's columns, its unique tiebreak and its order until one is asked for: {@code first}'s first way. */
    public record Columns(Map<String, Column> columns, List<Key> tiebreak, String first) {

        public static Columns of(String first, List<Key> tiebreak, Column... columns) {
            Map<String, Column> m = new LinkedHashMap<>();
            for (Column c : columns) {
                m.put(c.name(), c);
            }
            if (!m.containsKey(first)) {
                throw new IllegalArgumentException("no column " + first);
            }
            return new Columns(Map.copyOf(m), List.copyOf(tiebreak), first);
        }

        /** The order asked for: {@code sort}'s column, {@link #first} where none is named, its first way unless {@code desc} says. */
        public Sorted pick(String sort, Boolean desc) {
            return pick(sort, desc, name -> true);
        }

        /**
         * {@link #pick(String, Boolean)} among the columns {@code shown} allows; any other refused ({@link
         * Accounts.Refusal#RULES}), naming those it may be.
         */
        public Sorted pick(String sort, Boolean desc, Predicate<String> shown) {
            Column c = columns.get(sort == null ? first : sort);
            if (c == null || !shown.test(c.name())) {
                throw new Accounts.Refused(Accounts.Refusal.RULES, "sort is one of " + String.join(", ",
                        columns.keySet().stream().filter(shown).sorted().toList()));
            }
            return new Sorted(c, desc == null ? c.firstDesc() : desc, tiebreak);
        }

        /** The column names, for a check that each is served. */
        public Set<String> names() {
            return columns.keySet();
        }
    }

    /** An order: a column, which way, and the list's tiebreak after it. */
    public record Sorted(Column column, boolean desc, List<Key> tiebreak) {

        public List<Key> keys() {
            List<Key> out = new ArrayList<>(column.keys());
            out.addAll(tiebreak);
            return out;
        }

        /** The keys as select-list items, each led by a comma, to be read back by {@link #read}. */
        public String select() {
            StringBuilder b = new StringBuilder();
            for (Key k : keys()) {
                b.append(", ").append(k.type() == Type.TIME ? "(extract(epoch FROM " + k.sql() + ") * 1000000)::bigint"
                        : k.type() == Type.INET ? "host(" + k.sql() + ")" : k.sql());
            }
            return b.toString();
        }

        /** {@code ORDER BY} the keys, each this order's way, led by a space. */
        public String orderBy() {
            List<String> parts = new ArrayList<>();
            for (Key k : keys()) {
                parts.add(k.sql() + (desc ? " DESC" : ""));
            }
            return " ORDER BY " + String.join(", ", parts);
        }

        /** The condition of the rows after a cursor's: its values bound in order by {@link #bind}. */
        public String after() {
            List<String> left = new ArrayList<>();
            List<String> right = new ArrayList<>();
            for (Key k : keys()) {
                left.add(k.sql());
                right.add(switch (k.type()) {
                    case TIME -> "timestamptz 'epoch' + ? * interval '1 microsecond'";
                    case INET -> "?::inet";
                    default -> "?";
                });
            }
            return "(" + String.join(", ", left) + ") " + (desc ? "<" : ">") + " (" + String.join(", ", right) + ")";
        }

        /** Binds a cursor's values from parameter {@code k}; the next parameter's index. */
        public int bind(PreparedStatement p, int k, Object[] values) throws SQLException {
            List<Key> keys = keys();
            for (int i = 0; i < keys.size(); i++) {
                switch (keys.get(i).type()) {
                    case LONG, TIME -> p.setLong(k++, (Long) values[i]);
                    case BOOL -> p.setBoolean(k++, (Boolean) values[i]);
                    case TEXT, INET -> p.setString(k++, (String) values[i]);
                }
            }
            return k;
        }

        /** A row's key values, selected by {@link #select} from column {@code first} on. */
        public Object[] read(ResultSet rs, int first) throws SQLException {
            List<Key> keys = keys();
            Object[] out = new Object[keys.size()];
            for (int i = 0; i < out.length; i++) {
                out[i] = switch (keys.get(i).type()) {
                    case LONG, TIME -> rs.getLong(first + i);
                    case BOOL -> rs.getBoolean(first + i);
                    case TEXT, INET -> rs.getString(first + i);
                };
            }
            return out;
        }

        /** The cursor after the row whose key values are {@code values}. */
        public String cursor(Object[] values) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("sort", column.name());
            o.put("desc", desc);
            o.put("after", List.of(values));
            return Json.write(o);
        }

        /**
         * The key values a cursor holds; refused ({@link Accounts.Refusal#RULES}) for one that does not read, or that a
         * page of another order gave.
         */
        public Object[] open(String cursor) {
            Object read;
            try {
                read = Json.read(cursor);
            } catch (Json.Malformed e) {
                throw notACursor();
            }
            if (!(read instanceof Map<?, ?> m) || !column.name().equals(m.get("sort")) || !Boolean.valueOf(desc).equals(m.get("desc"))
                    || !(m.get("after") instanceof List<?> after)) {
                throw notACursor();
            }
            List<Key> keys = keys();
            if (after.size() != keys.size()) {
                throw notACursor();
            }
            Object[] out = new Object[keys.size()];
            for (int i = 0; i < out.length; i++) {
                Object v = after.get(i);
                boolean fits = switch (keys.get(i).type()) {
                    case LONG, TIME -> v instanceof Long;
                    case BOOL -> v instanceof Boolean;
                    case TEXT, INET -> v instanceof String;
                };
                if (!fits) {
                    throw notACursor();
                }
                out[i] = v;
            }
            return out;
        }

        private static Accounts.Refused notACursor() {
            return new Accounts.Refused(Accounts.Refusal.RULES, "not a cursor");
        }
    }
}

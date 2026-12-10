package fastrsc.map;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import java.util.RandomAccess;
import openrsc.livemap.live.WorldWire;
import org.jspecify.annotations.Nullable;

/**
 * A row of {@link WorldWire#COLUMNS} held flat: its numbers in one {@code long[]}, which columns hold a value in one
 * bitmask, and its four string columns' strings apart; read as the list of boxed values it stands for, or a column at a
 * time without boxing ({@link #num}, {@link #has}, {@link #str}). A string column holds a {@code String}, every other a
 * {@code Long}, as the feed's rows do. One that is {@link #freeze frozen} (the world's) cannot be changed.
 */
final class Row extends AbstractList<@Nullable Object> implements RandomAccess {

    static final int WIDTH = WorldWire.COLUMNS.size();

    /** Each column's place among the string columns; -1 for a number's. */
    private static final int[] STRING_AT = new int[WIDTH];

    private static final int STRINGS;

    static {
        Arrays.fill(STRING_AT, -1);
        int n = 0;
        for (int col : new int[] {WorldWire.NAME, WorldWire.LOOK, WorldWire.MSG, WorldWire.WORN}) {
            STRING_AT[col] = n++;
        }
        STRINGS = n;
    }

    private final long[] v = new long[WIDTH];
    private final @Nullable String[] s = new String[STRINGS];
    /** Bit {@code col}: the column holds a value. */
    private long present;

    private int size;
    private boolean frozen;

    /** A row of {@code size} columns, every one null. */
    Row(int size) {
        if (size < 0 || size > WIDTH) {
            throw new IllegalArgumentException("a row of " + size + " columns");
        }
        this.size = size;
    }

    /** {@code row} as a row: a {@code Row}'s copy, or a list's values, each of its column's kind. */
    static Row of(List<@Nullable Object> row) {
        if (row instanceof Row r) {
            return r.copy();
        }
        Row out = new Row(row.size());
        for (int col = 0; col < row.size(); col++) {
            out.set(col, row.get(col));
        }
        return out;
    }

    /** A changeable copy. */
    Row copy() {
        Row out = new Row(size);
        System.arraycopy(v, 0, out.v, 0, WIDTH);
        System.arraycopy(s, 0, out.s, 0, STRINGS);
        out.present = present;
        return out;
    }

    /** This row, which can no longer be changed. */
    Row freeze() {
        frozen = true;
        return this;
    }

    boolean frozen() {
        return frozen;
    }

    /** Reads the row's first number and its mask: its memory asked for, ahead of its use. */
    long touch() {
        return v[0] + present;
    }

    /** Whether column {@code col} is a string's. */
    static boolean stringColumn(int col) {
        return STRING_AT[col] >= 0;
    }

    @Override
    public int size() {
        return size;
    }

    /** Whether column {@code col} holds a value; false past the row's end. */
    boolean has(int col) {
        return col < size && (present >>> col & 1) != 0;
    }

    /** The number in column {@code col}, which must hold one. */
    long num(int col) {
        if (!has(col) || STRING_AT[col] >= 0) {
            throw new IllegalStateException("column " + col + " holds no number: " + this);
        }
        return v[col];
    }

    /** The number in column {@code col} of {@code row}, which must hold one. */
    static long num(List<@Nullable Object> row, int col) {
        return row instanceof Row r ? r.num(col) : (Long) Objects.requireNonNull(row.get(col));
    }

    /** The number in column {@code col}; {@code absent} for none. */
    long num(int col, long absent) {
        return has(col) && STRING_AT[col] < 0 ? v[col] : absent;
    }

    /** The string in column {@code col}; null for none. */
    @Nullable
    String str(int col) {
        int at = STRING_AT[col];
        return at >= 0 && has(col) ? s[at] : null;
    }

    /** Whether column {@code col} holds the same here as in {@code o}, null and past the end alike. */
    boolean sameAt(Row o, int col) {
        boolean a = has(col);
        if (a != o.has(col)) {
            return false;
        }
        if (!a) {
            return true;
        }
        int at = STRING_AT[col];
        return at >= 0 ? Objects.equals(s[at], o.s[at]) : v[col] == o.v[col];
    }

    @Override
    public @Nullable Object get(int col) {
        Objects.checkIndex(col, size);
        if ((present >>> col & 1) == 0) {
            return null;
        }
        int at = STRING_AT[col];
        return at >= 0 ? s[at] : (Object) v[col];
    }

    @Override
    public @Nullable Object set(int col, @Nullable Object value) {
        if (frozen) {
            throw new UnsupportedOperationException("a frozen row");
        }
        Objects.checkIndex(col, size);
        Object was = get(col);
        int at = STRING_AT[col];
        if (value == null) {
            present &= ~(1L << col);
            if (at >= 0) {
                s[at] = null;
            }
        } else if (at >= 0) {
            if (!(value instanceof String str)) {
                throw new IllegalArgumentException("column " + col + " holds strings, not " + value);
            }
            s[at] = str;
            present |= 1L << col;
        } else {
            if (!(value instanceof Long n)) {
                throw new IllegalArgumentException("column " + col + " holds whole numbers, not " + value);
            }
            v[col] = n;
            present |= 1L << col;
        }
        return was;
    }

    /** Sets number column {@code col} to {@code n}. */
    void setNum(int col, long n) {
        if (frozen) {
            throw new UnsupportedOperationException("a frozen row");
        }
        Objects.checkIndex(col, size);
        if (STRING_AT[col] >= 0) {
            throw new IllegalArgumentException("column " + col + " holds strings");
        }
        v[col] = n;
        present |= 1L << col;
    }

    /** Clears column {@code col}. */
    void clear(int col) {
        if (frozen) {
            throw new UnsupportedOperationException("a frozen row");
        }
        Objects.checkIndex(col, size);
        present &= ~(1L << col);
        int at = STRING_AT[col];
        if (at >= 0) {
            s[at] = null;
        }
    }

    /** Copies column {@code col} of {@code from}, null past its end, into this row's. */
    void copyAt(Row from, int col) {
        if (frozen) {
            throw new UnsupportedOperationException("a frozen row");
        }
        Objects.checkIndex(col, size);
        if (!from.has(col)) {
            clear(col);
            return;
        }
        int at = STRING_AT[col];
        if (at >= 0) {
            s[at] = from.s[at];
        } else {
            v[col] = from.v[col];
        }
        present |= 1L << col;
    }

    /** Makes the row {@code n} columns long, the new ones null. */
    void resize(int n) {
        if (frozen) {
            throw new UnsupportedOperationException("a frozen row");
        }
        if (n < 0 || n > WIDTH) {
            throw new IllegalArgumentException("a row of " + n + " columns");
        }
        if (n < size) {
            present &= n == 64 ? -1L : (1L << n) - 1;
            for (int col = n; col < size; col++) {
                int at = STRING_AT[col];
                if (at >= 0) {
                    s[at] = null;
                }
            }
        }
        size = n;
    }

    /** The row without its trailing nulls, cut in place. */
    Row cut() {
        int last = 63 - Long.numberOfLeadingZeros(present & (size == 64 ? -1L : (1L << size) - 1));
        resize(last + 1);
        return this;
    }

    @Override
    public boolean equals(@Nullable Object o) {
        if (o instanceof Row r) {
            if (r.size != size || r.present != present) {
                return false;
            }
            for (int col = 0; col < size; col++) {
                if (!sameAt(r, col)) {
                    return false;
                }
            }
            return true;
        }
        return super.equals(o);
    }

    @Override
    public int hashCode() {
        return super.hashCode();
    }
}

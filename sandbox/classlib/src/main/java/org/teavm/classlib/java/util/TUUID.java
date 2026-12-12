// In place of TeaVM's, for fastrsc's WebAssembly world: TeaVM's UUID is a string; this one is the JDK's two longs, with
// its hashCode, equals, compareTo and text forms, so hashed collections of UUIDs order as they do on a JVM.
package org.teavm.classlib.java.util;

public final class TUUID implements Comparable<TUUID> {
    private final long msb;
    private final long lsb;

    public TUUID(long mostSigBits, long leastSigBits) {
        this.msb = mostSigBits;
        this.lsb = leastSigBits;
    }

    public long getMostSignificantBits() {
        return msb;
    }

    public long getLeastSignificantBits() {
        return lsb;
    }

    public int version() {
        return (int) ((msb >> 12) & 0x0f);
    }

    public static TUUID randomUUID() {
        java.util.Random r = new java.util.Random();
        long m = (r.nextLong() & ~0xF000L) | 0x4000L;
        long l = (r.nextLong() & 0x3FFFFFFFFFFFFFFFL) | 0x8000000000000000L;
        return new TUUID(m, l);
    }

    public static TUUID fromString(String name) {
        String[] c = name.split("-");
        if (c.length != 5) {
            throw new IllegalArgumentException("Invalid UUID string: " + name);
        }
        long m = Long.parseLong(c[0], 16) << 32 | Long.parseLong(c[1], 16) << 16 | Long.parseLong(c[2], 16);
        long l = Long.parseLong(c[3], 16) << 48 | Long.parseLong(c[4], 16);
        return new TUUID(m, l);
    }

    private static String hex(long v, int digits) {
        String s = Long.toHexString(v & ((1L << (digits * 4)) - 1) | (1L << (digits * 4)));
        return s.substring(1);
    }

    @Override
    public String toString() {
        return hex(msb >>> 32, 8) + "-" + hex(msb >>> 16, 4) + "-" + hex(msb, 4) + "-" + hex(lsb >>> 48, 4) + "-"
                + hex(lsb, 12);
    }

    @Override
    public int hashCode() {
        long hilo = msb ^ lsb;
        return ((int) (hilo >> 32)) ^ (int) hilo;
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof TUUID u && u.msb == msb && u.lsb == lsb;
    }

    @Override
    public int compareTo(TUUID o) {
        int mostSigBits = Long.compare(msb, o.msb);
        return mostSigBits != 0 ? mostSigBits : Long.compare(lsb, o.lsb);
    }
}

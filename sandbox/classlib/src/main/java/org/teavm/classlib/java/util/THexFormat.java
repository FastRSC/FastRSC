// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.util;

public final class THexFormat {
    private static final char[] DIGITS = "0123456789abcdef".toCharArray();

    private THexFormat() {
    }

    public static THexFormat of() {
        return new THexFormat();
    }

    public String formatHex(byte[] bytes) {
        char[] out = new char[bytes.length * 2];
        for (int i = 0; i < bytes.length; i++) {
            out[2 * i] = DIGITS[(bytes[i] >> 4) & 15];
            out[2 * i + 1] = DIGITS[bytes[i] & 15];
        }
        return new String(out);
    }
}

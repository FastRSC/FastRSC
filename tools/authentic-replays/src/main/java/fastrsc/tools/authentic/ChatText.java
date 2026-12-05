package fastrsc.tools.authentic;

/**
 * The client's chat cipher, decoding only: a prefix code built from each byte's code length
 * (util/rsc/StringEncryption.java:43-137), read most significant bit first
 * (StringEncryption.java:192-330). The same table as fastrsc's server {@code ChatCipher}; kept here
 * so these tools build without the server.
 */
final class ChatText {

    record Deciphered(String text, int bytes) {}

    private static final byte[] INIT = {22, 22, 22, 22, 22, 22, 21, 22, 22, 20, 22, 22, 22, 21, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 3, 8, 22, 16, 22, 16, 17, 7, 13, 13, 13, 16, 7, 10, 6, 16, 10, 11, 12, 12, 12, 12, 13, 13, 14, 14,
        11, 14, 19, 15, 17, 8, 11, 9, 10, 10, 10, 10, 11, 10, 9, 7, 12, 11, 10, 10, 9, 10, 10, 12, 10, 9, 8, 12, 12, 9, 14, 8, 12, 17, 16,
        17, 22, 13, 21, 4, 7, 6, 5, 3, 6, 6, 5, 4, 10, 7, 5, 6, 4, 4, 6, 10, 5, 4, 4, 5, 7, 6, 10, 6, 10, 22, 19, 22, 14, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 21, 22, 21, 22, 22, 22, 21, 22, 22};

    /** Bytes 128-159 as Windows-1252 shows them, 0 for none (util/rsc/StringUtil.java:29-32). */
    private static final char[] SPECIAL = {'€', '\u0000', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ',
        '‰', 'Š', '‹', 'Œ', '\u0000', 'Ž', '\u0000', '\u0000', '‘', '’', '“', '”', '•',
        '–', '—', '˜', '™', 'š', '›', 'œ', '\u0000', 'ž', 'Ÿ'};

    /** The decoding tree: a node's next index on a 1 bit, or the complement of the byte at a leaf. */
    private static final int[] DICTIONARY = build();

    private ChatText() {}

    private static int[] build() {
        int[] dict = new int[8];
        int[] blockBuilder = new int[33];
        int dictIndexTemp = 0;
        for (int initPos = 0; initPos < INIT.length; ++initPos) {
            int initValue = INIT[initPos];
            int selector = 1 << (32 - initValue);
            int builderValue = blockBuilder[initValue];
            int builderValueBit;
            if ((builderValue & selector) == 0) {
                builderValueBit = builderValue | selector;
                for (int c = initValue - 1; c > 0; --c) {
                    int builderValue2 = blockBuilder[c];
                    if (builderValue != builderValue2) {
                        break;
                    }
                    int selector2 = 1 << (32 - c);
                    if ((builderValue2 & selector2) == 0) {
                        blockBuilder[c] = selector2 | builderValue2;
                    } else {
                        blockBuilder[c] = blockBuilder[c - 1];
                        break;
                    }
                }
            } else {
                builderValueBit = blockBuilder[initValue - 1];
            }
            blockBuilder[initValue] = builderValueBit;
            for (int c = initValue + 1; c <= 32; ++c) {
                if (builderValue == blockBuilder[c]) {
                    blockBuilder[c] = builderValueBit;
                }
            }
            int dictIndex = 0;
            for (int c = 0; c < initValue; ++c) {
                int bit = 0x80000000 >>> c;
                if ((builderValue & bit) == 0) {
                    dictIndex++;
                } else {
                    if (dict[dictIndex] == 0) {
                        dict[dictIndex] = dictIndexTemp;
                    }
                    dictIndex = dict[dictIndex];
                }
                if (dict.length <= dictIndex) {
                    dict = java.util.Arrays.copyOf(dict, dict.length * 2);
                }
            }
            dict[dictIndex] = ~initPos;
            if (dictIndex >= dictIndexTemp) {
                dictIndexTemp = dictIndex + 1;
            }
        }
        return dict;
    }

    /** {@code count} characters from {@code at}, and how many bytes they took; null when the bytes run out. */
    static Deciphered decipher(byte[] src, int at, int count) {
        if (count == 0) {
            return new Deciphered("", 0);
        }
        byte[] dest = new byte[count];
        int node = 0;
        int out = 0;
        for (int i = at; i < src.length; i++) {
            int b = src[i];
            for (int bit = 7; bit >= 0; bit--) {
                node = (b >> bit & 1) != 0 ? DICTIONARY[node] : node + 1;
                if (node >= DICTIONARY.length) {
                    return null;
                }
                int leaf = DICTIONARY[node];
                if (leaf < 0) {
                    dest[out++] = (byte) ~leaf;
                    if (out >= count) {
                        return new Deciphered(text(dest, 0, count), i - at + 1);
                    }
                    node = 0;
                }
            }
        }
        return null;
    }

    static String text(byte[] b, int from, int length) {
        StringBuilder s = new StringBuilder(length);
        for (int i = from; i < from + length; i++) {
            int c = b[i] & 0xFF;
            if (c >= 128 && c < 160) {
                char special = SPECIAL[c - 128];
                s.append(special == 0 ? '?' : special);
            } else {
                s.append((char) c);
            }
        }
        return s.toString();
    }
}

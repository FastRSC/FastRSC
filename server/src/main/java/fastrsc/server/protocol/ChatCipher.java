package fastrsc.server.protocol;

/**
 * Chat text as the client enciphers it: a prefix-code per byte, built from each byte's code length
 * (util/rsc/StringEncryption.java, a port of the client's), and {@code DataConversions.getEncryptedString}
 * (DataConversions.java:350-385), which reads a smart count and deciphers that many bytes; and the other way,
 * {@code PacketBuilder.writeRSCString} (PacketBuilder.java:301-307) over {@code StringEncryption.encipher}.
 */
public final class ChatCipher {

    /** {@code StringEncryption.init}: the code length in bits of each byte 0-255 (StringEncryption.java:43-52). */
    private static final byte[] INIT = {22, 22, 22, 22, 22, 22, 21, 22, 22, 20, 22, 22, 22, 21, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 3, 8, 22, 16, 22, 16, 17, 7, 13, 13, 13, 16, 7, 10, 6, 16, 10,
        11, 12, 12, 12, 12, 13, 13, 14, 14, 11, 14, 19, 15, 17, 8, 11, 9, 10, 10, 10, 10, 11, 10, 9, 7, 12, 11, 10, 10,
        9, 10, 10, 12, 10, 9, 8, 12, 12, 9, 14, 8, 12, 17, 16, 17, 22, 13, 21, 4, 7, 6, 5, 3, 6, 6, 5, 4, 10, 7, 5, 6,
        4, 4, 6, 10, 5, 4, 4, 5, 7, 6, 10, 6, 10, 22, 19, 22, 14, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
        22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 21, 22, 21, 22, 22,
        22, 21, 22, 22};

    /** {@code StringUtil.specialCharLookup}: bytes 128-159 as Windows-1252 shows them, 0 for none (StringUtil.java:29-32). */
    private static final char[] SPECIAL = {'€', '\u0000', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ',
        '‰', 'Š', '‹', 'Œ', '\u0000', 'Ž', '\u0000', '\u0000', '‘', '’', '“', '”', '•',
        '–', '—', '˜', '™', 'š', '›', 'œ', '\u0000', 'ž', 'Ÿ'};

    /** {@code CipheredMessage.messageBuffer}'s size: the authentic client's network buffer less three (CipheredMessage.java:29). */
    private static final int MESSAGE_BUFFER = 5000 - 3;

    /** {@code cipherBlock}: each byte's code, left-aligned in 32 bits. */
    private static final int[] BLOCKS = new int[INIT.length];
    /** The decoding tree: a node's next index on a 1 bit, or the complement of the byte at a leaf. */
    private static final int[] DICTIONARY = build();

    private ChatCipher() {}

    /** The constructor's table (StringEncryption.java:70-137). */
    private static int[] build() {
        int[] dict = new int[8];
        int[] blockBuilder = new int[33];
        int dictIndexTemp = 0;
        for (int initPos = 0; initPos < INIT.length; ++initPos) {
            int initValue = INIT[initPos];
            int selector = 1 << (32 - initValue);
            int builderValue = blockBuilder[initValue];
            BLOCKS[initPos] = builderValue;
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

    /**
     * {@code getEncryptedString}: the smart count ({@code getSmart08_16}: a byte under 128, else a short
     * less 32768), then that many deciphered bytes; "Cabbage" for anything that throws.
     */
    public static String decode(byte[] payload) {
        try {
            if (payload.length == 0) {
                throw new IndexOutOfBoundsException();
            }
            int first = payload[0] & 0xFF;
            int count;
            int from;
            if (first < 128) {
                count = first;
                from = 1;
            } else {
                if (payload.length < 2) {
                    throw new IndexOutOfBoundsException();
                }
                count = (first << 8 | payload[1] & 0xFF) - 32768;
                from = 2;
            }
            byte[] dest = new byte[count];
            decipher(payload, from, dest);
            return text(dest);
        } catch (RuntimeException e) {
            return "Cabbage";
        }
    }

    /** {@code decryptString} (StringEncryption.java:192-330): bits most significant first, a 1 follows the tree. */
    private static void decipher(byte[] src, int at, byte[] dest) {
        if (dest.length == 0) {
            return;
        }
        int node = 0;
        int out = 0;
        for (int i = at; ; i++) {
            int b = src[i];
            for (int bit = 7; bit >= 0; bit--) {
                node = (b >> bit & 1) != 0 ? DICTIONARY[node] : node + 1;
                int leaf = DICTIONARY[node];
                if (leaf < 0) {
                    dest[out++] = (byte) ~leaf;
                    if (out >= dest.length) {
                        return;
                    }
                    node = 0;
                }
            }
        }
    }

    /** The bits {@link #encode} enciphers {@code message} into, its count left out. */
    public static int bitLength(String message) {
        int bits = 0;
        for (int i = 0; i < message.length(); i++) {
            bits += INIT[clientByte(message.charAt(i))];
        }
        return bits;
    }

    /**
     * {@code writeRSCString}: the smart count of characters ({@code writeSmart08_16}, a byte under 128, else a short plus
     * 32768), then the enciphered bytes.
     */
    public static byte[] encode(String message) {
        int n = message.length();
        byte[] buf = new byte[MESSAGE_BUFFER];
        int enc = 0;
        int bitOff = 0;
        for (int i = 0; i < n; i++) {
            int ch = clientByte(message.charAt(i));
            int block = BLOCKS[ch];
            int len = INIT[ch];
            int byteOff = bitOff >> 3;
            int shifter = 7 & bitOff;
            enc &= -shifter >> 31;
            int byteOff2 = byteOff + ((shifter + len - 1) >> 3);
            bitOff += len;
            shifter += 24;
            enc |= block >>> shifter;
            buf[byteOff] = (byte) enc;
            if (byteOff2 > byteOff) {
                byteOff++;
                shifter -= 8;
                buf[byteOff] = (byte) (enc = block >>> shifter);
                if (byteOff < byteOff2) {
                    byteOff++;
                    shifter -= 8;
                    buf[byteOff] = (byte) (enc = block >>> shifter);
                    if (byteOff2 > byteOff) {
                        byteOff++;
                        shifter -= 8;
                        buf[byteOff] = (byte) (enc = block >>> shifter);
                        if (byteOff2 > byteOff) {
                            shifter -= 8;
                            byteOff++;
                            buf[byteOff] = (byte) (enc = block << -shifter);
                        }
                    }
                }
            }
        }
        int encLen = (bitOff + 7) >> 3;
        if (n >= 32768) {
            throw new IllegalArgumentException();
        }
        int head = n < 128 ? 1 : 2;
        byte[] out = new byte[head + encLen];
        if (head == 1) {
            out[0] = (byte) n;
        } else {
            out[0] = (byte) ((n + 32768) >> 8);
            out[1] = (byte) (n + 32768);
        }
        System.arraycopy(buf, 0, out, head, encLen);
        return out;
    }

    /**
     * {@code convertMessageToBytes} (StringEncryption.java:335-344): Latin-1 as itself, a Windows-1252 special as 128 on,
     * anything else (and the zero character) as '?'.
     */
    public static int clientByte(char c) {
        if ((c <= 0 || c >= 0x80) && (c < 0xa0 || c > 0xff)) {
            for (int i = 0; i < SPECIAL.length; i++) {
                if (SPECIAL[i] != 0 && SPECIAL[i] == c) {
                    return 128 + i;
                }
            }
            return '?';
        }
        return c & 0xff;
    }

    /** The char a client's byte stands for: 128-159 mapped, '?' for a gap (DataConversions.java:365-385). */
    public static char clientChar(int b) {
        if (b >= 128 && b < 160) {
            char m = SPECIAL[b - 128];
            return m == 0 ? '?' : m;
        }
        return (char) b;
    }

    /** {@code getStringFromBytes} (DataConversions.java:365-385): zero bytes dropped, 128-159 mapped, '?' for a gap. */
    private static String text(byte[] src) {
        StringBuilder s = new StringBuilder(src.length);
        for (byte value : src) {
            int c = value & 0xFF;
            if (c == 0) {
                continue;
            }
            s.append(clientChar(c));
        }
        return s.toString();
    }
}

package fastrsc.server.protocol.rev235;

/**
 * {@code Payload235Parser.isPossiblyValid} (parsers/impl/Payload235Parser.java:734-997), as the decoder asks it
 * of an authentic client's packet with a one-byte length: the 235 table, or else the 175 table of the security
 * settings packets (RSCProtocolDecoder.java:189-191). {@code length} counts the opcode.
 */
public final class Validity {

    private Validity() {}

    public static boolean possiblyValid(int opcode, int length) {
        return valid235(opcode, length - 1) || valid175(opcode, length - 1);
    }

    /** Payload235Parser.java:741-766. */
    static boolean valid175(int opcode, int n) {
        return switch (opcode) {
            case 197, 247, 196 -> n == 0;
            case 25 -> n > 0;
            case 208 -> n >= 15;
            case 253 -> n >= 8;
            default -> false;
        };
    }

    /** Payload235Parser.java:768-994. */
    static boolean valid235(int opcode, int n) {
        return switch (opcode) {
            case 67, 31, 102, 176, 197, 77, 166, 55, 230, 104, 212, 84 -> n == 0;
            case 16, 187 -> n >= 4;
            case 59, 8, 50, 135, 229, 113, 4, 91, 136, 79 -> n == 4;
            case 29, 116, 60, 254 -> n == 1;
            case 235, 249, 53 -> n == 8;
            case 132, 195, 167, 241 -> n >= 3 && n <= 22;
            case 218 -> n >= 6;
            case 33, 46 -> n >= 1;
            case 14, 127 -> n == 5;
            case 180, 161 -> n == 7;
            case 153, 202, 190, 171, 103, 142, 165, 170, 169, 90, 246, 137, 111 -> n == 2;
            case 247, 158, 99, 115, 236, 221 -> n == 6;
            case 216, 38 -> n >= 2;
            case 64 -> n == 4;
            case 206 -> n >= 5 && n <= 24;
            case 22, 23 -> n == 10;
            case 45 -> n >= 3;
            default -> false;
        };
    }
}

package fastrsc.server.protocol;

import fastrsc.server.net.FrameReader;

/**
 * What a client's version picks before its login is answered (Player.java:2486-2513): its family's framing, and an ISAAC
 * family's opcode check, for a reader that has no family's parsers, the launcher's. The server's own are
 * {@code Codecs.framing} and {@code Codecs.opcodeCheck}, which {@code FamiliesTest} holds these to.
 */
public final class Families {

    private Families() {}

    /**
     * The framing of {@code version}'s family ({@code ClientProfile.Family.of}, {@code Codecs.framing}); null for a version
     * of no family.
     */
    public static FrameReader.Framing framing(int version) {
        if (version > 10000 && version < 20000) {
            return FrameReader.Framing.CUSTOM;
        }
        return switch (version) {
            case 38, 39, 40, 69 -> FrameReader.Framing.U16;
            case 115, 140, 177 -> FrameReader.Framing.CLEAR;
            case 196, 197, 198, 199, 200, 201, 202, 203, 233, 234, 235 -> FrameReader.Framing.ISAAC;
            default -> null;
        };
    }

    /** An ISAAC family's check ({@code Codecs.opcodeCheck}); null for a version of any other framing. */
    public static FrameReader.OpcodeCheck check(int version) {
        return switch (version) {
            case 233, 234, 235 -> fastrsc.server.protocol.rev235.Validity::possiblyValid;
            case 196 -> new Table(table("196"));
            case 197, 198 -> new Table(table("198"));
            case 199 -> new Table(table("199"));
            case 200, 201 -> new Table(table("201"));
            case 202 -> new Table(table("202"));
            case 203 -> new Table(table("203"));
            default -> null;
        };
    }

    /**
     * {@code isPossiblyValid} of 196 to 203 (rev203 {@code Parser.possiblyValid} over each {@code Revision}'s inbound
     * table): an opcode the family reads, and the payload lengths it takes, {@code opcode:min-max}, {@code opcode:min+}
     * for no most.
     */
    private static String table(String family) {
        return switch (family) {
            case "196" -> "7:8+ 8:2-2 14:0-0 22:4-4 26:6+ 27:2-2 34:4-4 39:4+ 40:0-0 42:8+ 44:6-6 47:7-7 49:4-4 53:4+ 60:2-2 "
                + "61:4-4 63:0-0 70:2-2 71:5-5 72:1-1 78:4-4 86:8-8 91:6-6 93:0-0 100:4-4 103:8+ 104:6-6 110:1+ 112:2-2 "
                + "116:0-0 119:1+ 121:8+ 129:4-4 131:1-1 141:8-8 142:1+ 143:2-2 144:5-5 145:4-4 152:4-4 156:1+ 159:0-0 "
                + "160:0-0 171:1+ 175:0-0 177:0-0 183:6-6 185:4-4 186:2-2 197:6-6 200:2-2 201:2-2 202:8+ 209:2-2 "
                + "212:1-1 215:0-0 223:1-1 224:0-0 225:4-4 227:8-8 231:10-10 232:2-2 238:2+ 239:4-4 242:2-2 243:7-7 "
                + "244:2-2";
            case "198" -> "7:2-2 10:4-4 12:2-2 14:6-6 16:8-8 17:1-1 21:4+ 24:0-0 30:8+ 31:8-8 36:2-2 38:0-0 40:1+ 47:2-2 48:7-7 "
                + "49:4-4 50:0-0 56:0-0 60:1+ 65:0-0 66:2-2 70:8-8 76:0-0 82:0-0 83:4-4 89:2-2 90:4-4 104:6+ 114:5-5 "
                + "116:1+ 118:2+ 119:1-1 145:4-4 151:2-2 153:6-6 154:1+ 156:2-2 157:6-6 159:4-4 160:4-4 163:5-5 164:1-1 "
                + "167:7-7 168:0-0 169:4-4 170:2-2 172:4-4 177:4-4 178:0-0 179:8+ 180:10-10 190:0-0 191:4-4 195:1+ "
                + "196:2-2 203:1-1 204:8+ 210:2-2 211:6-6 219:2-2 220:6-6 225:8+ 227:4-4 230:4+ 241:8+ 245:0-0 250:2-2";
            case "199" -> "1:0-0 6:1+ 7:4+ 10:10-10 13:1-1 18:1+ 22:4-4 24:1+ 29:0-0 31:4-4 33:2-2 37:2+ 39:2-2 43:6+ 44:4-4 "
                + "45:2-2 50:5-5 60:4-4 64:0-0 65:8-8 67:4-4 68:1-1 76:6-6 79:8-8 83:2-2 91:2-2 92:0-0 100:6-6 105:2-2 "
                + "122:1-1 125:0-0 128:4-4 133:8+ 134:2-2 135:2-2 136:8+ 137:2-2 139:6-6 142:2-2 145:0-0 148:1-1 "
                + "150:6-6 151:5-5 152:4-4 153:1+ 157:7-7 163:6-6 170:2-2 171:4-4 177:0-0 179:4-4 185:7-7 192:4-4 "
                + "198:8+ 199:8-8 204:1+ 207:2-2 208:0-0 214:2-2 216:0-0 227:4+ 232:8+ 234:4-4 235:0-0 243:4-4 247:8+ "
                + "251:0-0";
            case "201" -> "3:0-0 10:4-4 11:4-4 18:8-8 24:2-2 27:0-0 32:1+ 38:4-4 40:2-2 43:0-0 44:2-2 52:8+ 56:4-4 59:8+ 62:2-2 "
                + "67:6-6 71:7-7 74:1-1 76:7-7 78:0-0 89:2-2 91:2-2 92:0-0 94:0-0 100:5-5 102:0-0 104:0-0 118:2-2 "
                + "121:5-5 123:2-2 124:2-2 125:0-0 127:6-6 131:4-4 138:4-4 142:1+ 143:4-4 144:1+ 159:2-2 162:1-1 "
                + "165:2-2 166:4-4 172:4-4 175:0-0 177:6-6 186:0-0 189:1-1 190:4-4 199:2-2 201:6-6 202:1-1 211:4+ "
                + "215:10-10 217:2-2 226:4+ 229:1+ 232:8+ 235:4-4 237:6-6 238:8-8 241:2+ 244:8+ 247:4-4 249:1+ 253:6+ "
                + "254:8+ 255:8-8";
            case "202" -> "7:10-10 16:4-4 17:6-6 25:8+ 27:4-4 34:8-8 35:0-0 36:7-7 39:0-0 40:4-4 41:1-1 48:0-0 49:4-4 51:4-4 "
                + "52:8+ 53:0-0 55:4-4 56:1-1 57:2-2 67:7-7 68:2-2 70:1+ 71:4-4 72:1+ 73:2-2 74:2-2 83:2+ 87:0-0 89:2-2 "
                + "90:1+ 92:2-2 94:6-6 104:8-8 108:8+ 123:1+ 126:5-5 128:6-6 129:0-0 132:4+ 142:4-4 145:1+ 147:2-2 "
                + "153:0-0 154:1-1 157:2-2 166:2-2 168:8+ 176:4-4 177:2-2 181:2-2 183:8+ 198:8+ 206:2-2 211:0-0 216:0-0 "
                + "218:8-8 222:2-2 225:4-4 232:6-6 235:5-5 245:6+ 246:4+ 248:1-1 252:0-0 253:0-0 254:8+ 255:6-6";
            case "203" -> "4:4-4 8:4-4 14:5-5 16:4+ 22:8+ 23:8+ 29:1-1 31:0-0 33:1+ 38:1+ 45:1+ 46:1+ 50:4-4 53:8-8 55:0-0 "
                + "60:1-1 64:4-4 67:0-0 77:0-0 79:4-4 90:2-2 91:4-4 99:6-6 102:0-0 103:2-2 104:0-0 111:2-2 113:4-4 "
                + "115:6-6 116:1-1 127:5-5 132:8+ 135:4-4 136:4-4 137:2-2 142:2-2 153:2-2 158:6-6 161:7-7 163:2+ "
                + "165:2-2 166:0-0 167:8+ 169:2-2 170:2-2 171:2-2 176:0-0 180:7-7 187:4+ 190:2-2 195:8+ 197:0-0 202:2-2 "
                + "206:10-10 212:0-0 216:1+ 218:8+ 221:6-6 229:4-4 230:0-0 235:8-8 236:6-6 241:8+ 246:2-2 247:6+ "
                + "249:8-8 254:1-1";
            default -> throw new IllegalArgumentException(family);
        };
    }

    /** A check from {@link #table}: {@code length} counts the opcode. */
    private static final class Table implements FrameReader.OpcodeCheck {
        private final int[] min = new int[256];
        private final int[] max = new int[256];

        Table(String spec) {
            java.util.Arrays.fill(min, -1);
            for (String e : spec.split(" ")) {
                int colon = e.indexOf(':');
                int op = Integer.parseInt(e.substring(0, colon));
                String r = e.substring(colon + 1);
                if (r.endsWith("+")) {
                    min[op] = Integer.parseInt(r.substring(0, r.length() - 1));
                    max[op] = Integer.MAX_VALUE;
                } else {
                    int dash = r.indexOf('-');
                    min[op] = Integer.parseInt(r.substring(0, dash));
                    max[op] = Integer.parseInt(r.substring(dash + 1));
                }
            }
        }

        @Override
        public boolean possiblyValid(int opcode, int length) {
            int n = length - 1;
            return opcode >= 0 && opcode < 256 && min[opcode] >= 0 && n >= min[opcode] && n <= max[opcode];
        }
    }
}

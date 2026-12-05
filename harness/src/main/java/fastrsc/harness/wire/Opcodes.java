package fastrsc.harness.wire;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.util.Properties;

/**
 * Opcode names of the custom protocol and of the authentic families (38, 69, 115, 140, 177, 196 to 203, and 235), for
 * reports. A family is picked by the version its client logged in with (Player.java:3952-4006 at 273e630b6).
 */
public final class Opcodes {

    private static final String[] OUT = load("custom-out.properties");
    private static final String[] IN = load("custom-in.properties");
    private static final String[] OUT_235 = load("235-out.properties");
    private static final String[] IN_235 = load("235-in.properties");
    private static final int[] FAMILIES = {38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203};
    private static final String[][] OUT_FAMILY = new String[FAMILIES.length][];
    private static final String[][] IN_FAMILY = new String[FAMILIES.length][];

    static {
        for (int i = 0; i < FAMILIES.length; i++) {
            OUT_FAMILY[i] = load(FAMILIES[i] + "-out.properties");
            IN_FAMILY[i] = load(FAMILIES[i] + "-in.properties");
        }
    }

    /** No version known yet: an authentic client is named as a 235 one. */
    public static final int UNKNOWN = 0;

    private Opcodes() {}

    private static String[] load(String resource) {
        Properties p = new Properties();
        try (InputStream in = Opcodes.class.getResourceAsStream(resource)) {
            if (in == null) {
                throw new IllegalStateException("missing resource " + resource);
            }
            p.load(in);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        String[] names = new String[256];
        for (String k : p.stringPropertyNames()) {
            names[Integer.parseInt(k)] = p.getProperty(k);
        }
        return names;
    }

    /** The family of {@code version} among 38 to 203 (Player.java:3952-4002), as an index, or -1. */
    private static int family(int version) {
        return switch (version) {
            case 38, 39, 40 -> 0;
            case 69 -> 1;
            case 115 -> 2;
            case 140 -> 3;
            case 177 -> 4;
            case 196 -> 5;
            case 197, 198 -> 6;
            case 199 -> 7;
            case 200, 201 -> 8;
            case 202 -> 9;
            case 203 -> 10;
            default -> -1;
        };
    }

    private static String[] outTable(boolean authentic, int version) {
        if (!authentic) {
            return OUT;
        }
        int f = family(version);
        return f < 0 ? OUT_235 : OUT_FAMILY[f];
    }

    private static String[] inTable(boolean authentic, int version) {
        if (!authentic) {
            return IN;
        }
        int f = family(version);
        return f < 0 ? IN_235 : IN_FAMILY[f];
    }

    /** The server-to-client name of {@code opcode} on the custom protocol, or null. */
    public static String out(int opcode) {
        return out(false, UNKNOWN, opcode);
    }

    /**
     * The server-to-client name of {@code opcode}, for an authentic client of {@code version} when {@code authentic}
     * ({@link #UNKNOWN} names it as 235), or null.
     */
    public static String out(boolean authentic, int version, int opcode) {
        return opcode >= 0 && opcode < 256 ? outTable(authentic, version)[opcode] : null;
    }

    /** The client-to-server name of {@code opcode} on the custom protocol. */
    public static String in(int opcode, boolean loggedIn) {
        return in(false, UNKNOWN, opcode, loggedIn);
    }

    /**
     * The client-to-server name of {@code opcode}, for an authentic client of {@code version} when {@code authentic}.
     * Before login the server reads frames itself (RSCConnectionHandler.java:76-108 at 273e630b6): on the custom protocol
     * 19 asks for the configs and 0 logs in; an authentic client logs in with 0 and reconnects with 19
     * (LoginPacketHandler.java:102-103), and one of 196 to 204 asks for its session id with 32. A client of 38 to 69 frames
     * as the custom one and is named by {@code authentic} too.
     */
    public static String in(boolean authentic, int version, int opcode, boolean loggedIn) {
        if (!loggedIn) {
            return switch (opcode) {
                case 0 -> "LOGIN";
                case 2 -> "REGISTER_ACCOUNT";
                case 4 -> "FORGOT_PASSWORD";
                case 8 -> "RECOVERY_ATTEMPT";
                case 19 -> authentic ? "RELOGIN" : "CONFIG_REQUEST";
                case 32 -> authentic ? "SESSION_ID_REQUEST" : null;
                default -> null;
            };
        }
        return opcode >= 0 && opcode < 256 ? inTable(authentic, version)[opcode] : null;
    }

    /** The lowest client-to-server opcode named {@code name} for an authentic client of {@code version}, or -1. */
    public static int authenticIn(int version, String name) {
        String[] table = inTable(true, version);
        for (int op = 0; op < table.length; op++) {
            if (name.equals(table[op])) {
                return op;
            }
        }
        return -1;
    }

    public static String label(int opcode, String name) {
        return name == null ? String.valueOf(opcode) : opcode + " " + name;
    }
}

package fastrsc.content.api.util.rsc;

import fastrsc.content.runtime.Script;
import java.util.Random;

/**
 * Upstream's {@code DataConversions} (util/rsc/DataConversions.java), the members content calls. A draw
 * takes the script's dispatch stream, where upstream's shared generator resolves to it (rng-streams §4).
 */
public final class DataConversions {

    private DataConversions() {}

    /** DataConversions.java:493-495: {@code low + nextInt(high - low + 1)}. */
    public static int random(Script script, int low, int high) {
        return low + stream(script).nextInt(high - low + 1);
    }

    /**
     * An open {@code Rng.scope}'s stream; else the script's dispatch stream; with none, the running content event's (an
     * event a plugin made, rng-streams §4).
     */
    private static fastrsc.server.rng.Stream stream(Script script) {
        fastrsc.server.rng.Stream scoped = fastrsc.content.runtime.Detached.scoped();
        if (scoped != null) {
            return scoped;
        }
        return script == null ? fastrsc.content.runtime.Detached.drawStream() : script.rng();
    }

    /** DataConversions.java:467-474. */
    public static boolean inArray(int[] haystack, int needle) {
        for (int option : haystack) {
            if (needle == option) {
                return true;
            }
        }
        return false;
    }

    /** DataConversions.java:503-505: rounds {@code val + 0.5}, so a whole number goes up by one. */
    public static int roundUp(double val) {
        return (int) Math.round(val + 0.5D);
    }

    /** DataConversions.java:68-90: days, hours, minutes and seconds, each truncated. */
    public static String getDateFromMsec(long diffMSec) {
        int left;
        int ss;
        int mm = 0;
        int hh = 0;
        int dd = 0;
        left = (int) (diffMSec / 1000);
        ss = left % 60;
        left = left / 60;
        if (left > 0) {
            mm = left % 60;
            left = left / 60;
            if (left > 0) {
                hh = left % 24;
                left = left / 24;
                if (left > 0) {
                    dd = left;
                }
            }
        }
        return dd + " days " + hh + " hours " + mm + " minutes " + ss + " seconds";
    }

    /** DataConversions.java:232-242, the engine's. */
    public static String stripBadCharacters(String value) {
        return fastrsc.server.player.Chat.stripBadCharacters(value);
    }

    /** DataConversions.java:244-291, the engine's. */
    public static String upperCaseAllFirst(String value) {
        return fastrsc.server.player.Chat.upperCaseAllFirst(value);
    }

    /** DataConversions.java:294-337, the engine's ({@code Chat.speakTongues}), on the stream a draw here takes. */
    public static String speakTongues(Script script, String commonTongue) {
        return fastrsc.server.player.Chat.speakTongues(commonTongue, stream(script));
    }

    /**
     * DataConversions.java:420-422: the generator itself, which the reference resolves to the dispatch
     * context's stream on each draw (reference DataConversions.java:427-429). A {@code java.util.Random}
     * over the script's stream, so {@code nextInt(n)}, {@code nextBoolean} and {@code nextDouble} keep
     * {@code Random}'s algorithms and draw counts.
     */
    public static Random getRandom(Script script) {
        if (fastrsc.content.runtime.Detached.scoped() != null) {
            return fastrsc.content.runtime.Detached.randomOver(fastrsc.content.runtime.Detached.scoped());
        }
        return script == null ? fastrsc.content.runtime.Detached.randomGenerator() : script.random();
    }

    /** {@code Math.random()} in upstream; the reference's DataConversions.java:432-434 draws it on the stream. */
    public static double randomDouble(Script script) {
        return stream(script).nextDouble();
    }

    /** DataConversions.java:432-451: base 37, a letter capitalised where the next digit up is a space or the start. */
    public static String hashToUsername(long l) {
        if (l < 0L) {
            return "invalid_name";
        }
        StringBuilder s = new StringBuilder();
        while (l != 0L) {
            int i = (int) (l % 37L);
            l /= 37L;
            if (i == 0) {
                s.insert(0, " ");
            } else if (i < 27) {
                if (l % 37L == 0L) {
                    s.insert(0, (char) ((i + 65) - 1));
                } else {
                    s.insert(0, (char) ((i + 97) - 1));
                }
            } else {
                s.insert(0, (char) ((i + 48) - 27));
            }
        }
        return s.toString();
    }

    /** DataConversions.java:521-523: {@code dd MMMM yyyy}, in the JVM's locale and time zone (DataConversions.java:44). */
    public static String dateFormat(long l) {
        return new java.text.SimpleDateFormat("dd MMMM yyyy").format(l);
    }

    /** DataConversions.java:536-562: the engine's. */
    public static long usernameToHash(String s) {
        return fastrsc.server.login.Logins.usernameToHash(s);
    }

    /** DataConversions.java:668-671: grouped as in the US locale. */
    public static String numberFormat(int i) {
        return java.text.NumberFormat.getNumberInstance(java.util.Locale.US).format(i);
    }

    /** DataConversions.java:693-700: base 1024, no decimals ("12MB"). */
    public static String formatBytes(long memorySize) {
        java.text.DecimalFormat df = new java.text.DecimalFormat("0");
        double base = Math.log(memorySize) / Math.log(1024);
        String[] suffixes = {"B", "kB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB"};
        return df.format(Math.pow(1024, base - Math.floor(base))) + suffixes[(int) Math.floor(base)];
    }

    /** DataConversions.java:673-690: true, t, yes, y or 1, false, f, no, n or 0, ignoring case; else a NumberFormatException. */
    public static boolean parseBoolean(String str) throws NumberFormatException {
        if (str.equalsIgnoreCase("true")
            || str.equalsIgnoreCase("t")
            || str.equalsIgnoreCase("yes")
            || str.equalsIgnoreCase("y")
            || str.equalsIgnoreCase("1")) {
            return true;
        }
        if (str.equalsIgnoreCase("false")
            || str.equalsIgnoreCase("f")
            || str.equalsIgnoreCase("no")
            || str.equalsIgnoreCase("n")
            || str.equalsIgnoreCase("0")) {
            return false;
        }
        throw new NumberFormatException();
    }
}

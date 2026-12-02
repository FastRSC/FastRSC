package fastrsc.content.api.util.rsc;

/** Upstream's {@code StringUtil} (com/openrsc/server/util/rsc/StringUtil.java), as ported content reaches it: a stub throws until it is built. */
public class StringUtil {

    /** StringUtil.java:228-232: the three patterns. */
    private static final java.util.regex.Pattern IPV4_PATTERN = java.util.regex.Pattern
            .compile("^(([01]?\\d\\d?|2[0-4]\\d|25[0-5])\\.){3}([01]?\\d\\d?|2[0-4]\\d|25[0-5])$");
    private static final java.util.regex.Pattern IPV6_STD_PATTERN = java.util.regex.Pattern.compile("^(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}$");
    private static final java.util.regex.Pattern IPV6_HEX_COMPRESSED_PATTERN = java.util.regex.Pattern
            .compile("^((?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?)::((?:[0-9A-Fa-f]{1,4}(?::[0-9A-Fa-f]{1,4})*)?)$");

    /** StringUtil.java:234-236. */
    public static boolean isIPv4Address(String input) {
        return IPV4_PATTERN.matcher(input).matches();
    }

    /** StringUtil.java:238-248: the full form or the compressed one. */
    public static boolean isIPv6Address(String input) {
        return IPV6_STD_PATTERN.matcher(input).matches() || IPV6_HEX_COMPRESSED_PATTERN.matcher(input).matches();
    }

    /** StringUtil.java:250-271. */
    public static String convertToTitleCase(String text) {
        if (text == null || text.isEmpty()) {
            return text;
        }
        StringBuilder converted = new StringBuilder();
        boolean convertNext = true;
        for (char ch : text.toCharArray()) {
            if (Character.isSpaceChar(ch)) {
                convertNext = true;
            } else if (convertNext) {
                ch = Character.toTitleCase(ch);
                convertNext = false;
            } else {
                ch = Character.toLowerCase(ch);
            }
            converted.append(ch);
        }
        return converted.toString();
    }

    /** StringUtil.java:487-514. */
    public static String convertLongToShortDuration(long time, boolean useSeconds) {
        if (time < 0) {
            throw new IllegalArgumentException("Duration must be greater than zero!");
        }
        long days = java.util.concurrent.TimeUnit.MILLISECONDS.toDays(time);
        time -= java.util.concurrent.TimeUnit.DAYS.toMillis(days);
        long hours = java.util.concurrent.TimeUnit.MILLISECONDS.toHours(time);
        time -= java.util.concurrent.TimeUnit.HOURS.toMillis(hours);
        long minutes = java.util.concurrent.TimeUnit.MILLISECONDS.toMinutes(time);
        time -= java.util.concurrent.TimeUnit.MINUTES.toMillis(minutes);
        long seconds = java.util.concurrent.TimeUnit.MILLISECONDS.toSeconds(time);
        StringBuilder sb = new StringBuilder(64);
        sb.append(days);
        sb.append("d ");
        sb.append(hours);
        sb.append("h ");
        sb.append(minutes);
        sb.append("m ");
        if (useSeconds) {
            sb.append(seconds);
            sb.append("s ");
        }
        return sb.toString();
    }
}

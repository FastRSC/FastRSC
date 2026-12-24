import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.zone.ZoneOffsetTransitionRule;
import java.time.zone.ZoneRules;
import java.time.zone.ZoneRulesProvider;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TimeZone;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * Writes tzdb.txt, the time-zone rules the Rust server holds: the JDK's own tzdb ({@code lib/tzdb.dat}), read through
 * {@code java.time} as the server's Java reads it, so the Rust server's zones are the JDK's and no host's.
 *
 * <p>Each distinct rules ({@code ZoneRules}' fields, as {@code Ser} writes them and {@code ZoneInfoFile} reads them back)
 * once, then the region ids {@code ZoneId} knows with the rules each has, the order {@code ZoneInfoFile} searches them
 * in, its aliases (the tzdb's links it keeps apart and {@code ZoneId.SHORT_IDS}), and {@code ZoneId.SHORT_IDS}. Last, for
 * each id {@code TimeZone.getTimeZone} takes, region or alias, its short names in {@code Locale.US}, standard then
 * daylight ({@code getDisplayName(daylight, SHORT, Locale.US)}, which {@code Date.toString} prints: the JDK's locale
 * data, CLDR's, by the id). A custom id ("GMT+hh:mm", "GMT+hh:mm:ss") is named by itself both ways
 * (TimeZone.java's {@code getDisplayName}, no locale data naming one): checked here for each, not written.
 *
 * <p>{@code java --add-opens java.base/java.time.zone=ALL-UNNAMED --add-opens java.base/sun.util.calendar=ALL-UNNAMED
 * rust/server/src/tzdb/TzdbTable.java > rust/server/src/tzdb/tzdb.txt}, with the JDK the server runs.
 */
public final class TzdbTable {

    public static void main(String[] args) throws Exception {
        var standardTransitions = field(ZoneRules.class, "standardTransitions");
        var standardOffsets = field(ZoneRules.class, "standardOffsets");
        var savingsInstantTransitions = field(ZoneRules.class, "savingsInstantTransitions");
        var wallOffsets = field(ZoneRules.class, "wallOffsets");
        var lastRules = field(ZoneRules.class, "lastRules");
        Class<?> file = Class.forName("sun.util.calendar.ZoneInfoFile");
        String[] regions = (String[]) field(file, "regions").get(null);
        @SuppressWarnings("unchecked")
        Map<String, String> aliases = (Map<String, String>) field(file, "aliases").get(null);

        StringBuilder out = new StringBuilder();
        out.append("version ").append(ZoneRulesProvider.getVersions("UTC").lastKey()).append('\n');
        Map<ZoneRules, Integer> index = new HashMap<>();
        List<String> zones = new ArrayList<>();
        for (String id : new TreeSet<>(ZoneId.getAvailableZoneIds())) {
            ZoneRules r = ZoneId.of(id).getRules();
            Integer at = index.get(r);
            if (at == null) {
                at = index.size();
                index.put(r, at);
                out.append("rules ").append(longs((long[]) standardTransitions.get(r))).append(' ')
                        .append(offsets((ZoneOffset[]) standardOffsets.get(r))).append(' ')
                        .append(longs((long[]) savingsInstantTransitions.get(r))).append(' ')
                        .append(offsets((ZoneOffset[]) wallOffsets.get(r))).append(' ')
                        .append(rules((ZoneOffsetTransitionRule[]) lastRules.get(r))).append('\n');
            }
            zones.add("zone " + id + " " + at + "\n");
        }
        zones.forEach(out::append);
        out.append("search");
        for (String id : regions) {
            out.append(' ').append(id);
        }
        out.append('\n');
        new TreeMap<>(aliases).forEach((alias, id) -> out.append("alias ").append(alias).append(' ').append(id).append('\n'));
        new TreeMap<>(ZoneId.SHORT_IDS).forEach((id, to) -> out.append("short ").append(id).append(' ').append(to).append('\n'));
        TreeSet<String> ids = new TreeSet<>(List.of(regions));
        ids.addAll(aliases.keySet());
        for (String id : ids) {
            TimeZone tz = TimeZone.getTimeZone(id);
            out.append("name ").append(id).append(' ').append(name(tz, false)).append(' ').append(name(tz, true)).append('\n');
        }
        for (int sign : new int[] {-1, 1}) {
            for (int s = 0; s < 24 * 3600; s++) {
                String hhmm = String.format("GMT%c%02d:%02d", sign < 0 ? '-' : '+', s / 3600, s / 60 % 60);
                String id = s % 60 == 0 ? hhmm : hhmm + String.format(":%02d", s % 60);
                TimeZone tz = TimeZone.getTimeZone(id);
                if (!tz.getID().equals(id) || !name(tz, false).equals(id) || !name(tz, true).equals(id)) {
                    throw new IllegalStateException(id + " is not named by itself");
                }
            }
        }
        System.out.print(out);
    }

    static java.lang.reflect.Field field(Class<?> c, String name) throws NoSuchFieldException {
        var f = c.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    /** The zone's short name in {@code Locale.US}, which holds no space. */
    static String name(TimeZone tz, boolean daylight) {
        String name = tz.getDisplayName(daylight, TimeZone.SHORT, Locale.US);
        if (name.isEmpty() || name.chars().anyMatch(Character::isWhitespace)) {
            throw new IllegalStateException(tz.getID() + " is named \"" + name + "\"");
        }
        return name;
    }

    /** The values comma-separated, - for none. */
    static String longs(long[] values) {
        if (values.length == 0) {
            return "-";
        }
        StringBuilder s = new StringBuilder();
        for (long v : values) {
            s.append(s.isEmpty() ? "" : ",").append(v);
        }
        return s.toString();
    }

    /** The offsets' total seconds comma-separated. */
    static String offsets(ZoneOffset[] values) {
        StringBuilder s = new StringBuilder();
        for (ZoneOffset v : values) {
            s.append(s.isEmpty() ? "" : ",").append(v.getTotalSeconds());
        }
        return s.toString();
    }

    /**
     * Each rule as month, day-of-month indicator, day of week (0 for none), second of day, 1 for midnight at the day's
     * end, time definition (0 UTC, 1 wall, 2 standard), standard offset, offset before and after, the rules
     * semicolon-separated; - for none.
     */
    static String rules(ZoneOffsetTransitionRule[] values) {
        if (values.length == 0) {
            return "-";
        }
        StringBuilder s = new StringBuilder();
        for (ZoneOffsetTransitionRule r : values) {
            s.append(s.isEmpty() ? "" : ";").append(r.getMonth().getValue()).append(',').append(r.getDayOfMonthIndicator()).append(',')
                    .append(r.getDayOfWeek() == null ? 0 : r.getDayOfWeek().getValue()).append(',')
                    .append(r.getLocalTime().toSecondOfDay()).append(',').append(r.isMidnightEndOfDay() ? 1 : 0).append(',')
                    .append(r.getTimeDefinition().ordinal()).append(',').append(r.getStandardOffset().getTotalSeconds()).append(',')
                    .append(r.getOffsetBefore().getTotalSeconds()).append(',').append(r.getOffsetAfter().getTotalSeconds());
        }
        return s.toString();
    }
}

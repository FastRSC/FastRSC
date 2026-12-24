import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.text.DateFormat;
import java.text.SimpleDateFormat;
import java.time.Instant;
import java.time.LocalDate;
import java.time.Month;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.time.zone.ZoneOffsetTransition;
import java.time.zone.ZoneRules;
import java.time.zone.ZoneRulesProvider;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;
import java.util.TreeSet;

/**
 * Writes the vectors tests/zones.rs holds the Rust server's time zones to (zones.txt.gz), from the JDK the server runs:
 * every zone {@code ZoneId.getAvailableZoneIds()} lists, links too, with
 * <ul>
 * <li>{@code t}: each transition from 1850 through 2100 and in a few years past it, as {@code ZoneRules.nextTransition}
 * walks them (epoch second, the offsets before and after in seconds), and the zone's {@code java.util.TimeZone} offset
 * in ms a millisecond before it and at it;</li>
 * <li>{@code o}: the offset in ms as {@code ZoneRules} and as {@code TimeZone} give it at each instant where the
 * {@code TimeZone}'s table changes and at a fixed set of instants;</li>
 * <li>{@code f}: at the fixed instants, every reading the server makes in its zone: the abuse report's chat stamp
 * (Snapshots.java:50), whether it is June (GameServer.java:255, ContentModule.java:27), {@code World.today}
 * (World.java:558), {@code DataConversions.dateFormat} (DataConversions.java:129) and a pcap's name and month
 * (Pcap.java:220-221);</li>
 * <li>{@code d}: after them, {@code new Date(l).toString()} and {@code DateFormat.getInstance().format(l)} with the zone
 * the JVM's default, at the fixed instants, at each instant where the {@code TimeZone}'s table changes, and a
 * millisecond before and at each transition walked, in order.</li>
 * </ul>
 * Then {@code tz}: the ids {@code TimeZone} takes beyond those, as {@code -Duser.timezone} would give them (its aliases'
 * short ids, custom "GMT+hh:mm" ones, and ids it refuses, marked -), each with its normalised id, whether its
 * {@code toZoneId()} (and so {@code ZoneId.systemDefault()}) has an answer, and then its readings and dates at the fixed instants. Each {@code TimeZone} is a fresh clone of the zone, as {@code TimeZone.getDefault()} hands a
 * {@code SimpleDateFormat} one.
 *
 * <p>{@code java --add-opens java.base/sun.util.calendar=ALL-UNNAMED rust/server/tests/vectors/ZoneVectors.java | gzip
 * -n -9 > rust/server/tests/vectors/zones.txt.gz}, with the JDK the server runs.
 */
public final class ZoneVectors {

    static final long FROM = LocalDate.of(1850, 1, 1).atStartOfDay().toEpochSecond(ZoneOffset.UTC);
    static final long TO = LocalDate.of(2101, 1, 1).atStartOfDay().toEpochSecond(ZoneOffset.UTC);
    /** Years past the table whose transitions are walked too: the zones' last rules, far on. */
    static final int[] FAR_YEARS = {2101, 2500, 9999, 10000, 1_000_000, 292_278_993};
    static final long[] FIXED;

    static {
        long[] edges = {0L, -1L, 1L, 1_000_000_000_000L, 1_750_032_000_000L, 1_711_846_800_000L, 1_729_990_800_000L,
                -2_208_988_800_001L, -2_208_988_800_000L, -12_219_292_800_000L, -12_219_292_800_001L, -62_135_596_800_000L,
                -62_135_596_800_001L, -62_167_219_200_000L, 253_402_300_799_999L, 253_402_300_800_000L, 4_133_980_799_999L,
                4_133_980_800_000L, Long.MAX_VALUE, Long.MIN_VALUE, Long.MAX_VALUE - 3_600_001L, Long.MAX_VALUE - 50_400_001L,
                Long.MIN_VALUE + 50_400_001L};
        int[] years = {1850, 1899, 1900, 1950, 2000, 2026, 2037, 2038, 2099, 2100, 2101, 2200, 3000, 10000, 1_000_000};
        TreeSet<Long> all = new TreeSet<>();
        for (long e : edges) {
            all.add(e);
        }
        for (int y : years) {
            all.add(LocalDate.of(y, 1, 1).atStartOfDay().toEpochSecond(ZoneOffset.UTC) * 1000);
            all.add(LocalDate.of(y, 6, 30).atStartOfDay().toEpochSecond(ZoneOffset.UTC) * 1000 + 43_200_000L);
        }
        FIXED = all.stream().mapToLong(Long::longValue).toArray();
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        var transitionsField = Class.forName("sun.util.calendar.ZoneInfo").getDeclaredField("transitions");
        transitionsField.setAccessible(true);
        StringBuilder out = new StringBuilder();
        out.append("version ").append(ZoneRulesProvider.getVersions("UTC").lastKey()).append('\n');
        for (String id : new TreeSet<>(ZoneId.getAvailableZoneIds())) {
            ZoneRules rules = ZoneId.of(id).getRules();
            TimeZone legacy = TimeZone.getTimeZone(id);
            out.append("zone ").append(id).append('\n');
            TreeSet<Long> seen = new TreeSet<>();
            walk(out, rules, legacy, FROM - 1, TO, seen);
            for (int y : FAR_YEARS) {
                walk(out, rules, legacy, LocalDate.of(y, 1, 1).atStartOfDay().toEpochSecond(ZoneOffset.UTC) - 1,
                        LocalDate.of(y + 1, 1, 1).atStartOfDay().toEpochSecond(ZoneOffset.UTC), seen);
            }
            TreeSet<Long> at = new TreeSet<>();
            long[] table = (long[]) transitionsField.get(legacy);
            if (table != null) {
                for (long entry : table) {
                    long ms = entry >> 12;
                    if (!seen.contains(Math.floorDiv(ms, 1000L))) {
                        at.add(ms - 1);
                        at.add(ms);
                    }
                }
            }
            for (long l : FIXED) {
                at.add(l);
            }
            for (long l : at) {
                out.append("o ").append(l).append(' ').append(rules.getOffset(Instant.ofEpochMilli(l)).getTotalSeconds() * 1000L)
                        .append(' ').append(fresh(legacy).getOffset(l)).append('\n');
            }
            readings(out, id);
            for (long s : seen) {
                at.add(s * 1000 - 1);
                at.add(s * 1000);
            }
            dates(out, id, at);
        }
        TreeSet<String> more = new TreeSet<>(ZoneId.SHORT_IDS.keySet());
        for (String id : new String[] {"GMT+3", "GMT-0130", "GMT+1:02:03", "GMT-0", "GMT+00:00", "GMT+05:30", "GMT-23:59",
                "GMT+24", "GMT+1:2", "GMT+", "Bogus/Zone", "right/Europe/Amsterdam", ""}) {
            more.add(id);
        }
        for (String id : more) {
            TimeZone tz = TimeZone.getTimeZone(id);
            boolean known = !tz.getID().equals("GMT") || id.equals("GMT");
            boolean zoneId = true;
            try {
                tz.toZoneId();
            } catch (java.time.DateTimeException e) {
                zoneId = false;
            }
            out.append("tz ").append(id.isEmpty() ? "\"\"" : id).append(' ').append(known ? tz.getID() : "-").append(' ')
                    .append(known && zoneId).append('\n');
            if (known && zoneId) {
                readings(out, id);
                TreeSet<Long> fixed = new TreeSet<>();
                for (long l : FIXED) {
                    fixed.add(l);
                }
                dates(out, id, fixed);
            }
        }
        PrintStream utf8 = new PrintStream(new FileOutputStream(FileDescriptor.out), false, StandardCharsets.UTF_8);
        utf8.print(out);
        utf8.flush();
    }

    /** The transitions after {@code from} and before {@code to}, each with the zone's TimeZone offset either side. */
    static void walk(StringBuilder out, ZoneRules rules, TimeZone legacy, long from, long to, TreeSet<Long> seen) {
        ZoneOffsetTransition t = rules.nextTransition(Instant.ofEpochSecond(from));
        while (t != null && t.toEpochSecond() < to) {
            long s = t.toEpochSecond();
            seen.add(s);
            out.append("t ").append(s).append(' ').append(t.getOffsetBefore().getTotalSeconds()).append(' ')
                    .append(t.getOffsetAfter().getTotalSeconds()).append(' ').append(fresh(legacy).getOffset(s * 1000 - 1)).append(' ')
                    .append(fresh(legacy).getOffset(s * 1000)).append('\n');
            t = rules.nextTransition(t.getInstant());
        }
    }

    /** The server's readings at the fixed instants with {@code id} the JVM's default zone. */
    static void readings(StringBuilder out, String id) {
        TimeZone.setDefault(TimeZone.getTimeZone(id));
        ZoneId zone = ZoneId.systemDefault();
        DateTimeFormatter stamp = DateTimeFormatter.ofPattern("HH:mm:ss dd-MM-yy").withZone(zone);
        for (long l : FIXED) {
            Instant i = Instant.ofEpochMilli(l);
            LocalDate today = i.atZone(zone).toLocalDate();
            Date now = new Date(l);
            out.append("f ").append(l).append('|').append(stamp.format(i)).append('|').append(i.atZone(zone).getMonth() == Month.JUNE)
                    .append('|').append(today.getYear()).append('-').append(today.getMonthValue()).append('-').append(today.getDayOfMonth())
                    .append('|').append(new SimpleDateFormat("dd MMMM yyyy").format(l)).append('|')
                    .append(new SimpleDateFormat("yyyy-MM-dd_HH.mm.ss ").format(now)).append('|')
                    .append(new SimpleDateFormat("yyyy-MM").format(now)).append('\n');
        }
        TimeZone.setDefault(null);
    }

    /**
     * The dates content prints at {@code instants} with {@code id} the JVM's default zone: {@code Date.toString} reads the
     * default zone itself, {@code DateFormat} a clone of it.
     */
    static void dates(StringBuilder out, String id, TreeSet<Long> instants) {
        TimeZone.setDefault(TimeZone.getTimeZone(id));
        for (long l : instants) {
            out.append("d ").append(l).append('|').append(new Date(l)).append('|').append(DateFormat.getInstance().format(l))
                    .append('\n');
        }
        TimeZone.setDefault(null);
    }

    static TimeZone fresh(TimeZone tz) {
        return (TimeZone) tz.clone();
    }
}

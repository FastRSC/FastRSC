import fastrsc.server.persist.LoginHistory;

import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.Date;
import java.util.Locale;
import java.util.SimpleTimeZone;
import java.util.TimeZone;

/**
 * Writes the vectors tests/seams.rs holds the Rust host's zone offsets, the calendar's day and the login history's
 * figures to, from the Java the server runs: each zone's offset at each instant as {@code java.time}'s rules give it
 * ({@code World.today}) and as {@code java.util.TimeZone} gives it ({@code DataConversions.dateFormat}); the day and
 * the {@code dd MMMM yyyy} text of each instant at each fixed offset; the total level of level arrays; and texts cut
 * to the history's length as the store gets them.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/SeamVectors.java >
 * rust/server/tests/vectors/seams.txt}
 */
public final class SeamVectors {
    // Europe/Amsterdam is a link to Brussels in the JDK's tzdb, which the Rust server holds too: a host's zoneinfo
    // built with backzone gives it a history of its own, which neither reads.
    static final String[] ZONES = {"UTC", "Europe/Brussels", "Europe/Amsterdam", "Europe/London", "Europe/Dublin", "America/New_York", "America/St_Johns",
            "Asia/Kolkata", "Asia/Kathmandu", "Australia/Lord_Howe", "Pacific/Kiritimati", "Pacific/Apia", "America/Sao_Paulo",
            "America/Santiago", "Africa/Casablanca", "Africa/Cairo", "Asia/Jerusalem", "Asia/Tehran", "Etc/GMT+5"};
    static final long[] INSTANTS = {0L, -1L, 1L, 1_000_000_000_000L, 1_750_032_000_000L, 1_750_031_999_999L, 1_711_846_800_000L,
            1_711_846_799_999L, 1_729_990_800_000L, 1_729_990_799_999L, 1_577_836_800_000L, 951_782_400_000L, 4_107_542_400_000L,
            2_208_988_800_000L, -2_208_988_800_001L, -2_208_988_800_000L, -3_000_000_000_000L, -12_219_292_800_000L,
            -12_219_292_800_001L, -12_220_156_800_000L, -62_135_596_800_000L, -62_135_596_800_001L, -62_167_219_200_000L,
            -62_198_755_200_000L, 253_402_300_799_999L, 253_402_300_800_000L, 32_503_680_000_000L, Long.MAX_VALUE, Long.MIN_VALUE, 4_134_024_000_000L,
            4_149_662_400_000L, 16_725_268_800_000L, 16_740_907_200_000L, 253_386_446_400_000L, 316_531_972_800_000L, 316_517_414_400_000L,
            3_895_857_813_067_200_000L, 3_895_857_798_595_200_000L, Long.MAX_VALUE - 3_600_001L, Long.MAX_VALUE - 50_400_001L};
    static final int[] OFFSETS = {0, 1_000, -1_000, 3_600_000, -3_600_000, 19_800_000, -12 * 3_600_000, 14 * 3_600_000,
            18 * 3_600_000, -18 * 3_600_000, 20_700_000};

    public static void main(String[] args) {
        StringBuilder out = new StringBuilder();
        for (String zone : ZONES) {
            var rules = ZoneId.of(zone).getRules();
            TimeZone legacy = TimeZone.getTimeZone(zone);
            for (long l : INSTANTS) {
                out.append("offset ").append(zone).append(' ').append(l).append(' ')
                        .append(rules.getOffset(Instant.ofEpochMilli(l)).getTotalSeconds() * 1000L).append(' ').append(legacy.getOffset(l))
                        .append('\n');
            }
        }
        for (int offset : OFFSETS) {
            SimpleDateFormat f = new SimpleDateFormat("dd MMMM yyyy", Locale.US);
            f.setTimeZone(new SimpleTimeZone(offset, "vectors"));
            for (long l : INSTANTS) {
                LocalDate d = Instant.ofEpochMilli(l).atZone(ZoneOffset.ofTotalSeconds(offset / 1000)).toLocalDate();
                out.append("date ").append(offset).append(' ').append(l).append(' ').append(d.getYear()).append(' ')
                        .append(d.getMonthValue()).append(' ').append(d.getDayOfMonth()).append(' ').append(f.format(new Date(l)))
                        .append('\n');
            }
        }
        int[][] levels = {{}, {1}, {99, 99, 99}, {Integer.MAX_VALUE, 1}, {Integer.MIN_VALUE, -1}, {-5, 3}};
        for (int[] l : levels) {
            StringBuilder list = new StringBuilder();
            for (int v : l) {
                list.append(list.isEmpty() ? "" : ",").append(v);
            }
            out.append("total ").append(list.isEmpty() ? "-" : list).append(' ').append(LoginHistory.total(l)).append('\n');
        }
        String[] texts = {"", "a", "a".repeat(256), "a".repeat(257), "a".repeat(255) + "\uD83D\uDE00", "a".repeat(254) + "\uD83D\uDE00b",
                "a".repeat(256) + "\uD83D\uDE00", "\u00e9".repeat(300), "\uD83D\uDE00".repeat(200)};
        for (String t : texts) {
            String cut = new String(LoginHistory.cut(t).getBytes(StandardCharsets.UTF_8), StandardCharsets.UTF_8);
            out.append("cut ").append(hex(t)).append(' ').append(hex(cut)).append('\n');
        }
        System.out.print(out);
    }

    /** The text's UTF-8 in hex, - for none. */
    static String hex(String s) {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        if (b.length == 0) {
            return "-";
        }
        StringBuilder h = new StringBuilder();
        for (byte x : b) {
            h.append(String.format("%02x", x));
        }
        return h.toString();
    }
}

package fastrsc.server.ops;

import java.util.List;

/**
 * How bad a log line is, and how journald is told: a line on standard error that starts with {@code <3>}, {@code <4>}
 * or {@code <6>} is filed at that syslog priority (error, warning, info; sd-daemon(3), journald's
 * {@code SyslogLevelPrefix}). The engine's lines carry no level of their own, so a line is judged by how it starts.
 * Under systemd, whose units set {@code JOURNAL_STREAM}, each world's lines also go to standard error with their
 * priority and the world's name, so {@code journalctl -p warning} reads every world's problems.
 */
public final class Journal {

    /** A line's level. */
    public enum Level {
        ERROR("<3>"), WARN("<4>"), INFO("<6>");

        final String prefix;

        Level(String prefix) {
            this.prefix = prefix;
        }

        /** journald's priority prefix. */
        public String prefix() {
            return prefix;
        }
    }

    /** Whether lines go to the journal: under systemd, unless {@code -Dfastrsc.journal=false}. */
    public static final boolean ON = System.getenv("JOURNAL_STREAM") != null && !"false".equals(System.getProperty("fastrsc.journal"));

    private static final List<String> ERRORS_FIRST = List.of("ERROR", "game thread died", "exception in server tick", "Exception",
            "Error ", "could not ", "let ", "fenced");
    private static final List<String> ERRORS_ANYWHERE = List.of(": could not ", " refused ", ": a beat failed");
    private static final List<String> WARNINGS_FIRST = List.of("NOT BUILT", "UNREACHABLE", "Tick ", "Packet ", "content: ");
    private static final List<String> WARNINGS_ANYWHERE = List.of("out of reach", "beat again after", "reached again", "answers again");

    private Journal() {}

    public static Level level(String line) {
        for (String e : ERRORS_FIRST) {
            if (line.startsWith(e)) {
                return Level.ERROR;
            }
        }
        for (String e : ERRORS_ANYWHERE) {
            if (line.contains(e)) {
                return Level.ERROR;
            }
        }
        for (String w : WARNINGS_FIRST) {
            if (line.startsWith(w)) {
                return Level.WARN;
            }
        }
        for (String w : WARNINGS_ANYWHERE) {
            if (line.contains(w)) {
                return Level.WARN;
            }
        }
        return Level.INFO;
    }

    /** {@code line} to the journal at its level, named for {@code who}; nothing outside systemd. */
    public static void line(String who, String line) {
        if (ON) {
            System.err.println(level(line).prefix + "[" + who + "] " + line);
        }
    }
}

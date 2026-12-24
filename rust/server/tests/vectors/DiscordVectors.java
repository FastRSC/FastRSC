import com.sun.net.httpserver.HttpServer;
import fastrsc.server.ops.DiscordWebhooks;
import fastrsc.server.ops.OpsEvent;
import fastrsc.world.config.ServerConfig;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.TimeZone;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.LongSupplier;

/**
 * Writes the vectors tests/ops.rs holds the Rust Discord webhooks to, from the Java server's own class: a fixed list of
 * operator events of every kind given to a sink under confs that want every webhook, one of them, none, and one whose
 * webhook is no URL; and the website's sink. Each sink posts to an HTTP server of the program's own, whose bodies are
 * written by webhook in the order they came, after the lines the sink logged. The stamps are in UTC.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/DiscordVectors.java >
 * rust/server/tests/vectors/discord.txt}
 */
public final class DiscordVectors {

    static final long AT = 1_767_225_600_000L;
    static final String[] PATHS = {"/staff", "/monitoring", "/naughty", "/general", "/auction", "/report", "/down"};
    static final List<String[]> POSTED = Collections.synchronizedList(new ArrayList<>());
    static final AtomicLong CLOCK = new AtomicLong();

    static Instant at(int seconds) {
        return Instant.ofEpochMilli(AT + seconds * 1000L);
    }

    static StackTraceElement[] trace(int n, int width) {
        StackTraceElement[] out = new StackTraceElement[n];
        for (int i = 0; i < n; i++) {
            out[i] = new StackTraceElement("fastrsc.c" + "x".repeat(width) + i, "m" + i, "F" + i + ".java", i * 7);
        }
        return out;
    }

    static Throwable failure(String text, StackTraceElement[] trace) {
        Throwable t = new Throwable() {
            @Override
            public String toString() {
                return text;
            }
        };
        t.setStackTrace(trace);
        return t;
    }

    /** The events, a step of the clock before some of them: each a {@code Long} for the clock or an event. */
    static List<Object> steps() {
        List<Object> out = new ArrayList<>();
        out.add(new OpsEvent.StaffCommand(at(0), "World \"1\"", 0, "Admin Guy", 120, 648,
                "::give \"x\" \\ 1\n2\t3\u0001\u001f\b\f\r \u00e9 \ud83d\ude00 \u007f"));
        for (int group : new int[] {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, -1}) {
            out.add(new OpsEvent.StaffCommand(at(group + 2), "W", group, "P" + group, group, -group, "::g " + group));
        }
        out.add(new OpsEvent.StaffAction(at(20), "W", 2, "Mod", "banned a, b, c"));
        StringBuilder accounts = new StringBuilder();
        for (int i = 0; i < 400; i++) {
            accounts.append(i == 0 ? "" : ", ").append("account").append(i);
        }
        out.add(new OpsEvent.StaffAction(at(21), "W", 3, "P", accounts.toString()));
        out.add(new OpsEvent.StaffAction(at(22), "W", 3, "P", "x".repeat(4000)));
        out.add(new OpsEvent.StaffAction(at(0), "W", 2, "P", "a".repeat(1866) + "\ud83d\ude00" + "b".repeat(100)));
        out.add(new OpsEvent.StaffAction(at(0), "W", 2, "P", "a".repeat(1864) + ", " + "b".repeat(100)));
        out.add(new OpsEvent.StaffAction(at(0), "W", 2, "P", "a".repeat(1865) + ", " + "b".repeat(100)));
        out.add(new OpsEvent.StaffAction(at(0), "W", 2, "P", ", " + "b".repeat(3000)));
        out.add(new OpsEvent.StaffAction(at(0), "W", 2, "P", "c".repeat(1867)));
        out.add(new OpsEvent.StaffAction(at(0), "W", 2, "P", "c".repeat(1868)));
        out.add(new OpsEvent.StaffAction(at(0), "W", 2, "Q".repeat(1900), "short, text"));
        out.add(new OpsEvent.Failure(at(30), "W", failure("java.lang.RuntimeException: a \"quoted\" \\ failure\nline", trace(2, 0))));
        out.add(new OpsEvent.Failure(at(31), "W", failure("java.lang.RuntimeException: long", trace(60, 10))));
        out.add(new OpsEvent.Failure(at(32), "W", failure("java.lang.IllegalStateException", new StackTraceElement[0])));
        StackTraceElement[] cut = {new StackTraceElement("c" + "y".repeat(1497) + "\ud83d\ude00", "m", "F.java", 1)};
        out.add(new OpsEvent.Failure(at(33), "W", failure("java.lang.Error: \u00e9", cut)));
        out.add(1_000_000L);
        out.add(new OpsEvent.ServerBehind(at(40), "W", "dropped: within the hour of the start"));
        out.add(3_600_000L);
        out.add(new OpsEvent.ServerBehind(at(41), "World \"1\"", "Tick 5 took 900 ms \"slow\"\nsecond line"));
        out.add(7_199_999L);
        out.add(new OpsEvent.Monitoring(at(42), "W", "dropped: within the hour"));
        out.add(7_200_000L);
        out.add(new OpsEvent.Monitoring(at(43), "W", "Profiling information requested by **x** for world **W**:\n\n\"a\"\t1"));
        out.add(7_200_001L);
        out.add(new OpsEvent.ServerBehind(at(44), "W", "dropped"));
        out.add(new OpsEvent.CrossChat(at(50), "W", "[InGame] Bob: hello"));
        out.add(new OpsEvent.FilteredMessage(at(60), "W", "Bob", 100, 200, "public chat", "flagged text", "flagged text",
                List.of("badword: x", "leet \"1337\"")));
        out.add(new OpsEvent.FilteredMessage(at(61), "W", "Bob", 100, 200, "public chat", "you are a \"bad\" word",
                "you are a ***** word", List.of("badword: bad")));
        out.add(new OpsEvent.FilteredMessage(at(62), "W", "Bob", 1, 2, "private messages to Alice", "bad", "***", List.of("badword: bad")));
        out.add(new OpsEvent.FilteredMessage(at(63), "W", "Bob", 1, 2, "global chat", "bad\nline", "***\nline", List.of()));
        out.add(new OpsEvent.FilteredMessage(at(64), "W", "Bob", 1, 2, "clan chat", "x", "Cabbage",
                List.of("error filtering string: java.lang.StringIndexOutOfBoundsException")));
        out.add(new OpsEvent.AlertWords(at(70), "W", "Bob", 5, 6, "public chat", "alert1 and alert2", List.of("alert1", "alert2")));
        out.add(new OpsEvent.AlertWords(at(71), "W", "Bob", 5, 6, "clan chat", "alert1", List.of("alert1")));
        out.add(new OpsEvent.AlertWords(at(72), "W", "Bob", 5, 6, "private messages to Carol", "alert1", List.of("alert1")));
        out.add(new OpsEvent.BabyModeFiltered(at(80), "W", "Newbie", 7, 8, "public chat", "hi \"all\""));
        out.add(new OpsEvent.BabyModeFiltered(at(81), "W", "Newbie", 7, 8, "global chat", "hi"));
        out.add(new OpsEvent.BabyModeFiltered(at(82), "W", "Newbie", 7, 8, "private messages to Dan", "hi"));
        out.add(new OpsEvent.FilterWordChanged(at(90), "W", "Mod", "goodword", "nice", true));
        out.add(new OpsEvent.FilterWordChanged(at(91), "W", "Mod", "badword", "b\"a\"d", false));
        out.add(new OpsEvent.FilterWordChanged(at(92), "W", "Mod", "alertword", "alert", true));
        out.add(new OpsEvent.SpaceFilteringChanged(at(93), "W", "Mod", true));
        out.add(new OpsEvent.SpaceFilteringChanged(at(94), "W", "Mod", false));
        out.add(new OpsEvent.BabyModeChanged(at(95), "W", "Mod", 5));
        out.add(new OpsEvent.BabyModeChanged(at(96), "W", "Mod", 0));
        out.add(new OpsEvent.BabyModeChanged(at(97), "W", "Mod", -1));
        return out;
    }

    static ServerConfig.Discord conf(String base, boolean auction, boolean staff, boolean monitoring, boolean report, boolean naughty,
            boolean general, boolean bot, boolean downtime) {
        return new ServerConfig.Discord(base + "/auction", base + "/staff", base + "/monitoring", base + "/report", base + "/naughty",
                base + "/general", 5, auction, staff, monitoring, report, naughty, general, bot, "localhost", false, false, 0, 0,
                base + "/down", downtime);
    }

    static void run(PrintStream out, String name, ServerConfig.Discord conf, List<Object> steps) throws Exception {
        out.println("== " + name + " wanted=" + DiscordWebhooks.wanted(conf));
        List<String> log = Collections.synchronizedList(new ArrayList<>());
        POSTED.clear();
        CLOCK.set(0);
        DiscordWebhooks sink = new DiscordWebhooks(conf, "Vectors", Path.of("no-such-data-root"), log::add);
        Field clock = DiscordWebhooks.class.getDeclaredField("wallClock");
        clock.setAccessible(true);
        clock.set(sink, (LongSupplier) CLOCK::get);
        for (Object step : steps) {
            if (step instanceof Long l) {
                CLOCK.set(l);
            } else {
                sink.accept((OpsEvent) step);
            }
        }
        sink.close();
        written(out, log);
    }

    static void written(PrintStream out, List<String> log) {
        for (String line : log) {
            out.println("log " + line);
        }
        for (String path : PATHS) {
            synchronized (POSTED) {
                for (String[] p : POSTED) {
                    if (p[0].equals(path)) {
                        out.println("post " + p[0] + " " + p[1]);
                    }
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        PrintStream out = new PrintStream(System.out, true, StandardCharsets.UTF_8);
        HttpServer server = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 16);
        server.createContext("/", x -> {
            try (x) {
                POSTED.add(new String[] {x.getRequestURI().getPath(), new String(x.getRequestBody().readAllBytes(), StandardCharsets.UTF_8)});
                x.sendResponseHeaders(204, -1);
            }
        });
        server.start();
        String base = "http://127.0.0.1:" + server.getAddress().getPort();
        boolean[] flags = new boolean[8];
        out.println("wanted " + DiscordWebhooks.wanted(conf(base, false, false, false, false, false, false, false, false)));
        for (int i = 0; i < flags.length; i++) {
            Arrays.fill(flags, false);
            flags[i] = true;
            out.println("wanted " + i + " " + DiscordWebhooks.wanted(conf(base, flags[0], flags[1], flags[2], flags[3], flags[4], flags[5],
                    flags[6], flags[7])));
        }
        List<Object> steps = steps();
        run(out, "all", conf(base, true, true, true, true, true, true, true, true), steps);
        run(out, "staff", conf(base, false, true, false, false, false, false, false, false), steps);
        run(out, "monitoring", conf(base, false, false, true, false, false, false, false, false), steps);
        run(out, "naughty", conf(base, false, false, false, false, true, false, false, false), steps);
        run(out, "general", conf(base, false, false, false, false, false, true, false, false), steps);
        run(out, "none", conf(base, false, false, false, false, false, false, false, false), steps);
        ServerConfig.Discord bad = new ServerConfig.Discord("", "", "", "", "", base + "/general", 0, false, true, false, false, false,
                true, false, "localhost", false, false, 0, 0, "", false);
        run(out, "no url", bad, List.of(steps.get(0)));
        out.println("== website");
        List<String> log = Collections.synchronizedList(new ArrayList<>());
        POSTED.clear();
        DiscordWebhooks website = DiscordWebhooks.staffCommands(base + "/staff", "Website", Path.of("no-such-data-root"), log::add);
        website.accept((OpsEvent) steps.get(0));
        website.accept((OpsEvent) steps.get(12));
        website.close();
        written(out, log);
        server.stop(0);
    }
}

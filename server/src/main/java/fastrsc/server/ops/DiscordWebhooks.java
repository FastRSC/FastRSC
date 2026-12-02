package fastrsc.server.ops;

import fastrsc.world.config.ServerConfig;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.Arrays;
import java.util.List;
import java.util.Queue;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

/**
 * Upstream's {@code DiscordService}'s webhooks (DiscordService.java) as an {@link EventSink}: each event made into
 * upstream's line or embed and queued while the conf wants its kind, and every 50 ms a thread of its own posts the
 * queues to their webhooks as JSON (:604-686, :706-748). A world has one only when its conf wants a Discord webhook
 * or the bot ({@link #wanted}); the deployment's confs want none.
 *
 * <p>Unsupported: the Discord bot (JDA, {@code want_discord_bot} with a {@code <server name>.tok}), refused as the sink
 * is made, so a line for its channel is logged as unsent, as upstream logs it with no bot running (:350-360); the
 * event handler's profile upstream adds to a late tick's monitoring line (:548-550), which goes without it; and the
 * auction, abuse report and downtime webhooks, which nothing here sends to and which a conf that wants them is told
 * of as the sink is made.
 */
public final class DiscordWebhooks implements EventSink, Runnable {

    private static final DateTimeFormatter STAMP = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss").withZone(ZoneId.systemDefault());
    /** The embeds' colours (DiscordService.java:823, :828, :866, :929, :964, :997). */
    private static final String FLAGGED = "13851276", CENSORED = "10949120", ALERT = "16753433", GREEN = "1087508", BABY = "8942042";

    /** A message with one embed (DiscordEmbed.java:11-26), its fields JSON-quoted as made. */
    record Embed(String title, String content, String color, String description) {
        Embed {
            title = quote(title);
            content = quote(content);
            color = quote(color);
            description = quote(description);
        }
    }

    private final ServerConfig.Discord config;
    private final Consumer<String> log;
    private final Queue<String> staffCommandRequests = new ConcurrentLinkedQueue<>();
    private final Queue<String> monitoringRequests = new ConcurrentLinkedQueue<>();
    private final Queue<Embed> naughtyWordsRequests = new ConcurrentLinkedQueue<>();
    private final Queue<String> generalLogs = new ConcurrentLinkedQueue<>();
    private final ScheduledExecutorService sender;
    private long monitoringLastUpdate;
    /** The wall clock the monitoring limit reads (DiscordService.java:553); a test sets its own. */
    java.util.function.LongSupplier wallClock = System::currentTimeMillis;

    /** Server.java:276-285: a conf that wants any of the webhooks or the bot, each of which also needs its URL or channel. */
    public static boolean wanted(ServerConfig.Discord d) {
        return d.wantDiscordBot() || d.wantDiscordAuctionUpdates() || d.wantDiscordMonitoringUpdates() || d.wantDiscordReportAbuseUpdates()
                || d.wantDiscordStaffCommands() || d.wantDiscordNaughtyWordsUpdates() || d.wantDiscordDowntimeReports()
                || d.wantDiscordGeneralLogging();
    }

    /**
     * DiscordService.java:69-99, :739-748: with the bot wanted, the token file looked for in the working directory, the
     * data root here; then the sender started.
     */
    public DiscordWebhooks(ServerConfig.Discord config, String serverName, Path dataRoot, Consumer<String> log) {
        this.config = config;
        this.log = log;
        String bot = fastrsc.server.UnsupportedSettings.discordBot(config, serverName, dataRoot);
        if (bot != null) {
            throw new fastrsc.world.config.ConfigException(bot);
        }
        if (config.wantDiscordBot()) {
            log.accept(serverName + ".tok not found. Cannot start bot.");
            log.accept("gitlab.pat not found. Cannot start gitlab API.");
        }
        if (config.wantDiscordAuctionUpdates()) {
            log.accept("want_discord_auction_updates is unsupported: auction sales and cancellations are not posted to Discord");
        }
        if (config.wantDiscordReportAbuseUpdates()) {
            log.accept("want_discord_report_abuse_updates is unsupported: abuse reports are not posted to Discord; they are kept in"
                    + " abuse_reports");
        }
        if (config.wantDiscordDowntimeReports()) {
            log.accept("want_discord_downtime_reports is unsupported: this server has no offline monitor to report a downtime");
        }
        sender = Executors.newSingleThreadScheduledExecutor(r -> Thread.ofPlatform().name(serverName + " : DiscordServiceThread").daemon().unstarted(r));
        sender.scheduleAtFixedRate(this, 0, 50, TimeUnit.MILLISECONDS);
    }

    /** A sink that posts to the staff commands' webhook at {@code url} alone, as {@code serverName}: the website's. */
    public static DiscordWebhooks staffCommands(String url, String serverName, Path dataRoot, Consumer<String> log) {
        return new DiscordWebhooks(new ServerConfig.Discord("", url, "", "", "", "", 0, false, true, false, false, false, false, false, "",
                false, false, 0, 0, "", false), serverName, dataRoot, log);
    }

    @Override
    public void accept(OpsEvent event) {
        switch (event) {
            case OpsEvent.StaffCommand e -> staffCommand(String.format("%s %s %s %s: %s used command: %s", stamp(e), "[" + e.world() + "]",
                    groupName(e.group()), e.player(), "[X: " + e.x() + ", Y: " + e.y() + "]", e.command()));
            case OpsEvent.StaffAction e -> staffAction(e);
            case OpsEvent.Failure e -> {
                String trace = Arrays.toString(e.error().getStackTrace());
                String text = "```" + e.error() + " " + trace.substring(0, Math.min(1500, trace.length())) + "```";
                generalLog(String.format("%s %s %s: %s", stamp(e), "[" + e.world() + "]", "[ERROR]", text.replaceAll("\"", "")));
            }
            case OpsEvent.ServerBehind e -> monitoring("**=== " + e.world() + "===**\n" + e.line());
            case OpsEvent.Monitoring e -> monitoring(e.text());
            case OpsEvent.CrossChat e -> log.accept("Discord Bot could not send message to CROSS_CHAT_CHANNEL.");
            case OpsEvent.FilteredMessage e -> filtered(e);
            case OpsEvent.AlertWords e -> {
                if (naughtyWords(e.context())) {
                    StringBuilder main = said(e.player(), " sent the following message to **", e.context(), e.x(), e.y(), e.typed());
                    main.append("\n\n```\n**Alertwords found:**\n```\n");
                    for (String word : e.words()) {
                        main.append(word).append("\n");
                    }
                    main.append("```");
                    naughtyWordsRequests.add(new Embed("**===  Message by " + e.player() + " contained alertword on " + e.world() + "  ===**",
                            "", ALERT, main.toString()));
                }
            }
            case OpsEvent.BabyModeFiltered e -> {
                if (naughtyWords(e.context())) {
                    StringBuilder main = said(e.player(), " sent the following message to **", e.context(), e.x(), e.y(), e.typed());
                    main.append("```\n");
                    naughtyWordsRequests.add(new Embed("**===  Message by " + e.player() + " was filtered on " + e.world()
                            + " due to **Baby Mode**  ===**", "", BABY, main.toString()));
                }
            }
            case OpsEvent.FilterWordChanged e -> {
                if (config.wantDiscordNaughtyWordsUpdates()) {
                    String main = "**" + e.player() + "** " + (e.added() ? "added" : "removed") + " the word **" + e.word() + "** "
                            + (e.added() ? "to" : "from") + " **" + e.list() + "s.txt**"
                            + "\n\nThis change was made on the **" + e.world() + "** server, but will take effect on all servers with filtering"
                            + " enabled either when they reboot, or if the command **::syncgoodwordsbadwords** aka **::sgb** is run.";
                    String title = "**===  " + e.list() + (e.added() ? " added by " : " removed by ") + e.player() + "   ===**";
                    naughtyWordsRequests.add(new Embed(title, "", GREEN, main));
                }
            }
            case OpsEvent.SpaceFilteringChanged e -> {
                if (config.wantDiscordNaughtyWordsUpdates()) {
                    naughtyWordsRequests.add(new Embed("", "", GREEN, "**" + e.player() + "** " + (e.on() ? "enabled" : "disabled")
                            + " **S P A C E   F I L T E R I N G** " + "\n\nThis change was made on the **" + e.world() + "** server."));
                }
            }
            case OpsEvent.BabyModeChanged e -> {
                if (config.wantDiscordNaughtyWordsUpdates()) {
                    String change = e.threshold() > 0 ? "** set Baby Mode level threshold to: **" + e.threshold() + "**" : "** disabled Baby Mode.";
                    naughtyWordsRequests.add(new Embed("", "", GREEN, "**" + e.player() + change + "\n\nThis change was made on the **"
                            + e.world() + "** server."));
                }
            }
        }
    }

    private static String stamp(OpsEvent e) {
        return "[" + STAMP.format(e.at()) + "]";
    }

    /** Group.java:34-52. */
    static String groupName(int group) {
        return switch (group) {
            case 0, 1 -> "Admin";
            case 2, 3 -> "Mod";
            case 5, 7 -> "Event";
            case 8 -> "Pmod";
            default -> "";
        };
    }

    /** DiscordService.java:465-469. */
    private void staffCommand(String line) {
        if (config.wantDiscordStaffCommands()) {
            staffCommandRequests.add(line);
        }
    }

    /** DiscordService.java:471-501: split under Discord's 2,000 characters, at a ", " where it can. */
    private void staffAction(OpsEvent.StaffAction e) {
        String prefix = String.format("%s %s %s %s: ", stamp(e), "[" + e.world() + "]", groupName(e.group()), e.player());
        String message = e.text();
        int chunkLen = 1900 - prefix.length();
        if (chunkLen <= 0 || message.length() <= chunkLen) {
            staffCommand(prefix + message);
            return;
        }
        int start = 0;
        while (start < message.length()) {
            int end = Math.min(start + chunkLen, message.length());
            if (end < message.length()) {
                int boundary = message.lastIndexOf(", ", end);
                if (boundary > start) {
                    end = boundary + 2;
                }
            }
            staffCommand(prefix + message.substring(start, end));
            start = end;
        }
    }

    /** DiscordService.java:542-546. */
    private void generalLog(String line) {
        if (config.wantDiscordGeneralLogging()) {
            generalLogs.add(line);
        }
    }

    /**
     * DiscordService.java:552-559: none within an hour of the last, on the wall clock. Upstream adds 3,600 to the
     * milliseconds, so its hourly limit is 3.6 s; an hour is a deliberate deviation (design §2, U94).
     */
    private synchronized void monitoring(String message) {
        long now = wallClock.getAsLong();
        if (config.wantDiscordMonitoringUpdates() && now >= monitoringLastUpdate + 3600 * 1000) {
            monitoringRequests.add(message);
            monitoringLastUpdate = now;
        }
    }

    /** DiscordService.java:770-775, :793-797: never a private message's. */
    private boolean naughtyWords(String context) {
        return config.wantDiscordNaughtyWordsUpdates() && !context.contains("private messages");
    }

    /** DiscordService.java:799-816, :852-866: who said what, where. */
    private static StringBuilder said(String player, String verb, String context, int x, int y, String typed) {
        StringBuilder main = new StringBuilder("**").append(player).append("**").append(verb).append(context);
        if (context.equals("public chat")) {
            main.append("** near (").append(x).append(", ").append(y).append("):");
        } else {
            main.append(":**");
        }
        return main.append("\n```\n").append(typed);
    }

    /** DiscordService.java:780-842. */
    private void filtered(OpsEvent.FilteredMessage e) {
        if (!naughtyWords(e.context())) {
            return;
        }
        StringBuilder main = said(e.player(), " attempted to send the following message to **", e.context(), e.x(), e.y(), e.typed());
        String title;
        String colour;
        if (e.typed().equals(e.sent())) {
            main.append("\n\n```\n**Their message was sent unaltered.**\n");
            title = "**===  Message by " + e.player() + " was flagged on " + e.world() + "  ===**";
            colour = FLAGGED;
        } else {
            main.append("\n\n```\n**This message was sent instead:**\n```\n").append(e.sent()).append("\n\n```");
            title = "**===  Message by " + e.player() + " was censored on " + e.world() + "  ===**";
            colour = CENSORED;
        }
        main.append("\n**Filtering rules triggered:**\n```\n");
        for (String problem : e.problems()) {
            main.append(problem).append("\n");
        }
        main.append("```");
        naughtyWordsRequests.add(new Embed(title, "", colour, main.toString()));
    }

    /** DiscordService.java:706-737: each queue to its webhook in turn; a failure logged, the rest left for the next run. */
    @Override
    public void run() {
        String message;
        Embed embed;
        try {
            while ((message = staffCommandRequests.poll()) != null) {
                // A staff line carries what staff typed; Discord pings no one for it, a deliberate deviation (design §2, D-staff-posts-ping-no-one).
                post(config.discordStaffCommandsWebhookUrl(), String.format("{\"content\": \"%s\", \"allowed_mentions\": {\"parse\": []}}",
                        quote(message)));
            }
            while ((message = monitoringRequests.poll()) != null) {
                post(config.discordMonitoringWebhookUrl(), String.format("{\"content\": \"%s\"}", quote(message)));
            }
            while ((embed = naughtyWordsRequests.poll()) != null) {
                post(config.discordNaughtyWordsWebhookUrl(), String.format("{ \"content\": \"%s\", \"embeds\": [ {" + " \"title\": \"%s\","
                        + " \"color\": %s," + " \"description\": \"%s\" } ] }", embed.content(), embed.title(), embed.color(), embed.description()));
            }
            while ((message = generalLogs.poll()) != null) {
                post(config.discordGeneralWebhookUrl(), String.format("{\"content\": \"%s\"}", quote(message)));
            }
        } catch (Exception e) {
            log.accept("Discord: " + e);
        }
    }

    /** DiscordService.java:750-766: the sender stopped, what is queued sent once more, then dropped. */
    @Override
    public void close() {
        sender.shutdown();
        try {
            if (!sender.awaitTermination(1, TimeUnit.MINUTES)) {
                sender.shutdownNow();
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        run();
        staffCommandRequests.clear();
        monitoringRequests.clear();
        naughtyWordsRequests.clear();
        generalLogs.clear();
    }

    /** The POST, its answer's status read and nothing more, a failure to connect or write logged (DiscordService.java:612-644). */
    private void post(String webhookUrl, String body) throws Exception {
        HttpURLConnection http = (HttpURLConnection) URI.create(webhookUrl).toURL().openConnection();
        http.addRequestProperty("User-Agent", "openrsc");
        http.setRequestMethod("POST");
        http.setDoOutput(true);
        http.setUseCaches(false);
        byte[] out = body.getBytes(StandardCharsets.UTF_8);
        http.setFixedLengthStreamingMode(out.length);
        http.setRequestProperty("Content-Type", "application/json; charset=UTF-8");
        try {
            http.connect();
            try (OutputStream os = http.getOutputStream()) {
                os.write(out);
            }
            http.getResponseCode();
        } catch (Exception e) {
            log.accept("Discord: " + e);
        } finally {
            http.disconnect();
        }
    }

    /**
     * log4j's {@code JsonUtils.quoteAsString} (org/apache/logging/log4j/core/util/JsonUtils.java), which upstream quotes
     * with: a quote and a backslash escaped, the control characters as {@code \b \t \n \f \r} or a six-character
     * escape of their code in upper-case hex.
     */
    static String quote(String input) {
        StringBuilder out = new StringBuilder(input.length() + 8);
        for (int i = 0; i < input.length(); i++) {
            char c = input.charAt(i);
            switch (c) {
                case '"' -> out.append("\\\"");
                case '\\' -> out.append("\\\\");
                case '\b' -> out.append("\\b");
                case '\t' -> out.append("\\t");
                case '\n' -> out.append("\\n");
                case '\f' -> out.append("\\f");
                case '\r' -> out.append("\\r");
                default -> {
                    if (c < 0x20) {
                        out.append(String.format("\\u%04X", (int) c));
                    } else {
                        out.append(c);
                    }
                }
            }
        }
        return out.toString();
    }

    /** What each queue holds, for tests. */
    List<Integer> queued() {
        return List.of(staffCommandRequests.size(), monitoringRequests.size(), naughtyWordsRequests.size(), generalLogs.size());
    }
}

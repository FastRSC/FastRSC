package fastrsc.server;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Consumer;
import java.util.function.Supplier;

/**
 * Upstream's system update: the shutdown and restart countdowns (Server.java:981-1049), {@code closeProcess} over every
 * world of this JVM (Server.java:169-194) and the daily shutdown (Server.java:900-920, DailyShutdownEvent.java,
 * DailyEvent.java). A countdown that ends marks the world shutting down; the host that ticks it live stops it then,
 * as upstream's main thread does at its next poll (Server.java:231-241, :320-329), and starts it again for a restart. A
 * host stepping the world in lockstep stops nothing, as the reference's embedded boot has no such thread.
 */
public final class Countdown {

    /** Every world's countdown in this JVM, as upstream's {@code serversList} is every server of its process. */
    private static final Set<Countdown> WORLDS = ConcurrentHashMap.newKeySet();

    /**
     * The status a JVM exits with once its worlds have stopped for the daily shutdown, which its host is to start
     * again: upstream leaves that to a cron (uranium.conf:71), the systemd unit restarts this status.
     */
    public static final int DAILY_REBOOT_STATUS = 3;
    private static volatile boolean dailyReboot;

    private final GameWorld world;
    private final Supplier<List<Player>> players;
    private final Consumer<Runnable> onGameThread;
    /** {@code shutdownEvent}: set once a countdown starts, and never cleared while the world runs. */
    private volatile Event event;
    private volatile boolean shuttingDown;
    private volatile boolean restarting;

    /**
     * @param players the world list in index order, {@code World.getPlayers()}
     * @param onGameThread runs work on this world's game thread between its ticks, for another world's {@code closeProcess}
     */
    public Countdown(GameWorld world, Supplier<List<Player>> players, Consumer<Runnable> onGameThread) {
        this.world = world;
        this.players = players;
        this.onGameThread = onGameThread;
    }

    /** The status a JVM whose worlds have all stopped exits with: 0, or {@link #DAILY_REBOOT_STATUS} after the daily shutdown. */
    public static int exitStatus() {
        return dailyReboot ? DAILY_REBOOT_STATUS : 0;
    }

    /** The world joins the JVM's list as it boots. */
    public void register() {
        WORLDS.add(this);
    }

    /** The world leaves it as it stops. */
    public void deregister() {
        WORLDS.remove(this);
    }

    /** {@code Server.shutdown} (Server.java:981-1010): false while a countdown is already under way. */
    @CheckResult
    public boolean shutdown(int seconds) {
        return start(seconds, false);
    }

    /** {@code Server.restart} (Server.java:1012-1042). */
    @CheckResult
    public boolean restart(int seconds) {
        return start(seconds, true);
    }

    @CheckResult
    private boolean start(int seconds, boolean restart) {
        if (event != null) {
            return false;
        }
        world.log(restart ? "Server restart requested" : "Server shutdown requested");
        Event e = new Event(seconds * 1000 / world.gameTick, restart);
        event = e;
        world.events.add(e);
        return true;
    }

    /** {@code getTimeUntilShutdown} (Server.java:1044-1049): -1 without a countdown, else the game ms left, at least 0. */
    public long timeUntilShutdown() {
        Event e = event;
        return e == null ? -1 : Math.max(e.ended - world.gameTime(), 0);
    }

    /** {@code isShuttingDown}: the countdown has run out. */
    public boolean shuttingDown() {
        return shuttingDown;
    }

    /** {@code isRestarting}: the countdown that ran out was a restart's. */
    public boolean restarting() {
        return restarting;
    }

    /**
     * {@code closeProcess} (Server.java:169-194): refused, false, while any world of this JVM counts down already; else
     * every world's players are shown the message and its shutdown starts. This world's at once, another world's on its
     * own game thread between its ticks.
     */
    public boolean closeProcess(int seconds, String message) {
        for (Countdown c : WORLDS) {
            if (c.event != null) {
                return false;
            }
        }
        if (!WORLDS.contains(this)) {
            closeHere(seconds, message);
        }
        for (Countdown c : WORLDS) {
            if (c == this) {
                closeHere(seconds, message);
            } else {
                c.onGameThread.accept(() -> c.closeHere(seconds, message));
            }
        }
        return true;
    }

    /** This world's part of {@code closeProcess} alone, as a stop of the JVM asks for it. */
    public void shutdownWithMessage(int seconds, String message) {
        closeHere(seconds, message);
    }

    /**
     * One world's part of {@code closeProcess}: a client with message boxes is shown the message in one, any other each
     * part of it split at ": % %" as a quest message (Server.java:176-187).
     */
    private void closeHere(int seconds, String message) {
        if (message != null) {
            String[] parts = message.split(": % %");
            for (Player p : players.get()) {
                if (p.profile.messageBox()) {
                    p.send(new Outbound.Box(false, message));
                } else {
                    for (String part : parts) {
                        quest(p, part);
                    }
                }
            }
        }
        world.log("Server shutdown requested by closeProcess");
        // Each caller has refused already while a countdown runs, as closeProcess does (Server.java:171-173, :190).
        var _ = shutdown(seconds);
    }

    /**
     * {@code ::update}'s message (Admins.java:891-920): the minutes and seconds, and the reason after ": % %", which
     * {@code closeProcess} shows on a line of its own.
     */
    public static String updateMessage(int seconds, String reason) {
        int minutes = seconds / 60;
        int remainder = seconds % 60;
        return "The server will be shutting down for updates in " + (minutes > 0 ? minutes + " minute" + (minutes > 1 ? "s" : "") + " " : "")
                + (remainder > 0 ? remainder + " second" + (remainder > 1 ? "s" : "") : "")
                + (reason == null || reason.isEmpty() ? "" : ": % % " + reason);
    }

    /** {@code playerServerMessage(MessageType.QUEST, ...)}: type 3, which a client of 204 or below shows after "@que@". */
    private static void quest(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, 3, text));
    }

    /**
     * The countdown, a {@code FinitePeriodicEvent} of one tick an iteration (FinitePeriodicEvent.java): it runs its
     * iterations and one more, each tick from the one after it was made. Every tenth tick each player is sent the time
     * left, a client with the system update timer (185 and above, and the custom client) as the packet, any other every
     * fiftieth tick as a system message. Its last run marks the world shutting down.
     */
    private final class Event extends GameEvent {
        private final int iterations;
        private final boolean restart;
        private final long ended;
        private int ticksElapsed;
        private int iterationsElapsed;

        Event(int iterations, boolean restart) {
            super(null, "Server shut down", Dedup.ONE_PER_SERVER, 1);
            this.iterations = iterations;
            this.restart = restart;
            this.ended = world.gameTime() + (long) iterations * world.gameTick;
        }

        @Override
        protected void run() {
            int secs = (int) (Math.max(ended - world.gameTime(), 0) / 1000);
            if (ticksElapsed % 10 == 0) {
                for (Player p : players.get()) {
                    if (p.profile.systemUpdateTimer()) {
                        p.send(new Outbound.SystemUpdate(secs, iterations - ticksElapsed));
                    } else if (ticksElapsed % 50 == 0) {
                        systemMessage(p, (restart ? "System update in: " : "System update in ") + formatTime(secs));
                    }
                }
            }
            if (ticksElapsed >= iterations) {
                shuttingDown = true;
                if (restart) {
                    restarting = true;
                }
            }
            ticksElapsed++;
            if (iterationsElapsed == iterations) {
                stop();
            }
            iterationsElapsed++;
        }
    }

    /** {@code ActionSender.sendSystemMessage} (ActionSender.java:1224-1231): the line four times, in four colours. */
    private static void systemMessage(Player p, String message) {
        String line = "SYSTEM MESSAGE: " + message;
        for (String colour : new String[] {"@red@", "@yel@", "@gre@", "@cya@"}) {
            p.send(new Outbound.ServerMessage(0, 0, colour + line));
        }
    }

    /** {@code StringUtil.formatTime} (StringUtil.java:278-292): "1:01", "4:03:59". */
    static String formatTime(int time) {
        int hrs = time / 3600;
        int mins = (time % 3600) / 60;
        int secs = time % 60;
        String ret = "";
        if (hrs > 0) {
            ret += hrs + ":" + (mins < 10 ? "0" : "");
        }
        ret += mins + ":" + (secs < 10 ? "0" : "");
        return ret + secs;
    }

    /**
     * {@code Server.dailyShutdownEvent} after each tick (Server.java:900-920): with {@code want_auto_server_shutdown}, a
     * {@code DailyShutdownEvent} of one day at {@code restart_hour} whenever the store holds none.
     */
    public void afterTick() {
        if (!world.config.game().wantAutoServerShutdown()) {
            return;
        }
        if (world.events.hasType(Daily.class)) {
            return;
        }
        world.events.add(new Daily(1, world.config.game().restartHour()));
    }

    /**
     * {@code DailyShutdownEvent} over {@code DailyEvent} (DailyEvent.java:25-58): a {@code DelayedEvent} of a second,
     * which runs its action once the wall clock's seconds pass a day after its stamp: the stamp is {@code hour} o'clock
     * (UTC, as {@code now % 86400} reads it) of today, or of yesterday before that hour.
     */
    private final class Daily extends GameEvent {
        private final int lifeTime;
        private final long started;
        private long timestamp;

        Daily(int lifeTime, int hour) {
            super(null, "Daily Shutdown Event", Dedup.ALLOW_MULTIPLE, (int) Math.ceil(1000.0 / world.gameTick));
            long now = (long) (world.wallTime() / 1000D);
            if (hour < 0 || hour > 24) {
                world.log("DailyEvent is trying to create an hour offset that does not lie within a day.");
            }
            this.lifeTime = lifeTime;
            short currentHour = (short) ((now % 86400) / 3600D);
            short currentMinute = (short) ((now % 3600) / 60D);
            short currentSecond = (short) (now % 60);
            this.timestamp = now - (currentHour * 3600L) - ((24 - hour) * 3600L) - (currentMinute * 60L) - currentSecond
                    + ((currentHour > hour || (currentHour == hour && currentMinute > 0)) ? 86400 : 0);
            this.started = timestamp;
        }

        @Override
        protected void run() {
            if ((long) (world.wallTime() / 1000D) - timestamp < 86400) {
                return;
            }
            timestamp += 86400;
            action();
            if (lifeTime - (timestamp - started) / 86400 <= 0) {
                stop();
            }
        }

        /**
         * DailyShutdownEvent.java:28-40: a minute's {@code closeProcess} titled "Daily Reboot". Its line to admins needs
         * {@code DEBUG}, which no key and no plugin sets (ServerConfiguration.java:22).
         */
        private void action() {
            world.log("Server shutdown (closeProcess) requested by DailyShutdownEvent");
            if (closeProcess(60, "Daily Reboot")) {
                dailyReboot = true;
            }
        }
    }
}

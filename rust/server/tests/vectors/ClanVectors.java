import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.ClanTables;
import fastrsc.server.player.Clans;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.rng.Streams;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.ClanBook;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.ClanState;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.PrintStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.List;
import java.util.Locale;
import java.util.Random;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.function.Supplier;

/**
 * Writes the clans' vectors from the Java server's own classes: a world not populated, players built field by field and
 * put in its world list and regions, then the clan options of 199, what content's clan commands call, the logins and
 * logouts' attach and unattach, the invitations' time-outs in the event passes, the view's appearance updates, and what
 * a deployment's book hands its listener, over a book in memory, one kept in tables that record each write, and a
 * scripted one that stands for a deployment's. Each line is an operation and, after {@code " = "}, the class of what was
 * thrown or {@code ok}, every player's outbox as bytes, and what the tables or the scripted book were asked;
 * tests/clans.rs runs each operation on the Rust port and compares the answer. {@code state} is every clan and each
 * player's clan, invitation and flags.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/ClanVectors.java <data root> >
 * rust/server/tests/vectors/clans.txt}
 */
public final class ClanVectors {
    static PrintStream out;
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final HexFormat HEX = HexFormat.of();
    static Random r;

    static GameWorld world;
    static ViewUpdater updater;
    static Clans clans;
    static Method handle;
    static Method attach;
    static Method unattach;
    static Field bookField;
    static final List<Player> players = new ArrayList<>();
    static final Player[] slots = new Player[64];
    /** What the tables or the scripted book were asked since the last answer. */
    static final List<String> asked = new ArrayList<>();
    static Scripted scripted;
    static final List<ClanTables.ClanRow> stored = new ArrayList<>();

    static String hex(String s) {
        return s == null ? "~" : s.isEmpty() ? "-" : HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
    }

    static void op(String s) {
        out.println(s);
    }

    static List<Player> byIndex() {
        List<Player> list = new ArrayList<>();
        for (Player p : slots) {
            if (p != null) {
                list.add(p);
            }
        }
        return list;
    }

    static String row(ClanTables.ClanRow c) {
        StringBuilder b = new StringBuilder();
        b.append(c.id()).append(',').append(hex(c.name())).append(',').append(hex(c.tag())).append(',').append(hex(c.leader())).append(',')
                .append(c.kickSetting()).append(',').append(c.inviteSetting()).append(',').append(c.allowSearchJoin()).append(',')
                .append(c.clanPoints()).append(",[");
        for (ClanTables.MemberRow m : c.members()) {
            b.append(hex(m.username())).append(':').append(m.rank()).append(':').append(m.kills()).append(':').append(m.deaths()).append(';');
        }
        return b.append(']').toString();
    }

    /** Tables that hold what a script stored and record each write. */
    static final class Recording implements ClanTables {
        final int nextId;

        Recording(int nextId) {
            this.nextId = nextId;
        }

        @Override
        public CompletableFuture<Loaded> loadClans() {
            return CompletableFuture.completedFuture(new Loaded(List.copyOf(stored), nextId));
        }

        @Override
        public CompletableFuture<Void> createClan(ClanRow c) {
            asked.add("create:" + row(c));
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> saveClan(ClanRow c) {
            asked.add("save:" + row(c));
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> deleteClan(int id) {
            asked.add("delete:" + id);
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> updateRank(String username, int rank) {
            asked.add("rank:" + hex(username) + ":" + rank);
            return CompletableFuture.completedFuture(null);
        }
    }

    static String text(ClanOp op) {
        return switch (op) {
            case ClanOp.Create c -> "C " + c.clan() + " " + hex(c.name()) + " " + hex(c.tag()) + " " + hex(c.leader());
            case ClanOp.Join j -> "J " + j.clan() + " " + hex(j.username()) + " " + j.group() + " " + j.preferredIcon();
            case ClanOp.Leave l -> "L " + l.clan() + " " + hex(l.username());
            case ClanOp.Rank k -> "R " + k.clan() + " " + hex(k.actor()) + " " + hex(k.username()) + " " + k.rank();
            case ClanOp.Settings s -> "S " + s.clan() + " " + hex(s.actor()) + " " + s.setting() + " " + s.state();
            case ClanOp.Chat c -> "T " + c.clan() + " " + hex(c.from()) + " " + c.fromGroup() + " " + c.fromPreferredIcon() + " "
                    + hex(c.text());
        };
    }

    /** A book that stands for a deployment's: its state its own, who is online elsewhere as the script says. */
    static final class Scripted implements ClanBook {
        final ClanState state = new ClanState();
        final Set<String> elsewhere = new HashSet<>();

        @Override
        public ClanState state() {
            return state;
        }

        @Override
        public ClanState.Effect submit(ClanOp op) {
            asked.add("submit:" + text(op).replace(' ', ','));
            return state.apply(op, op.clan());
        }

        @Override
        public boolean onlineElsewhere(String username) {
            return elsewhere.contains(username.toLowerCase(Locale.ROOT));
        }

        @Override
        public boolean invite(String inviter, int inviterGroup, String invited) {
            asked.add("invite:" + hex(inviter) + ":" + inviterGroup + ":" + hex(invited));
            return elsewhere.contains(invited.toLowerCase(Locale.ROOT));
        }

        @Override
        public void note(String to, Note line) {
            asked.add("note:" + hex(to) + ":" + line.kind() + ":" + hex(line.text()));
        }

        @Override
        public void listener(Listener l) {}
    }

    /** {@code book}: {@code memory}, {@code tables} over what was stored, or {@code scripted}. */
    static void world(Path dataRoot, String conf, String book, int nextId) throws Exception {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        updater = new ViewUpdater(world);
        players.clear();
        java.util.Arrays.fill(slots, null);
        asked.clear();
        world.onlinePlayer = hash -> {
            for (Player p : byIndex()) {
                if (p.usernameHash == hash) {
                    return p;
                }
            }
            return null;
        };
        Constructor<Clans> c = Clans.class.getDeclaredConstructor(GameWorld.class);
        c.setAccessible(true);
        clans = c.newInstance(world);
        handle = Clans.class.getDeclaredMethod("handle", Player.class, Inbound.Options.class);
        handle.setAccessible(true);
        attach = Clans.class.getDeclaredMethod("attach", Player.class);
        attach.setAccessible(true);
        unattach = Clans.class.getDeclaredMethod("unattach", Player.class);
        unattach.setAccessible(true);
        bookField = Clans.class.getDeclaredField("book");
        bookField.setAccessible(true);
        scripted = book.equals("scripted") ? new Scripted() : null;
        if (book.equals("tables")) {
            clans.keepIn(new Recording(nextId), line -> {});
        }
        Backbone backbone = (Backbone) Proxy.newProxyInstance(Backbone.class.getClassLoader(), new Class<?>[] {Backbone.class},
                (proxy, method, args) -> method.getName().equals("clans") ? scripted : null);
        Method wire = Clans.class.getDeclaredMethod("wire", Backbone.class, Supplier.class);
        wire.setAccessible(true);
        wire.invoke(clans, backbone, (Supplier<List<Player>>) ClanVectors::byIndex);
        op("world " + conf + " " + book + " " + nextId);
        stored.clear();
    }

    static ClanState book() {
        try {
            return ((ClanBook) bookField.get(clans)).state();
        } catch (IllegalAccessException e) {
            throw new IllegalStateException(e);
        }
    }

    /** A clan the tables hold at boot, each member {@code name:rank}. */
    static void store(int id, String name, String tag, int[] settings, int points, String... members) {
        List<ClanTables.MemberRow> rows = new ArrayList<>();
        StringBuilder b = new StringBuilder();
        String leader = null;
        for (String m : members) {
            String[] a = m.split(":");
            rows.add(new ClanTables.MemberRow(a[0], Integer.parseInt(a[1]), rows.size(), 2 * rows.size()));
            b.append(' ').append(hex(a[0])).append(':').append(a[1]).append(':').append(rows.size() - 1).append(':').append(2 * (rows.size() - 1));
            if (a[1].equals("1")) {
                leader = a[0];
            }
        }
        stored.add(new ClanTables.ClanRow(id, name, tag, leader, settings[0], settings[1], settings[2], points, List.copyOf(rows)));
        op("store " + id + " " + hex(name) + " " + hex(tag) + " " + hex(leader) + " " + settings[0] + " " + settings[1] + " " + settings[2] + " "
                + points + b);
    }

    static int k(Player p) {
        return players.indexOf(p);
    }

    static Player player(String name, int version, int group, int x, int y) {
        int k = players.size();
        long hash = Logins.usernameToHash(name);
        Player p = new Player(name, hash, 18, world.image.definitions().prayers().size());
        players.add(p);
        p.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        p.clientVersion = version;
        ClientProfile.Family f = p.profile.family();
        int[] keys = {k + 1, 2, 3, 4};
        switch (Codecs.framing(f)) {
            case CUSTOM -> {}
            case ISAAC -> p.out.authentic(new Isaac(keys), f);
            case CLEAR, U16 -> p.out.plain(Codecs.framing(f), Codecs.generator(f, world));
        }
        p.groupId = group;
        p.x = x;
        p.y = y;
        op("player " + k + " " + hex(name) + " " + hash + " " + version + " " + group + " " + x + " " + y);
        return p;
    }

    static void blocks(Player p, Boolean value) {
        if (value == null) {
            p.cache.remove("p_block_invites");
        } else {
            p.cache.put("p_block_invites", value);
        }
        op("blocks " + k(p) + " " + (value == null ? "~" : value.toString()));
    }

    static void icon(Player p, int icon) {
        p.preferredIcon = icon;
        op("icon " + k(p) + " " + icon);
    }

    static void unregistering(Player p, boolean on) {
        p.unregistering = on;
        op("unregistering " + k(p) + " " + on);
    }

    static void move(Player p, int x, int y) {
        p.x = x;
        p.y = y;
        p.teleporting = true;
        if (in(p)) {
            world.regions.moved(p);
        }
        op("move " + k(p) + " " + x + " " + y);
    }

    static boolean in(Player p) {
        return p.index >= 0 && slots[p.index] == p;
    }

    static String takes() {
        StringBuilder b = new StringBuilder();
        for (Player p : players) {
            byte[] bytes = p.out.take();
            b.append(b.isEmpty() ? "" : "/").append(bytes.length == 0 ? "-" : HEX.formatHex(bytes));
        }
        return b.toString();
    }

    interface Call {
        void run() throws Exception;
    }

    static void tried(String line, Call c) {
        String result = "ok";
        try {
            c.run();
        } catch (InvocationTargetException e) {
            result = "!" + e.getCause().getClass().getName();
        } catch (RuntimeException e) {
            result = "!" + e.getClass().getName();
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
        op(line + " = " + result + " " + takes() + " | " + String.join("&", asked));
        asked.clear();
    }

    /** Every clan, then each player's clan, invitation, logout request and appearance flag. */
    static void state() {
        StringBuilder b = new StringBuilder();
        ClanState s = book();
        b.append(s.nextId());
        for (ClanState.Clan c : s.clans()) {
            b.append(' ').append(c.id).append(',').append(hex(c.name)).append(',').append(hex(c.tag)).append(',')
                    .append(c.leader == null ? "~" : hex(c.leader.username)).append(',').append(c.settings[0]).append('.')
                    .append(c.settings[1]).append('.').append(c.settings[2]).append(',').append(c.points).append(',').append(c.version)
                    .append(",[");
            for (ClanState.Member m : c.members) {
                b.append(hex(m.username)).append(':').append(m.rank).append(':').append(m.kills).append(':').append(m.deaths).append(';');
            }
            b.append(']');
        }
        b.append(" |");
        for (Player p : players) {
            ClanState.Clan c = clans.clanOf(p);
            b.append(' ').append(c == null ? "~" : Integer.toString(c.id)).append(clans.invited(p) ? "i" : "").append(p.unregisterRequested ? "u" : "")
                    .append(p.appearanceChanged ? "a" : "");
        }
        op("state = " + b);
    }

    static void admit(Player p, int index) {
        p.index = index;
        p.loggedIn = true;
        p.unregistering = false;
        slots[index] = p;
        world.regions.moved(p);
        tried("admit " + k(p) + " " + index, () -> attach.invoke(clans, p));
    }

    static void leave(Player p) {
        slots[p.index] = null;
        world.regions.remove(p);
        tried("leave " + k(p), () -> unattach.invoke(clans, p));
    }

    static void opt(Player p, int value, int value2, int value3, String name, String tag, String player) {
        Inbound.Options o = new Inbound.Options(Inbound.Op.INTERFACE_OPTIONS, 11, value, value2, value3, 0, 0, null, 0, 0, 0, name, tag, player);
        tried("opt " + k(p) + " " + value + " " + value2 + " " + value3 + " " + hex(name) + " " + hex(tag) + " " + hex(player),
                () -> handle.invoke(clans, p, o));
    }

    static void chat(Player p, String text) {
        tried("chat " + k(p) + " " + hex(text), () -> clans.messageChat(p, text));
    }

    static void invite(Player p, Player q) {
        tried("invite " + k(p) + " " + k(q), () -> clans.createInvite(p, q));
    }

    static void accept(Player p) {
        tried("accept " + k(p), () -> clans.accept(p));
    }

    static void join(Player p, String clan) {
        ClanState.Clan c = clans.byNameOrTag(clan);
        op("find " + hex(clan) + " = " + (c == null ? "~" : Integer.toString(c.id)));
        if (c != null) {
            tried("join " + k(p) + " " + hex(clan), () -> clans.joinRequest(c, p));
        }
    }

    static void kick(Player p, String name) {
        ClanState.Clan c = clans.clanOf(p);
        if (c != null) {
            tried("kick " + k(p) + " " + hex(name), () -> clans.removePlayer(c, name));
        }
    }

    static void allowed(Player p, int setting) {
        String answer;
        try {
            answer = Boolean.toString(clans.allowed(clans.clanOf(p), setting, p));
        } catch (RuntimeException e) {
            answer = "!" + e.getClass().getName();
        }
        op("allowed " + k(p) + " " + setting + " = " + answer);
    }

    static void pass(int passes) {
        tried("pass " + passes, () -> {
            for (int i = 0; i < passes; i++) {
                world.events.runNonPlayer();
            }
        });
    }

    /** The update phase for every player in the world, then the cleanup of the update flags. */
    static void view() {
        updater.startUpdates();
        StringBuilder b = new StringBuilder();
        for (Player q : players) {
            if (!in(q)) {
                b.append(b.isEmpty() ? "" : "/").append('.');
                continue;
            }
            String thrown = "";
            try {
                updater.sendUpdatePackets(q);
            } catch (RuntimeException e) {
                thrown = "!" + e.getClass().getName() + ":";
                q.out.dropFrame();
            }
            byte[] bytes = q.out.take();
            b.append(b.isEmpty() ? "" : "/").append(thrown).append(bytes.length == 0 ? "-" : HEX.formatHex(bytes));
        }
        for (Player q : players) {
            q.hasMoved = false;
            q.spriteChanged = false;
            q.appearanceChanged = false;
            q.teleporting = false;
            q.chat = null;
            q.pluginChat = false;
            q.projectile = null;
            q.damageUpdate = Mob.NO_DAMAGE;
            q.actionBubble = -1;
            q.hpUpdate = -1;
        }
        world.advanceTick();
        op("view = " + b);
    }

    static void shutdown() {
        tried("shutdown", () -> clans.shutdown());
    }

    // ---- what a deployment's book hands its listener ----

    static void elsewhere(String name, boolean online) {
        if (online) {
            scripted.elsewhere.add(name.toLowerCase(Locale.ROOT));
        } else {
            scripted.elsewhere.remove(name.toLowerCase(Locale.ROOT));
        }
        tried("elsewhere " + hex(name) + " " + online, () -> clans.elsewhere(name, online));
    }

    static void remote(ClanOp o) {
        tried("remote " + text(o), () -> clans.arrived(scripted.submit(o)));
    }

    static void silent(ClanOp o) {
        tried("silent " + text(o), () -> scripted.submit(o));
    }

    static void invitedFrom(String inviter, int group, String invited) {
        tried("invited " + hex(inviter) + " " + group + " " + hex(invited), () -> clans.invited(inviter, group, invited));
    }

    static void noted(String to, int kind, String text) {
        tried("noted " + hex(to) + " " + kind + " " + hex(text), () -> clans.noted(to, new ClanBook.Note(kind, text)));
    }

    static void reconcile(List<ClanBook.Refused> refused) {
        StringBuilder b = new StringBuilder("reconcile");
        for (ClanBook.Refused x : refused) {
            b.append(" ; ").append(x.reason() == null ? "~" : hex(x.reason())).append(' ').append(text(x.op()));
        }
        tried(b.toString(), () -> clans.reconciled(refused));
    }

    // ---- the scripts ----

    static final String[] CAST = {"Alice", "Bob", "Carol", "Dave", "Eve", "Mallory", "Admin One", "Pmod", "Newbie", "Tutor", "Under_Score",
        "Zed", "Yan", "Xi"};
    static final int[] VERSIONS = {10111, 235, 203, 177, 69, 38, 10009, 233, 202, 140, 10111, 10111, 10009, 10111};
    static final int[] GROUPS = {10, 10, 10, 10, 10, 10, 1, 8, 10, 10, 10, 10, 3, 10};
    static final String[] PEOPLE = {"Alice", "alice", "ALICE", "Bob", "Carol", "Dave", "Eve", "Mallory", "Admin One", "admin_one", "Pmod",
        "Newbie", "Tutor", "Under_Score", "Under Score", "under_score", "Zed", "zed", "Yan", "Xi", "XI", "Nobody", "", "Off Line", "Far Away",
        "far away", "Stranger"};
    static final String[] CLAN_NAMES = {"Reds", "reds", "Blue Team", "B", "ABCDEFGHIJKLMNOPQ", "Sixteen Chars Ok", "Bad_Name", "the mods",
        "Classy", "\u00dcn\u00efcode", "Admin", "x y", "", "Greens", "\u6771\u4eac", "\ud83d\ude00\ud83d\ude00", "Tab\there", "Yellows", "Pinks",
        "Oranges", "No!", "12", "Blacks", "Whites"};
    static final String[] TAGS = {"RD", "rd", "BLU", "B", "TOOLNG", "G R", "as5", "Reds", "\u00e91", "ass", "", "GRN", "\u00dcn\u00ef", "YEL",
        "PNK", "ORG", "a!", "12", "BLK", "WHT", "cock", "\u6771\u4eac"};
    static final String[] LINES = {"hello clan", "", "@red@colours", "a line with badword and more", "x".repeat(80), "\u00e9t\u00e9 \ud83d\ude00"};

    static <T> T pick(T[] of) {
        return of[r.nextInt(of.length)];
    }

    static Player[] cast(int y) {
        Player[] cast = new Player[CAST.length];
        for (int i = 0; i < cast.length; i++) {
            cast[i] = player(CAST[i], VERSIONS[i], GROUPS[i], 120 + i, y);
            if (i != 3) {
                blocks(cast[i], i == 5);
            }
        }
        icon(cast[6], 5);
        icon(cast[11], 3);
        return cast;
    }

    static Player in(Player[] cast) {
        for (int tries = 0; tries < 20; tries++) {
            Player p = pick(cast);
            if (in(p)) {
                return p;
            }
        }
        return null;
    }

    /** One of the cast in a clan, or in none. */
    static Player member(Player[] cast, boolean inClan) {
        for (int tries = 0; tries < 30; tries++) {
            Player p = pick(cast);
            if (in(p) && (clans.clanOf(p) != null) == inClan) {
                return p;
            }
        }
        return null;
    }

    static String memberName(Player p) {
        ClanState.Clan c = p == null ? null : clans.clanOf(p);
        if (c == null || r.nextInt(5) == 0) {
            return pick(PEOPLE);
        }
        String name = c.members.get(r.nextInt(c.members.size())).username;
        return switch (r.nextInt(8)) {
            case 0 -> name.toLowerCase(Locale.ROOT);
            case 1 -> name.toUpperCase(Locale.ROOT);
            default -> name;
        };
    }

    static void step(Player[] cast) {
        Player p = pick(cast);
        int what = r.nextInt(100);
        if (!in(p)) {
            if (what < 40) {
                admit(p, 1 + k(p));
            }
            return;
        }
        if (what < 3) {
            leave(p);
        } else if (what < 12) {
            opt(p, 0, 0, 0, pick(CLAN_NAMES), pick(TAGS), null);
        } else if (what < 14) {
            opt(p, 0, 0, 0, r.nextInt(4) == 0 ? null : "Null Tag", r.nextBoolean() ? null : "NT", null);
        } else if (what < 26) {
            Player from = r.nextInt(4) == 0 ? p : member(cast, true);
            Player to = r.nextInt(4) == 0 ? null : member(cast, false);
            if (from == null) {
                from = p;
            }
            opt(from, 2, 0, 0, null, null, to == null ? (r.nextInt(12) == 0 ? null : pick(PEOPLE)) : to.username);
        } else if (what < 36) {
            Player q = r.nextInt(3) == 0 ? p : invitedOne(cast, p);
            opt(q, r.nextInt(4) == 0 ? 4 : 3, 0, 0, null, null, null);
        } else if (what < 40) {
            opt(p, 1, 0, 0, null, null, null);
        } else if (what < 48) {
            Player a = r.nextBoolean() ? p : member(cast, true);
            a = a == null ? p : a;
            opt(a, 5, 0, 0, null, null, r.nextInt(15) == 0 ? null : memberName(a));
        } else if (what < 58) {
            Player a = r.nextBoolean() ? p : member(cast, true);
            a = a == null ? p : a;
            int[] ranks = {-1, 0, 1, 2, 2, 0, 3, 7, 1};
            opt(a, 6, ranks[r.nextInt(ranks.length)], 0, null, null, r.nextInt(15) == 0 ? null : memberName(a));
        } else if (what < 66) {
            Player a = r.nextBoolean() ? p : member(cast, true);
            a = a == null ? p : a;
            opt(a, 7, r.nextInt(7) - 1, r.nextInt(7) - 1, null, null, null);
        } else if (what < 69) {
            opt(p, 8, 0, 0, null, null, null);
        } else if (what < 70) {
            opt(p, r.nextBoolean() ? 9 : 200, 1, 2, "x", "y", "z");
        } else if (what < 77) {
            chat(p, pick(LINES));
        } else if (what < 80) {
            join(p, r.nextBoolean() ? pick(CLAN_NAMES) : pick(TAGS));
        } else if (what < 83) {
            invite(p, pick(cast));
        } else if (what < 85) {
            accept(p);
        } else if (what < 87) {
            kick(p, memberName(p));
        } else if (what < 90) {
            allowed(p, r.nextInt(5) - 1);
        } else if (what < 92) {
            blocks(p, r.nextInt(3) == 0 ? null : (Boolean) (r.nextInt(4) == 0));
        } else if (what < 94) {
            unregistering(p, !p.unregistering);
        } else if (what < 96) {
            move(p, 120 + k(p), r.nextBoolean() ? 400 : 500);
        } else if (what < 98) {
            pass(r.nextInt(3) == 0 ? 150 : 1 + r.nextInt(60));
        } else {
            view();
        }
    }

    static Player invitedOne(Player[] cast, Player otherwise) {
        for (Player q : cast) {
            if (in(q) && clans.invited(q) && r.nextInt(3) != 0) {
                return q;
            }
        }
        return otherwise;
    }

    static void steps(Player[] cast, int steps) {
        for (int step = 0; step < steps; step++) {
            step(cast);
            state();
            if (step % 23 == 0) {
                view();
            }
        }
    }

    static void local(Path dataRoot, String conf, int steps) throws Exception {
        world(dataRoot, conf, "memory", 0);
        Player[] cast = cast(500);
        for (int i = 0; i < cast.length; i++) {
            if (i != 4) {
                admit(cast[i], i + 1);
            }
        }
        view();
        steps(cast, steps);
        shutdown();
    }

    /** A world whose clans its tables hold: ones with no leader, two leaders and a name twice among them. */
    static void kept(Path dataRoot, String conf, int steps) throws Exception {
        store(3, "Olds", "OLD", new int[] {0, 2, 1}, 40, "Alice:1", "Bob:2", "Carol:0", "Off Line:0");
        store(4, "Headless", "HDL", new int[] {1, 1, 1}, 40, "Dave:0", "Zed:2", "Far Away:0");
        store(9, "Twins", "TWN", new int[] {2, 3, 2}, 7, "yan:0", "Xi:1", "Yan:1", "Tutor:2");
        store(6, "Aardvarks", "AAR", new int[] {1, 1, 0}, 40, "Stranger:1");
        world(dataRoot, conf, "tables", 5);
        Player[] cast = cast(500);
        state();
        for (int i = 0; i < cast.length; i++) {
            admit(cast[i], i + 1);
            state();
        }
        view();
        for (Player p : cast) {
            opt(p, 8, 0, 0, null, null, null);
            for (int setting = 0; setting < 3; setting++) {
                allowed(p, setting);
            }
        }
        steps(cast, steps);
        shutdown();
    }

    /** A clan filled to its 200 members: the last place taken, then every way in refused. */
    static void full(Path dataRoot) throws Exception {
        String[] members = new String[199];
        members[0] = "Alice:1";
        for (int i = 1; i < members.length; i++) {
            members[i] = "Filler " + i + ":" + (i % 7 == 0 ? 2 : 0);
        }
        store(1, "Crowd", "CRD", new int[] {0, 0, 0}, 0, members);
        world(dataRoot, "rsccabbage.conf", "tables", 2);
        Player[] cast = cast(500);
        for (int i = 0; i < cast.length; i++) {
            admit(cast[i], i + 1);
        }
        state();
        opt(cast[0], 2, 0, 0, null, null, "Bob");
        opt(cast[0], 2, 0, 0, null, null, "Carol");
        opt(cast[0], 2, 0, 0, null, null, "Zed");
        state();
        opt(cast[1], 3, 0, 0, null, null, null);
        state();
        opt(cast[2], 3, 0, 0, null, null, null);
        state();
        opt(cast[0], 2, 0, 0, null, null, "Yan");
        join(cast[12], "crowd");
        join(cast[13], "CRD");
        accept(cast[11]);
        state();
        opt(cast[0], 5, 0, 0, null, null, "filler 7");
        join(cast[13], "CRD");
        state();
        opt(cast[0], 2, 0, 0, null, null, "Yan");
        chat(cast[13], "two hundred");
        opt(cast[0], 6, 1, 0, null, null, "Filler 198");
        opt(cast[0], 1, 0, 0, null, null, null);
        state();
        view();
        shutdown();
    }

    static ClanOp remoteOp(Player[] cast) {
        ClanState s = scripted.state;
        ClanState.Clan c = s.clans().isEmpty() || r.nextInt(12) == 0 ? null : s.clans().get(r.nextInt(s.clans().size()));
        int id = c == null ? 77 : c.id;
        String member = c == null || c.members.isEmpty() || r.nextInt(6) == 0 ? pick(PEOPLE) : c.members.get(r.nextInt(c.members.size())).username;
        String leader = c == null || c.leader == null || r.nextInt(6) == 0 ? pick(PEOPLE) : c.leader.username;
        return switch (r.nextInt(9)) {
            case 0 -> new ClanOp.Create(s.nextId(), pick(CLAN_NAMES), pick(TAGS), pick(PEOPLE));
            case 1, 2 -> new ClanOp.Join(id, pick(PEOPLE), r.nextInt(11), r.nextBoolean() ? -1 : r.nextInt(6));
            case 3, 4 -> new ClanOp.Leave(id, member);
            case 5 -> new ClanOp.Rank(id, leader, member, r.nextInt(3));
            case 6 -> new ClanOp.Settings(id, leader, r.nextInt(5) - 1, r.nextInt(4));
            default -> new ClanOp.Chat(id, member, r.nextInt(11), r.nextBoolean() ? -1 : r.nextInt(6), pick(LINES));
        };
    }

    static final String[] REASONS = {ClanState.NAME_TAKEN, ClanState.IN_A_CLAN, ClanState.NOT_THE_LEADER, ClanState.ALREADY_THE_LEADER,
        ClanState.NO_SUCH_CLAN, ClanState.FULL, ClanState.JOINER_IN_A_CLAN, ClanState.NOT_A_MEMBER, ClanState.UNCHANGED, null};

    /** A world on a book that stands for a deployment's: its own ops, and what the listener is handed from elsewhere. */
    static void shared(Path dataRoot, int steps) throws Exception {
        world(dataRoot, "rsccabbage.conf", "scripted", 0);
        Player[] cast = cast(500);
        for (int i = 0; i < cast.length; i++) {
            if (i != 9) {
                admit(cast[i], i + 1);
            }
        }
        elsewhere("Far Away", true);
        elsewhere("Stranger", true);
        for (int step = 0; step < steps; step++) {
            int what = r.nextInt(100);
            if (what < 45) {
                step(cast);
            } else if (what < 65) {
                ClanOp o = remoteOp(cast);
                // Only an op the state takes arrives; one it refuses is settled.
                if (scripted.state.refusal(o) == null) {
                    remote(o);
                } else {
                    op("refused " + text(o) + " = " + hex(scripted.state.refusal(o)));
                }
            } else if (what < 72) {
                elsewhere(pick(PEOPLE), r.nextBoolean());
            } else if (what < 80) {
                invitedFrom(r.nextBoolean() ? "Far Away" : pick(PEOPLE), r.nextInt(11), pick(PEOPLE));
            } else if (what < 85) {
                noted(pick(PEOPLE), r.nextInt(3), pick(LINES));
            } else if (what < 92) {
                ClanOp o = remoteOp(cast);
                if (scripted.state.refusal(o) == null && !(o instanceof ClanOp.Chat)) {
                    silent(o);
                }
            } else {
                List<ClanBook.Refused> refused = new ArrayList<>();
                for (int i = r.nextInt(4); i > 0; i--) {
                    refused.add(new ClanBook.Refused(remoteOp(cast), pick(REASONS)));
                }
                reconcile(refused);
            }
            state();
            if (step % 23 == 0) {
                view();
            }
        }
        shutdown();
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        Path dataRoot = Path.of(args[0]);
        r = new Random(20261219L);
        local(dataRoot, "rsccabbage.conf", 5000);
        kept(dataRoot, "rsccabbage.conf", 2500);
        full(dataRoot);
        shared(dataRoot, 4000);
        local(dataRoot, "default.conf", 1200);
        kept(dataRoot, "uranium.conf", 600);
        out.flush();
        System.exit(0);
    }
}

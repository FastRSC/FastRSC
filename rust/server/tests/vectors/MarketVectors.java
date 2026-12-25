import fastrsc.server.Handoff;
import fastrsc.server.NotBuilt;
import fastrsc.server.Settings;
import fastrsc.server.login.Logins;
import fastrsc.server.login.SkillTable;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.market.AuctionNews;
import fastrsc.server.market.AuctionStore;
import fastrsc.server.market.Listing;
import fastrsc.server.market.Market;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.Handover;
import fastrsc.server.player.PlayerTick;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.PrintStream;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.concurrent.CompletableFuture;

/**
 * Runs a script of auction house tasks against the Java server's own {@code Market} and {@code Logins}, with players
 * built directly in a world of the data root, on an auction store that keeps the realm's rows in memory and answers as
 * the script says, and writes what happened, which tests/market.rs holds the Rust port to line by line: what the store
 * was asked, with each character row's containers and the hand-overs it carries; the saves asked for; the world's log;
 * the bytes each player's outbox took as its client's generator wrote them; each player's line where it changed; the
 * market's cache and what is in flight; and the streams drawn.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/MarketVectors.java <data root>
 * rust/server/tests/vectors/market-trades-cabbage.script > rust/server/tests/vectors/market-trades-cabbage.txt}
 */
public final class MarketVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 8;
    static final HexFormat HEX = HexFormat.of();
    static PrintStream out;
    static GameWorld world;
    static Logins logins;
    static PlayerTick tick;
    static Market market;
    static Auctions auctions;
    static Player[] players;
    static Player[] slots;
    static String[] written;
    static String cache;
    /** The work handed to the game thread, where it does not wait for the store. */
    static ArrayDeque<Runnable> inbox;

    static int n(String s) {
        return Integer.parseInt(s);
    }

    static String text(String s) {
        return s.replace('+', ' ');
    }

    static RuntimeException failure(String kind) {
        return switch (kind) {
            case "refused" -> new IllegalStateException("refused");
            case "unreachable" -> new RuntimeException(new java.sql.SQLException("out of reach", "08006"));
            case "session" -> new fastrsc.server.persist.SessionLost("lost");
            default -> throw new IllegalArgumentException(kind);
        };
    }

    /** A log line without what the failure's own text adds, which is the Java exception's. */
    static String cut(String line) {
        for (String mark : new String[] {"if this world dies: ", "once it answers (", "cannot be built: ", "operation was lost (",
            "asked again: not asked: ", "at the stop failed: "}) {
            int at = line.indexOf(mark);
            if (at >= 0) {
                return line.substring(0, at + mark.length());
            }
        }
        return line;
    }

    static String items(Iterable<Item> items) {
        StringBuilder b = new StringBuilder();
        for (Item i : items) {
            b.append(i.id).append('*').append(i.amount).append(i.noted ? "n" : "").append(i.wielded ? "w" : "").append('.');
        }
        return b.toString();
    }

    static String slots(List<CharacterRow.Slot> slots) {
        StringBuilder b = new StringBuilder();
        for (CharacterRow.Slot i : slots) {
            b.append(i.id()).append('*').append(i.amount()).append(i.noted() ? "n" : "").append(i.wielded() ? "w" : "").append('.');
        }
        return b.toString();
    }

    static String rides(List<Handover> rides) {
        StringBuilder b = new StringBuilder();
        for (Handover h : rides) {
            b.append(h.pass()).append('/').append(h.pair() & 0xfffff).append('/').append(h.giver()).append('>').append(h.taker()).append('/')
                    .append(h.item()).append(h.noted() ? "n" : "").append('*').append(h.amount()).append('/').append(h.cause()).append(' ');
        }
        return b.toString();
    }

    static String row(AuctionStore.Auction a) {
        return "a" + a.id() + ":" + a.itemId() + "*" + a.amount() + "/" + a.amountLeft() + "@" + a.price() + " by " + a.seller() + "="
                + a.sellerName() + (a.soldOut() ? " sold" : "") + (a.cancelled() ? " cancelled" : "") + " t" + a.time() + " v" + a.version()
                + " [" + a.buyers().replace("\n", "|") + "]";
    }

    static String row(AuctionStore.Claim c) {
        return "c" + c.id() + ":" + c.playerId() + " " + c.itemId() + "*" + c.amount() + " t" + c.time() + "/" + c.claimTime()
                + (c.claimed() ? " claimed" : "") + " v" + c.version() + " [" + c.explanation() + "]";
    }

    static String op(AuctionStore.Op op) {
        return switch (op) {
            case AuctionStore.Buy b -> "buy key=" + b.key() + " a" + b.auction() + " by " + b.buyer() + "=" + b.buyerName() + " x" + b.amount()
                    + " for " + b.price() + " t" + b.nowSec() + " " + b.itemName();
            case AuctionStore.Sell s -> "sell key=" + s.key() + " " + s.itemId() + "*" + s.amount() + "@" + s.price() + " by " + s.seller() + "="
                    + s.sellerName() + " t" + s.time();
            case AuctionStore.Cancel c -> "cancel key=" + c.key() + " a" + c.auction() + " left " + c.amountLeft();
            case AuctionStore.Collect c -> "collect key=" + c.key() + " " + c.player() + " " + c.claims() + " t" + c.claimTime();
            case AuctionStore.Remove r -> "remove key=" + r.key() + " a" + r.auction() + " [" + r.explanation() + "] t" + r.nowSec() + " v"
                    + r.version() + " " + r.staffRequest();
            case AuctionStore.Return r -> "return key=" + r.key() + " " + r.player() + " " + r.itemIds() + " " + r.amounts() + " t" + r.nowSec()
                    + " [" + r.explanation() + "]";
        };
    }

    /**
     * A realm's auction house in memory, each operation decided as the deployment's store decides it on the rows it locks
     * ({@code AuctionOps}); the script says how the next operation's answer is lost, and whether the store can be asked
     * whether one landed.
     */
    static final class Auctions implements AuctionStore {
        final TreeMap<Integer, Auction> rows = new TreeMap<>();
        final TreeMap<Integer, Claim> claims = new TreeMap<>();
        final Map<Long, Long> marks = new TreeMap<>();
        int nextAuction;
        int nextClaim;
        /** How the next operations are answered, in order: empty for as decided. */
        final ArrayDeque<String> failing = new ArrayDeque<>();
        /** How many of the next questions whether an operation landed fail, the database out of reach. */
        int deaf;
        /** The answers held back until the script lets them go, where the game thread does not wait. */
        final ArrayDeque<Runnable> held = new ArrayDeque<>();
        boolean holding;

        Claim claim(int player, int itemId, int amount, long nowSec, String explanation) {
            if (nextClaim == 0) {
                nextClaim = claims.isEmpty() ? 1 : claims.lastKey() + 1;
            }
            Claim k = new Claim(nextClaim++, player, itemId, amount, nowSec, 0, false, explanation.replace("'", ""), 1);
            claims.put(k.id(), k);
            return k;
        }

        static Answer of(Auction a) {
            return new Answer(a == null ? List.of() : List.of(a), List.of());
        }

        Answer apply(Op op) {
            switch (op) {
                case Buy b -> {
                    Auction a = rows.get(b.auction());
                    if (a == null || a.soldOut() || a.amountLeft() <= 0) {
                        throw new Refused(Refused.Why.GONE, of(a));
                    }
                    if (a.seller() == b.buyer()) {
                        throw new Refused(Refused.Why.OWN, of(a));
                    }
                    if (b.amount() <= 0 || b.amount() > a.amountLeft() || AuctionStore.share(a.price(), b.amount(), a.amountLeft()) != b.price()) {
                        throw new Refused(Refused.Why.CHANGED, of(a));
                    }
                    int left = a.amountLeft() - b.amount();
                    String entry = "[" + b.nowSec() + ": " + b.buyerName() + ": x" + b.amount() + "]";
                    Auction sold = new Auction(a.id(), a.itemId(), a.amount(), left, a.price() - b.price(), a.seller(), a.sellerName(),
                            AuctionStore.appendBuyer(a.buyers(), entry), left == 0, a.cancelled(), a.time(), a.version() + 1);
                    rows.put(sold.id(), sold);
                    Claim coins = claim(a.seller(), 10, b.price(), b.nowSec(),
                            "Sold " + b.itemName() + "(" + a.itemId() + ") x" + b.amount() + " for " + b.price() + "gp");
                    return new Answer(List.of(sold), List.of(coins));
                }
                case Sell s -> {
                    if (nextAuction == 0) {
                        nextAuction = rows.isEmpty() ? 1 : rows.lastKey() + 1;
                    }
                    Auction a = new Auction(nextAuction++, s.itemId(), s.amount(), s.amount(), s.price(), s.seller(), s.sellerName(), "", false,
                            false, s.time(), 1);
                    rows.put(a.id(), a);
                    return of(a);
                }
                case Cancel c -> {
                    Auction a = rows.get(c.auction());
                    if (a == null || a.soldOut()) {
                        throw new Refused(Refused.Why.GONE, of(a));
                    }
                    if (a.amountLeft() != c.amountLeft()) {
                        throw new Refused(Refused.Why.CHANGED, of(a));
                    }
                    Auction cancelled = new Auction(a.id(), a.itemId(), a.amount(), a.amountLeft(), a.price(), a.seller(), a.sellerName(),
                            a.buyers(), true, true, a.time(), a.version() + 1);
                    rows.put(a.id(), cancelled);
                    return of(cancelled);
                }
                case Collect c -> {
                    List<Claim> found = new ArrayList<>();
                    for (int id : new TreeSet<>(c.claims())) {
                        if (claims.containsKey(id)) {
                            found.add(claims.get(id));
                        }
                    }
                    boolean all = found.size() == c.claims().size();
                    for (Claim x : found) {
                        all &= x.playerId() == c.player() && !x.claimed();
                    }
                    if (!all) {
                        throw new Refused(Refused.Why.CHANGED, new Answer(List.of(), found));
                    }
                    List<Claim> done = new ArrayList<>();
                    for (Claim x : found) {
                        Claim d = new Claim(x.id(), x.playerId(), x.itemId(), x.amount(), x.time(), c.claimTime(), true, x.explanation(),
                                x.version() + 1);
                        claims.put(d.id(), d);
                        done.add(d);
                    }
                    return new Answer(List.of(), done);
                }
                case Remove r -> {
                    Auction a = rows.get(r.auction());
                    if (a == null || a.soldOut()) {
                        throw new Refused(Refused.Why.GONE, of(a));
                    }
                    if (r.version() >= 0 && a.version() != r.version()) {
                        throw new Refused(Refused.Why.CHANGED, of(a));
                    }
                    if (r.staffRequest() != null) {
                        throw new Refused(Refused.Why.GONE, of(a));
                    }
                    Auction gone = new Auction(a.id(), a.itemId(), a.amount(), a.amountLeft(), a.price(), a.seller(), a.sellerName(),
                            a.buyers(), true, a.cancelled(), a.time(), a.version() + 1);
                    rows.put(a.id(), gone);
                    Claim back = claim(a.seller(), a.itemId(), a.amountLeft(), r.nowSec(), r.explanation());
                    return new Answer(List.of(gone), List.of(back));
                }
                case Return r -> {
                    List<Claim> made = new ArrayList<>();
                    for (int i = 0; i < r.itemIds().size(); i++) {
                        made.add(claim(r.player(), r.itemIds().get(i), r.amounts().get(i), r.nowSec(), r.explanation()));
                    }
                    return new Answer(List.of(), made);
                }
            }
        }

        @Override
        public CompletableFuture<Tables> loadAuctions() {
            out.println("store load");
            return CompletableFuture.completedFuture(new Tables(List.copyOf(rows.values()), List.copyOf(claims.values())));
        }

        @Override
        public Submitted auction(Op op, List<CharacterStore.ToSave> saves) {
            String how = failing.isEmpty() ? "" : failing.poll();
            out.println("store " + op(op) + (how.isEmpty() ? "" : " !" + how));
            for (CharacterStore.ToSave r : saves) {
                out.println("  " + r.row().username() + " joint=" + r.joint() + " group=" + r.group() + (r.release() ? " release" : "")
                        + (r.periodic() ? " periodic" : "") + " inv=" + slots(r.row().inventory()) + " bank=" + slots(r.row().bank()) + " rides="
                        + rides(r.handovers()));
            }
            if (how.equals("throw")) {
                throw new IllegalStateException("not asked");
            }
            CompletableFuture<Answer> answer = new CompletableFuture<>();
            Runnable answers;
            if (how.equals("drop") || how.equals("error") || how.equals("session") || how.equals("changed")) {
                Auction read = switch (op) {
                    case Buy b -> rows.get(b.auction());
                    case Cancel c -> rows.get(c.auction());
                    default -> null;
                };
                RuntimeException e = switch (how) {
                    case "drop" -> failure("unreachable");
                    case "error" -> failure("refused");
                    case "session" -> failure("session");
                    default -> new Refused(Refused.Why.CHANGED, of(read));
                };
                answers = () -> answer.completeExceptionally(e);
            } else {
                Answer done;
                try {
                    done = apply(op);
                    if (!saves.isEmpty()) {
                        marks.put(saves.getFirst().row().id(), op.key());
                    }
                    for (Auction a : done.auctions()) {
                        out.println("  = " + row(a));
                    }
                    for (Claim c : done.claims()) {
                        out.println("  = " + row(c));
                    }
                    answers = how.equals("lost") ? () -> answer.completeExceptionally(failure("unreachable")) : () -> answer.complete(done);
                } catch (Refused r) {
                    out.println("  refused " + r.why());
                    answers = () -> answer.completeExceptionally(r);
                }
            }
            if (holding) {
                held.add(answers);
            } else {
                answers.run();
            }
            List<CompletableFuture<Void>> writes = new ArrayList<>();
            for (int i = 0; i < saves.size(); i++) {
                writes.add(CompletableFuture.completedFuture(null));
            }
            return new Submitted(answer, writes);
        }

        @Override
        public CompletableFuture<Boolean> auctionLanded(long characterId, long key) {
            boolean landed = Long.valueOf(key).equals(marks.get(characterId));
            if (deaf > 0) {
                // A store deaf for long is asked as often as the wait allows: those askings are not written.
                if (deaf-- < 100) {
                    out.println("store landed? " + characterId + " key=" + key + " !unreachable");
                }
                return CompletableFuture.failedFuture(failure("unreachable"));
            }
            out.println("store landed? " + characterId + " key=" + key + " " + landed);
            return CompletableFuture.completedFuture(landed);
        }
    }

    /** A character store that writes what it was asked and answers each save written. */
    /** How the store fails each save of its next calls, and of how many. */
    static String saveFail = "";
    static int saveFails;

    /** The clans' record: one clan loaded, each write a line. */
    static final class ClanLines implements fastrsc.server.persist.ClanTables {
        @Override
        public CompletableFuture<Loaded> loadClans() {
            return CompletableFuture.completedFuture(new Loaded(List.of(new ClanRow(1, "The Reds", "RED", "alice", 1, 1, 2, 0,
                    List.of(new MemberRow("alice", 1, 0, 0), new MemberRow("bob", 0, 2, 3)))), 2));
        }

        @Override
        public CompletableFuture<Void> createClan(ClanRow c) {
            out.println("createClan " + c.name());
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> saveClan(ClanRow c) {
            out.println("saveClan " + c.id() + " " + c.name() + " " + c.tag() + " " + c.leader() + " " + c.members().size());
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> deleteClan(int id) {
            out.println("deleteClan " + id);
            return CompletableFuture.completedFuture(null);
        }

        @Override
        public CompletableFuture<Void> updateRank(String username, int rank) {
            out.println("updateRank " + username + " " + rank);
            return CompletableFuture.completedFuture(null);
        }
    }

    static final class Store implements CharacterStore {
        @Override
        public Asked saveAll(List<ToSave> rows) {
            List<CompletableFuture<Void>> saves = new ArrayList<>();
            out.println("saveAll " + rows.size() + (saveFails > 0 ? " !" + saveFail : ""));
            if (saveFails > 0) {
                saveFails--;
                for (ToSave r : rows) {
                    out.println("  " + r.row().username());
                    saves.add(CompletableFuture.failedFuture(saveFail.equals("lost") ? new fastrsc.server.persist.SessionLost("the session of "
                            + r.row().username() + " is another world's") : new fastrsc.server.Unreachable("the store is out of reach")));
                }
                return new Asked(saves, saves);
            }
            for (ToSave r : rows) {
                out.println("  " + r.row().username() + (r.release() ? " release" : "") + (r.periodic() ? " periodic" : "") + " grouped="
                        + (r.group() != 0) + " joint=" + r.joint() + " inv=" + slots(r.row().inventory()) + " bank=" + slots(r.row().bank())
                        + " rides=" + rides(r.handovers()));
                saves.add(CompletableFuture.completedFuture(null));
            }
            return new Asked(saves, saves);
        }

        @Override
        public void close() {}

        @Override
        public CompletableFuture<java.util.Optional<CharacterRow>> load(String username) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<CharacterRow> create(fastrsc.server.persist.NewCharacter c) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Integer> registeredSince(String ip, long sinceSec) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<List<String>> usernames() {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<List<fastrsc.server.social.Backbone.Account>> accounts() {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Void> save(CharacterRow row) {
            throw new UnsupportedOperationException();
        }

        @Override
        public CompletableFuture<Void> saveMaxSkill(long id, int skill, int max) {
            throw new UnsupportedOperationException();
        }
    }

    static List<Player> online() {
        List<Player> list = new ArrayList<>();
        for (Player p : slots) {
            if (p != null) {
                list.add(p);
            }
        }
        return list;
    }

    static void build(Path dataRoot, String[] a) throws Exception {
        Map<String, String> overrides = new TreeMap<>();
        for (int i = 2; i < a.length; i++) {
            overrides.put(a[i].substring(0, a[i].indexOf('=')), a[i].substring(a[i].indexOf('=') + 1));
        }
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(a[1])).override(overrides);
        ServerConfig config = ConfigParser.parse(raw, dataRoot, a[1]);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        WorldEntry entry = new WorldEntry(world, new ViewUpdater(world));
        players = new Player[PLAYERS];
        slots = new Player[PLAYERS];
        written = new String[PLAYERS];
        cache = null;
        market = null;
        inbox = new ArrayDeque<>();
        auctions = new Auctions();
        tick = new PlayerTick(world, Settings.read(raw, config.game().gameTick(), true), entry, i -> slots[i],
                p -> !p.removed && slots[p.index] == p, p -> out.println("save " + p.username));
        logins = new Logins(world, new Store(), Handoff.waiting(NotBuilt.STOPPING), SkillTable.of(config), false, 0, 0, 0,
                new Logins.OnlineCheck() {
                    @Override
                    public boolean online(long usernameHash) {
                        return false;
                    }

                    @Override
                    public int count() {
                        return 0;
                    }

                    @Override
                    public boolean atIndex(int index) {
                        return false;
                    }
                });
        logins.log = line -> out.println("log " + cut(line));
        logins.onDeparture(p -> {
            p.membership.ended();
            p.loggedIn = false;
            p.removed = true;
            slots[p.index] = null;
        });
        world.link = logins::link;
        world.onlinePlayer = hash -> {
            for (Player p : slots) {
                if (p != null && p.usernameHash == hash) {
                    return p;
                }
            }
            return null;
        };
    }

    static Object field(Object o, String name) throws Exception {
        Field f = o.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(o);
    }

    static String line(Player p) throws Exception {
        StringBuilder b = new StringBuilder("inv=").append(items(p.inventory)).append(" bank=").append(items(p.bank)).append(" hand=")
                .append(p.handovers == null ? "" : rides(p.handovers).replace(' ', ',')).append(" joint=");
        if (p.joint == null || p.removed && !p.departing) {
            b.append('-');
        } else {
            TreeSet<String> names = new TreeSet<>();
            for (Object m : (java.util.Set<?>) field(p.joint, "members")) {
                names.add(((Player) m).username);
            }
            b.append(String.join("+", names));
        }
        b.append(p.saving ? " saving" : "").append(p.saveAgain ? " again" : "").append(p.durableSave ? " durable" : "")
                .append(p.removed ? " removed" : "").append(p.departing ? " departing" : "").append(" auction=");
        if (p.auction == null) {
            b.append('-');
        } else {
            b.append(items(p.auction.held()));
        }
        return b.toString();
    }

    static void dump() throws Exception {
        for (int k = 0; k < PLAYERS; k++) {
            Player p = players[k];
            if (p == null) {
                continue;
            }
            byte[] took = p.out.take();
            if (took.length > 0) {
                out.println("out " + k + " " + HEX.formatHex(took));
            }
            String line = line(p);
            if (!line.equals(written[k])) {
                written[k] = line;
                out.println("p" + k + " " + line);
            }
        }
        if (market != null) {
            StringBuilder b = new StringBuilder("cache");
            for (Listing l : market.auctionItems()) {
                b.append(' ').append(l.auctionId()).append(':').append(l.catalogId()).append('*').append(l.amountLeft()).append('@')
                        .append(l.price()).append('/').append(l.seller());
            }
            b.append(market.idle() ? " idle" : " busy").append(" unsettled=");
            for (Player p : market.unsettled()) {
                b.append(p.username).append(',');
            }
            if (!b.toString().equals(cache)) {
                cache = b.toString();
                out.println(cache);
            }
        }
        out.println("pass " + world.savePass + " draws " + world.streams.draws() + " time " + world.gameTime());
    }

    static void drain() {
        Runnable r;
        while ((r = inbox.poll()) != null) {
            r.run();
        }
    }

    static void exec(Path dataRoot, String line) throws Exception {
        String[] a = line.split(" ");
        out.println("> " + line);
        switch (a[0]) {
            case "world" -> build(dataRoot, a);
            case "player" -> {
                int k = n(a[1]);
                String name = text(a[2]);
                Player q = new Player(name, Logins.usernameToHash(name), SkillTable.of(world.config).count(),
                        world.image.definitions().prayers().size());
                q.index = k;
                q.databaseId = 100 + k;
                q.password = "pw";
                q.x = 120 + k;
                q.y = 648;
                q.groupId = n(a[5]);
                q.membership.admitted();
                q.loggedIn = true;
                java.util.Arrays.fill(q.level, 50);
                java.util.Arrays.fill(q.maxLevel, 50);
                java.util.Arrays.fill(q.xp, 101333);
                q.profile = ClientProfile.of(n(a[3]), new ClientProfile.LoginLimits(n(a[4]), 10000, 10000, 10000, 10000, 100, false), false);
                ClientProfile.Family f = q.profile.family();
                switch (Codecs.framing(f)) {
                    case CUSTOM -> {}
                    case ISAAC -> q.out.authentic(new Isaac(new int[] {k + 1, 2, 3, 4}), f);
                    case CLEAR, U16 -> q.out.plain(Codecs.framing(f), Codecs.generator(f, world));
                }
                world.regions.moved(q);
                players[k] = q;
                slots[k] = q;
                Object fence = field(logins, "fence");
                var loaded = fence.getClass().getDeclaredMethod("loaded", Player.class);
                loaded.setAccessible(true);
                loaded.invoke(fence, q);
                var admitted = fence.getClass().getDeclaredMethod("admitted", Player.class);
                admitted.setAccessible(true);
                admitted.invoke(fence, q);
            }
            case "inv" -> players[n(a[1])].inventory.add(new Item(n(a[2]), n(a[3]), a.length > 4 && a[4].equals("n"), false));
            case "fill" -> {
                for (int i = 0; i < n(a[4]); i++) {
                    players[n(a[1])].inventory.add(new Item(n(a[2]), n(a[3]), false, false));
                }
            }
            case "banked" -> players[n(a[1])].bank.add(new Item(n(a[2]), n(a[3]), false, false));
            case "fillbank" -> {
                // Each a different item, from `a[2]` up, skipping the ones the script deals in.
                Player q = players[n(a[1])];
                int id = n(a[2]);
                while (q.bank.size() < n(a[3])) {
                    q.bank.add(new Item(id++, 1, false, false));
                }
            }
            case "invdel" -> players[n(a[1])].inventory.remove(n(a[2]));
            case "bankdel" -> players[n(a[1])].bank.remove(n(a[2]));
            case "group" -> players[n(a[1])].groupId = n(a[2]);
            case "trading" -> players[n(a[1])].trade.active = a[2].equals("1");
            case "listed" -> {
                Player s = players[n(a[6])];
                auctions.rows.put(n(a[1]), new AuctionStore.Auction(n(a[1]), n(a[2]), n(a[3]), n(a[4]), n(a[5]), (int) s.databaseId, s.username,
                        "", false, false, Long.parseLong(a[7]), n(a[8])));
            }
            case "claim" -> auctions.claims.put(n(a[1]), new AuctionStore.Claim(n(a[1]), (int) players[n(a[2])].databaseId, n(a[3]), n(a[4]),
                    1_749_000_000L, 0, false, text(a[5]), 1));
            case "market" -> {
                boolean live = false;
                boolean staff = true;
                int max = 0;
                int perItem = 0;
                for (int i = 1; i < a.length; i++) {
                    switch (a[i].split("=")[0]) {
                        case "live" -> live = true;
                        case "nostaff" -> staff = false;
                        case "max" -> max = n(a[i].split("=")[1]);
                        case "peritem" -> perItem = n(a[i].split("=")[1]);
                        default -> throw new IllegalArgumentException(a[i]);
                    }
                }
                Handoff handoff = live ? Handoff.queued(inbox::add, Runnable::run) : Handoff.waiting(NotBuilt.STOPPING);
                auctions.holding = false;
                market = new Market(world, tick.packets().items(), auctions, MarketVectors::online, p -> out.println("save " + p.username),
                        handoff, logins, !live, staff, max, perItem);
                world.market = market;
            }
            case "buy" -> market.addBuyAuctionItemTask(players[n(a[1])], n(a[2]), n(a[3]));
            case "sell" -> market.addNewAuctionItemTask(players[n(a[1])], n(a[2]), n(a[3]), n(a[4]));
            case "cancel" -> market.addCancelAuctionItemTask(players[n(a[1])], n(a[2]));
            case "open" -> market.addRequestOpenAuctionHouseTask(players[n(a[1])]);
            case "notice" -> market.addCollectableItemsNotificationTask(players[n(a[1])]);
            case "collect" -> market.addPlayerCollectItemsTask(players[n(a[1])]);
            case "moddelete" -> market.addModeratorDeleteItemTask(players[n(a[1])], n(a[2]));
            case "staffdelete" -> market.staffDelete(a[1], n(a[2]), a[3], n(a[4]), n(a[5]));
            case "news" -> {
                // Another world's purchase of a listing: its row as that world committed it, and its lines for the seller.
                AuctionStore.Auction was = auctions.rows.get(n(a[1]));
                AuctionStore.Auction now = new AuctionStore.Auction(was.id(), was.itemId(), was.amount(), n(a[2]), n(a[3]), was.seller(),
                        was.sellerName(), was.buyers(), n(a[2]) == 0, false, was.time(), was.version() + 1);
                auctions.rows.put(now.id(), now);
                if (a.length > 4) {
                    market.received(new AuctionNews.Rows("realm", List.of(now), List.of()));
                    market.received(new AuctionNews.Sold("realm", now.seller(), List.of("sold elsewhere")));
                }
            }
            case "fail" -> auctions.failing.add(a[1]);
            case "deaf" -> auctions.deaf = n(a[1]);
            case "hold" -> auctions.holding = true;
            case "release" -> {
                auctions.holding = false;
                Runnable r;
                while ((r = auctions.held.poll()) != null) {
                    r.run();
                }
            }
            case "digest" -> {
                fastrsc.server.digest.Digest d = new fastrsc.server.digest.Digest();
                out.println("digest market " + Long.toHexString(d.compute(world, List.of(), List.of(), market)[fastrsc.server.digest.Digest.MARKET]));
                String dump = d.dump(world, List.of(), List.of(), market);
                out.println("digest dump " + dump.substring(dump.indexOf("\"market\"")));
            }
            case "ticks" -> {
                for (int i = 0; i < n(a[1]); i++) {
                    world.advanceTick();
                }
            }
            case "process" -> {
                try {
                    drain();
                    market.process();
                } catch (RuntimeException e) {
                    out.println("threw " + e.getClass().getSimpleName());
                }
            }
            case "stop" -> {
                try {
                    market.settleForStop(n(a[1]));
                } catch (RuntimeException e) {
                    out.println("threw " + e.getClass().getSimpleName());
                }
            }
            case "together" -> logins.together(players[n(a[1])], players[n(a[2])]);
            case "link" -> world.link.accept(players[n(a[1])], players[n(a[2])]);
            case "hand" -> world.handedOver(players[n(a[1])].databaseId, players[n(a[2])], n(a[3]), false, n(a[4]), "test", world.audit.number());
            case "save" -> {
                Player p = players[n(a[1])];
                p.durableSave = true;
                if (p.saving) {
                    p.saveAgain = true;
                } else {
                    p.saving = true;
                    logins.queueSave(p, false);
                }
            }
            case "logout" -> {
                Player p = players[n(a[1])];
                p.saving = true;
                logins.queueSave(p, true);
            }
            case "run" -> {
                try {
                    logins.runBetweenTicks();
                } catch (RuntimeException e) {
                    out.println("threw " + e.getClass().getSimpleName());
                }
            }
            case "savefail" -> {
                saveFail = a[1];
                saveFails = n(a[2]);
            }
            case "clans" -> tick.packets().clans().keepIn(new ClanLines(), said -> out.println("log " + said));
            case "stopsave" -> {
                List<Player> all = new ArrayList<>();
                for (int i = 1; i < a.length; i++) {
                    all.add(players[n(a[i])]);
                }
                logins.saveAtStop(all);
            }
            case "stopworld" -> {
                // The game thread's part of GameServer.stop (GameServer.java:3266-3303), in its order, with no connection to
                // write a confirm on: the confirm is a line.
                boolean save = a[1].equals("save");
                try {
                    for (Player p : save ? online() : List.<Player>of()) {
                        if (!p.logoutQueued) {
                            p.logoutEnd = fastrsc.server.persist.LoginHistory.End.SERVER_STOP;
                            p.logoutDetail = null;
                            p.logoutMs = world.wallTime();
                            tick.logoutNow(p);
                            out.println("sent " + p.username + " " + HEX.formatHex(p.out.take()));
                        }
                    }
                    if (save) {
                        tick.packets().clans().shutdown();
                    }
                    if (save && market != null) {
                        market.process();
                        market.settleForStop(10_000);
                    }
                    List<Player> last = new ArrayList<>();
                    if (save) {
                        last.addAll(online());
                        last.addAll(logins.departingPlayers());
                    }
                    logins.saveAtStop(last);
                } catch (RuntimeException e) {
                    out.println("threw " + e.getClass().getSimpleName());
                }
            }
            case "savenow" -> {
                List<Player> all = new ArrayList<>();
                for (int i = 1; i < a.length; i++) {
                    all.add(players[n(a[i])]);
                }
                logins.saveNow(all, (p, e) -> out.println("not saved " + e.getMessage()));
            }
            default -> throw new IllegalArgumentException(line);
        }
        if (world != null && !a[0].equals("world") && !a[0].equals("player")) {
            dump();
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), false, StandardCharsets.UTF_8);
        PrintStream err = System.err;
        // GameWorld.log writes to the standard error: each of its lines without the world's "[name] tick n: ".
        System.setErr(new PrintStream(new java.io.OutputStream() {
            final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                int at = text.indexOf("] tick ");
                if (at < 0 || !text.startsWith("[") && !text.startsWith("ALERT [")) {
                    err.println(text);
                } else {
                    String rest = text.substring(at);
                    out.println("log " + (text.startsWith("ALERT ") ? "ALERT " : "") + cut(rest.substring(rest.indexOf(": ") + 2)));
                }
            }
        }, true, StandardCharsets.UTF_8));
        Path dataRoot = Path.of(args[0]);
        for (String line : Files.readAllLines(Path.of(args[1]))) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            try {
                exec(dataRoot, line);
            } catch (Exception e) {
                out.flush();
                throw new IllegalStateException(line, e);
            }
        }
        out.flush();
    }
}

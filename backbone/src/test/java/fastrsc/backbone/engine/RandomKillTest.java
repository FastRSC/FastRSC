package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import fastrsc.backbone.TcpProxy;
import fastrsc.testing.TestInputs;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicIntegerArray;
import java.util.concurrent.atomic.AtomicLongArray;
import java.util.stream.Stream;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The kill at a random tick (docs/item-integrity.md §14.7). Each round scripts one path an item passes between players
 * by on Cabbage worlds in JVMs of their own: a trade, a drop taken in a party, a shop's sales and buy, a script's
 * hand-over, a duel's stake, an auction house sale bought and collected, one cancelled, a trade whose receiver hops to a
 * second world and trades the item on there, a trade whose confirm and an auction listing by the same player come in
 * one tick, another's public drop grabbed by Telekinetic Grab as a third player takes it, and a death to an NPC whose
 * pile another takes. The round kills a world ({@code SIGKILL}; in the hop's round either world, the other a moment later)
 * either at a moment drawn over the script's length and the 1.5 s past it, or within two ticks of one of the path's
 * commit points; and draws one fault on the database's side before the kill: none, the link cut a while, a commit
 * answer lost (the commit lands, the world is told the database is out of reach), Postgres restarted, or Postgres
 * crashed (every process of it killed at once, so a commit that did not wait for the log may be lost). Each item id
 * the paths use is then counted across every character and the auction house: a trade's, a script's and an
 * operation's items exactly as before; one that can lie on the ground at the kill (a drop, a stake, a shop's stock, a
 * death's pile) or that a spell uses up (the grab's runes) at most as often; coins exactly, a shop's round's by the prices its audit log shows for the sales and the buy its two
 * players are stored after. The paths' players' items, places and levels are written before each boot. The two sides
 * of a hand-over are saved together, a trade's and a duel's saves are joint, an operation is one transaction:
 * deliberate deviations (design §2, D-joint-saves, D-handovers-saved-together, D-auction-operations).
 * Each path's first round runs its script to the end with no fault, measuring its length and counting its commit
 * points, and is killed in the 1.5 s after; each path's script must run to its end in some round.
 * {@code -Dfastrsc.kill.rounds} rounds (two a path by default) on {@code -Dfastrsc.kill.workers} workers at once (1),
 * each with its own Postgres, no round begun after {@code -Dfastrsc.kill.minutes} (no limit by default), the draws from
 * {@code -Dfastrsc.kill.seed}. Needs {@code -Dfastrsc.dataRoot} and the deployment's jar ({@code :backbone:fatJar}).
 */
@Tag("soak")
class RandomKillTest {

    private static final int COINS = KilledWorld.COINS;
    private static final int IRON_MACE = 0;
    private static final int IRON_SHORT_SWORD = 1;
    private static final int WOODEN_SHIELD = 4;
    private static final int MEDIUM_IRON_HELMET = 5;
    private static final int LARGE_IRON_HELMET = 6;
    private static final int BRONZE_LONG_SWORD = 70;
    private static final int BRONZE_AXE = 87;
    private static final int GNOME_BALL = 981;
    private static final int PICKAXE = KilledWorld.BRONZE_PICKAXE;
    private static final int[] ITEMS = {COINS, IRON_MACE, IRON_SHORT_SWORD, WOODEN_SHIELD, MEDIUM_IRON_HELMET, LARGE_IRON_HELMET,
            BRONZE_LONG_SWORD, BRONZE_AXE, GNOME_BALL, PICKAXE, HandOvers.AIR_RUNE, HandOvers.LAW_RUNE};

    private static final int TRADE_REQUEST = 142;
    private static final int TRADE_OFFER = 46;
    private static final int TRADE_ACCEPT = 55;
    private static final int TRADE_CONFIRM = 104;
    private static final int DUEL_REQUEST = 103;
    private static final int DUEL_OFFER = 33;
    private static final int DUEL_FIRST_ACCEPT = 176;
    private static final int DUEL_SECOND_ACCEPT = 77;
    private static final int INTERFACE_OPTIONS = 199;
    private static final int PARTY = 12;
    private static final int PARTY_INVITE = 2;
    private static final int PARTY_ACCEPT = 3;
    private static final int SHOPKEEPER = 55;
    private static final int SHOP_ASSISTANT = 83;
    /** The exchange wait between two of a player's auction actions (InterfaceOptionHandler.java:311, :323, :332), with room. */
    private static final Duration EXCHANGE = Duration.ofMillis(3_500);
    /** Cabbage's {@code game_tick}. */
    private static final long TICK_MS = 430;
    private static final int X = 120;
    private static final int Y = 648;
    private static final String SLEEPING =
            "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()";

    private enum Rule { SAME, NO_MORE }

    private enum Fault { NONE, CUT, LOST_ANSWER, RESTART, CRASH }

    private enum Aim { AFTER_THE_END, UNIFORM, AT_A_COMMIT }

    /** A round's worlds, the second booted only for a path that starts a player there, and its players' clients. */
    private static final class Play {
        final KilledWorld one;
        final KilledWorld two;
        final Map<String, Client> clients = new HashMap<>();

        Play(KilledWorld one, KilledWorld two) {
            this.one = one;
            this.two = two;
        }

        Client c(String name) {
            return clients.get(name);
        }

        boolean killed() {
            return one.killed() || two != null && two.killed();
        }
    }

    private interface Script {
        /** Drives the round's players through the hand-over; returns once it is over. */
        void run(Play p) throws Exception;
    }

    private interface Setup {
        void write(KilledWorld w);
    }

    /**
     * What a stored item's count must be after the kill, where its path's rule is not enough: each id's expected change
     * from what the database and the round's audit log hold, or null where they cannot say.
     */
    private interface Expect {
        Map<Integer, Long> change(KilledWorld w, List<Path> audits) throws IOException;
    }

    /**
     * A path: its players on the first world and on the second, what they are written with before the boot, whether it
     * uses the auction house, how each item id may change (by default exactly as before), its script, and a first guess
     * at the script's length, after which the length its first round measured.
     */
    private record Kind(String name, List<String> one, List<String> two, Setup setup, boolean house, Map<Integer, Rule> rules,
            Expect expect, long guessMs, Script script) {}

    private static final List<Kind> KINDS = List.of(
            new Kind("trade", List.of("ta", "tb"), List.of(), w -> w.give("ta", IRON_MACE, 1).at("ta", X, Y).at("tb", X + 1, Y),
                    false, Map.of(), null, 8_000, p -> {
                        KilledWorld w = p.one;
                        w.pass(Duration.ofSeconds(1));
                        HandOvers.trade(w, p.c("ta"), p.c("tb"), IRON_MACE, 1);
                        w.until(HandOvers.held(() -> w.stored("tb", IRON_MACE) == 1), "the trade's saves");
                    }),
            new Kind("drop in a party", List.of("da", "db"), List.of(), w -> w.give("da", WOODEN_SHIELD, 1).at("da", X, Y).at("db", X, Y),
                    false, Map.of(WOODEN_SHIELD, Rule.NO_MORE), null, 9_000, p -> {
                        KilledWorld w = p.one;
                        Client a = p.c("da");
                        Client b = p.c("db");
                        w.pass(Duration.ofSeconds(1));
                        byte[] index = KilledWorld.shorts(w.index(b));
                        a.send(INTERFACE_OPTIONS, (byte) PARTY, (byte) PARTY_INVITE, index[0], index[1], (byte) 'p', (byte) '\n', (byte) 'p',
                                (byte) '\n');
                        for (int i = 0; i < 10 && b.seen.heard("has joined the party") == null; i++) {
                            w.pass(Duration.ofSeconds(1));
                            b.send(INTERFACE_OPTIONS, (byte) PARTY, (byte) PARTY_ACCEPT);
                        }
                        w.heard(b, "has joined the party");
                        w.command(a, "shareloot");
                        w.heard(b, "Loot Sharing has been @gre@Enabled");
                        w.drop(a, 0);
                        w.takeUntilTaken(b, X, Y, WOODEN_SHIELD);
                        w.logOut(b, "db");
                    }),
            // Inside Lumbridge's general store, where either keeper opens its stock (GeneralStore.java:116-119). Two sold
            // leave one for the buy across a restock (WorldDeathPathsTest).
            new Kind("shop", List.of("sa", "sb"), List.of(), w -> w.give("sa", BRONZE_LONG_SWORD, 1).give("sa", BRONZE_LONG_SWORD, 1)
                    .give("sb", COINS, 1_000).at("sa", 134, 641).at("sb", 135, 641), false, Map.of(BRONZE_LONG_SWORD, Rule.NO_MORE),
                    RandomKillTest::shopCoins, 10_000, p -> {
                        KilledWorld w = p.one;
                        Client a = p.c("sa");
                        Client b = p.c("sb");
                        w.pass(Duration.ofSeconds(1));
                        w.talk(a, SHOPKEEPER, 0, KilledWorld.SHOP);
                        w.talk(b, SHOP_ASSISTANT, 0, KilledWorld.SHOP);
                        w.untilPackChanges(a, "selling a sword", () -> w.sell(a, BRONZE_LONG_SWORD));
                        w.untilPackChanges(a, "selling the other sword", () -> w.sell(a, BRONZE_LONG_SWORD));
                        w.untilPackChanges(b, "buying a sword", () -> w.buy(b, BRONZE_LONG_SWORD));
                        w.logOut(b, "sb");
                    }),
            new Kind("script", List.of("ga", "gb"), List.of(), w -> w.give("ga", GNOME_BALL, 1).at("ga", X, Y).at("gb", X + 1, Y),
                    false, Map.of(), null, 5_000, p -> {
                        KilledWorld w = p.one;
                        w.pass(Duration.ofSeconds(1));
                        w.untilPackChanges(p.c("gb"), "being thrown the gnome ball", () -> w.useOnPlayer(p.c("ga"), p.c("gb"), 0));
                        w.logOut(p.c("gb"), "gb");
                    }),
            // The loser at 1 of 10 hits, the winner's 99s: the loser's first hit taken ends the duel, its stake to the
            // ground as the winner's, both saved at the death (WorldDeathTest). The lower level strikes first
            // (PlayerDuelHandler.java:283-296), so the winner's hits are made full each round: the loser's first swings would
            // wear them down round by round until one killed it.
            new Kind("stake", List.of("ka", "kb"), List.of(), w -> w.give("ka", IRON_SHORT_SWORD, 1).at("ka", X, Y).at("kb", X + 1, Y)
                    .skill("kb", KilledWorld.ATTACK, 99, 99).skill("kb", KilledWorld.STRENGTH, 99, 99).skill("kb", KilledWorld.HITS, 10, 10)
                    .skill("ka", KilledWorld.HITS, 1, 10),
                    false, Map.of(IRON_SHORT_SWORD, Rule.NO_MORE), null, 16_000, p -> {
                        KilledWorld w = p.one;
                        Client a = p.c("ka");
                        Client b = p.c("kb");
                        w.pass(Duration.ofSeconds(1));
                        a.send(DUEL_REQUEST, KilledWorld.shorts(w.index(b)));
                        w.pass(Duration.ofSeconds(1));
                        b.send(DUEL_REQUEST, KilledWorld.shorts(w.index(a)));
                        w.pass(Duration.ofMillis(1_500));
                        a.send(DUEL_OFFER, KilledWorld.offer(IRON_SHORT_SWORD, 1));
                        w.pass(Duration.ofMillis(1_500));
                        a.send(DUEL_FIRST_ACCEPT);
                        b.send(DUEL_FIRST_ACCEPT);
                        w.pass(Duration.ofMillis(1_500));
                        a.send(DUEL_SECOND_ACCEPT);
                        b.send(DUEL_SECOND_ACCEPT);
                        w.until(HandOvers.held(() -> w.stored("ka", IRON_SHORT_SWORD) == 0), "the death's saves");
                        w.fetch(b, IRON_SHORT_SWORD);
                        w.logOut(b, "kb");
                    }),
            // By an auction clerk and the bankers in Varrock's east bank, over 100 total levels (Auctioneers.java:49).
            new Kind("auction sale", List.of("aa", "ab"), List.of(), w -> auctioneers(w, "aa", "ab").give("aa", BRONZE_AXE, 1)
                    .give("ab", COINS, 100), true, Map.of(), null, 14_000, p -> {
                        KilledWorld w = p.one;
                        listed(w, p.c("aa"), p.c("ab"));
                        w.auction(p.c("ab"), 0, 1, 1);
                        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auction_claims") == 1), "sold");
                        w.pass(EXCHANGE);
                        w.collect(p.c("aa"));
                        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE claimed") == 1), "collected");
                    }),
            new Kind("auction cancel", List.of("aa", "ab"), List.of(), w -> auctioneers(w, "aa", "ab").give("aa", BRONZE_AXE, 1)
                    .give("ab", COINS, 100), true, Map.of(), null, 10_000, p -> {
                        KilledWorld w = p.one;
                        listed(w, p.c("aa"), p.c("ab"));
                        w.auction(p.c("aa"), 2, 1);
                        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auctions WHERE cancelled") == 1), "cancelled");
                    }),
            // The receiver leaves the first world as soon as the trade is saved and trades the helmet on from the second.
            new Kind("hop", List.of("ha", "hb"), List.of("hc"), w -> w.give("ha", MEDIUM_IRON_HELMET, 1).at("ha", X, Y).at("hb", X + 1, Y)
                    .at("hc", X + 2, Y), false, Map.of(), null, 16_000, p -> {
                        p.one.pass(Duration.ofSeconds(1));
                        HandOvers.trade(p.one, p.c("ha"), p.c("hb"), MEDIUM_IRON_HELMET, 1);
                        p.one.until(HandOvers.held(() -> p.one.stored("hb", MEDIUM_IRON_HELMET) == 1), "the first trade's saves");
                        p.one.logOut(p.c("hb"), "hb");
                        // A login the second world refuses while it cannot reach the database (a cut the round makes) is
                        // tried again, as a client would.
                        Client hopped = null;
                        for (int i = 0; hopped == null; i++) {
                            try {
                                hopped = p.two.logIn("hb", "127.0.0.9");
                            } catch (AssertionError e) {
                                if (i == 9) {
                                    throw e;
                                }
                                p.two.pass(Duration.ofSeconds(1));
                            }
                        }
                        p.two.pass(Duration.ofSeconds(1));
                        HandOvers.trade(p.two, hopped, p.c("hc"), MEDIUM_IRON_HELMET, 1);
                        p.two.until(HandOvers.held(() -> p.two.stored("hc", MEDIUM_IRON_HELMET) == 1), "the second trade's saves");
                    }),
            // A hand-over and an auction house operation by the same player in one tick, so in one save pass: the
            // seller's confirm ends the trade, and its listing comes in the same write (AuctionDeathTest).
            new Kind("trade and list", List.of("xa", "xb"), List.of(), w -> auctioneers(w, "xa", "xb").give("xa", LARGE_IRON_HELMET, 1)
                    .give("xb", COINS, 100), true, Map.of(), null, 14_000, p -> {
                        KilledWorld w = p.one;
                        Client s = p.c("xa");
                        Client b = p.c("xb");
                        w.openAuction(s);
                        w.pass(EXCHANGE);
                        b.send(TRADE_REQUEST, KilledWorld.shorts(w.index(s)));
                        w.pass(Duration.ofSeconds(1));
                        s.send(TRADE_REQUEST, KilledWorld.shorts(w.index(b)));
                        w.pass(Duration.ofMillis(1_500));
                        b.send(TRADE_OFFER, KilledWorld.offer(COINS, 100));
                        w.pass(Duration.ofMillis(1_500));
                        b.send(TRADE_ACCEPT);
                        s.send(TRADE_ACCEPT);
                        w.pass(Duration.ofMillis(1_500));
                        b.send(TRADE_CONFIRM);
                        w.pass(Duration.ofSeconds(1));
                        ByteArrayOutputStream both = new ByteArrayOutputStream();
                        both.write(Client.frame(TRADE_CONFIRM));
                        both.write(KilledWorld.auctionFrame(1, LARGE_IRON_HELMET, 1, 100));
                        s.write(both.toByteArray());
                        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auctions") == 1), "listed");
                    }),
            // Another's drop, once public, grabbed from the next tile while a third player on its tile takes it: one gets
            // it. The grab uses up its runes.
            new Kind("telegrab", List.of("ra", "rb", "rc"), List.of(), w -> w.give("ra", PICKAXE, 1).give("rb", HandOvers.AIR_RUNE, 1)
                    .give("rb", HandOvers.LAW_RUNE, 1).skill("rb", KilledWorld.MAGIC, 40, 40).at("ra", X, Y).at("rb", X + 1, Y).at("rc", X, Y),
                    false, Map.of(PICKAXE, Rule.NO_MORE, HandOvers.AIR_RUNE, Rule.NO_MORE, HandOvers.LAW_RUNE, Rule.NO_MORE), null, 80_000, p -> {
                        HandOvers.telegrabRace(p.one, p.c("ra"), p.c("rb"), p.c("rc"), PICKAXE, X, Y);
                        p.one.logOut(p.c("rb"), "rb");
                        p.one.logOut(p.c("rc"), "rc");
                    }),
            // A goblin's kill leaves the victim's coins on the ground; another, whose levels keep the goblins off it,
            // takes them once its client sees them. The victim's one hit is its maximum too, so no restoration raises it
            // while it wins a fight.
            new Kind("death to an NPC", List.of("na", "nb"), List.of(), w -> {
                        w.give("na", COINS, 1_000).at("na", 116, 632).at("nb", 115, 632).skill("na", KilledWorld.HITS, 1, 1);
                        for (int skill : new int[] {KilledWorld.ATTACK, KilledWorld.DEFENSE, KilledWorld.STRENGTH, KilledWorld.HITS}) {
                            w.skill("nb", skill, 99, 99);
                        }
                    }, false, Map.of(COINS, Rule.NO_MORE), null, 30_000, p -> {
                        HandOvers.deathToAnNpc(p.one, p.c("na"), p.c("nb"), COINS);
                        p.one.logOut(p.c("nb"), "nb");
                    }));

    /** The house emptied, its next listing and claim 1 again, and the two players by the clerk. */
    private static KilledWorld auctioneers(KilledWorld w, String a, String b) {
        Pg.exec(w.url, "DELETE FROM auctions; DELETE FROM auction_claims; DELETE FROM auction_marks;"
                + " UPDATE auction_book SET next_auction = 1, next_claim = 1");
        for (String n : new String[] {a, b}) {
            w.at(n, 152, 502).skill(n, KilledWorld.ATTACK, 99, 99);
        }
        return w;
    }

    /** Both in the auction house, the seller's axe listed for 100 coins. */
    private static void listed(KilledWorld w, Client a, Client b) throws Exception {
        w.openAuction(a);
        w.openAuction(b);
        w.pass(EXCHANGE);
        w.auction(a, 1, BRONZE_AXE, 1, 100);
        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auctions") == 1), "listed");
        w.pass(EXCHANGE);
    }

    /**
     * The shop's coins: the seller stored after its first {@code 2 - swords} sales gained their prices, the buyer stored
     * after its buy paid its price; each price as the audit log's movement lines have it, in order.
     */
    private static Map<Integer, Long> shopCoins(KilledWorld w, List<Path> audits) throws IOException {
        long sales = 2 - w.stored("sa", BRONZE_LONG_SWORD);
        long buys = w.stored("sb", BRONZE_LONG_SWORD);
        List<Long> paid = new ArrayList<>();
        List<Long> took = new ArrayList<>();
        for (String[] m : HandOvers.auditLines(audits, "M", 0)) {
            if (Integer.parseInt(m[7]) != COINS) {
                continue;
            }
            long amount = Long.parseLong(m[9]);
            if (m[5].equalsIgnoreCase("sa") && amount > 0) {
                paid.add(amount);
            } else if (m[5].equalsIgnoreCase("sb") && amount < 0) {
                took.add(-amount);
            }
        }
        if (paid.size() < sales || took.size() < buys) {
            return null;
        }
        long change = 0;
        for (int i = 0; i < sales; i++) {
            change += paid.get(i);
        }
        for (int i = 0; i < buys; i++) {
            change -= took.get(i);
        }
        return Map.of(COINS, change);
    }

    /** One worker: its own Postgres, the proxy its worlds reach it through, and its two worlds. */
    private static final class Worker implements AutoCloseable {
        final Path home;
        final OwnPostgres pg;
        final TcpProxy proxy;
        final String url;
        final KilledWorld one;
        final KilledWorld two;

        Worker(Path home, int number) throws IOException {
            this.home = home;
            this.pg = new OwnPostgres(home.resolve("pg"));
            this.url = pg.fresh("kill" + number);
            String[] names = KINDS.stream().flatMap(k -> Stream.concat(k.one().stream(), k.two().stream())).distinct().toArray(String[]::new);
            Deployed.accountsOf(url, Deployed.dataRoot(), KilledWorld.CABBAGE.conf(), KilledWorld.CABBAGE.realm(), names);
            Pg.exec(url, "INSERT INTO auction_book SELECT id, 1, 1 FROM realms WHERE name = 'kimchi'");
            // One sleep a transaction, at its commit, wherever a character is written.
            Pg.exec(url, "CREATE FUNCTION slow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " IF coalesce(current_setting('kill.slept', true), '') = '' THEN"
                    + " PERFORM set_config('kill.slept', '1', true); PERFORM pg_sleep(1.5); END IF; RETURN NEW; END $$");
            this.proxy = new TcpProxy(pg.port());
            this.one = KilledWorld.on(url, 1, home.resolve("one"), KilledWorld.CABBAGE).through(proxy.port()).overriding("audit_movements=true");
            this.two = KilledWorld.on(url, 2, home.resolve("two"), KilledWorld.CABBAGE).through(proxy.port()).overriding("audit_movements=true");
        }

        @Override
        public void close() throws IOException {
            one.close();
            two.close();
            proxy.close();
            pg.close();
        }
    }

    /** What a round found. */
    private record Round(int number, Kind kind, Aim aim, Fault fault, boolean struck, String target, long scriptMs, boolean over,
            String missed, Map<Integer, long[]> wrong) {}

    @Test
    void each_path_killed_at_a_random_tick_stores_each_item_as_it_promises(@TempDir Path dir) throws Exception {
        int rounds = Integer.getInteger("fastrsc.kill.rounds", 2 * KINDS.size());
        int workers = Integer.getInteger("fastrsc.kill.workers", 1);
        // On the test's own thread: a missing data root's skip (-Pfastrsc.public) thrown on another fails the test.
        TestInputs.dataRoot();
        long seed = Long.getLong("fastrsc.kill.seed", System.nanoTime());
        long minutes = Long.getLong("fastrsc.kill.minutes", 0);
        long until = minutes == 0 ? Long.MAX_VALUE : System.nanoTime() + TimeUnit.MINUTES.toNanos(minutes);
        AtomicInteger next = new AtomicInteger();
        AtomicLongArray lengths = new AtomicLongArray(KINDS.size());
        AtomicIntegerArray points = new AtomicIntegerArray(KINDS.size());
        for (int k = 0; k < KINDS.size(); k++) {
            lengths.set(k, KINDS.get(k).guessMs());
            points.set(k, 1);
        }
        Map<Integer, Round> found = new ConcurrentHashMap<>();
        List<Thread> threads = new ArrayList<>();
        List<Throwable> broke = Collections.synchronizedList(new ArrayList<>());
        for (int i = 0; i < workers; i++) {
            Path home = dir.resolve("worker-" + i);
            int number = i;
            threads.add(Thread.ofPlatform().name("kill-worker-" + i).start(() -> {
                try (Worker wk = new Worker(home, number)) {
                    for (int r = next.getAndIncrement(); r < rounds && (r < KINDS.size() || System.nanoTime() < until); r = next.getAndIncrement()) {
                        Round round = round(wk, r, new Random(mix(seed + r * 0x9E3779B97F4A7C15L)), lengths, points);
                        found.put(r, round);
                        if (round.wrong().isEmpty()) {
                            delete(home.resolve("round-" + r));
                        }
                    }
                } catch (Throwable t) {
                    broke.add(t);
                }
            }));
        }
        for (Thread t : threads) {
            t.join();
        }
        if (!broke.isEmpty()) {
            AssertionError e = new AssertionError("a worker broke off after " + found.size() + " rounds");
            broke.forEach(e::addSuppressed);
            throw e;
        }
        List<Round> all = found.values().stream().sorted(Comparator.comparingInt(Round::number)).toList();
        StringBuilder report = new StringBuilder("random kill, seed " + seed + ": " + all.size() + " rounds on " + workers + " workers"
                + (minutes == 0 ? "" : " in at most " + minutes + " minutes"));
        for (int k = 0; k < KINDS.size(); k++) {
            Kind kind = KINDS.get(k);
            List<Round> of = all.stream().filter(r -> r.kind() == kind).toList();
            report.append("\n  ").append(kind.name()).append(": ").append(of.size()).append(" rounds (");
            for (Aim aim : Aim.values()) {
                report.append(aim.name().toLowerCase(java.util.Locale.ROOT)).append(' ').append(of.stream().filter(r -> r.aim() == aim).count()).append(", ");
            }
            for (Fault fault : Fault.values()) {
                report.append(fault.name().toLowerCase(java.util.Locale.ROOT)).append(' ').append(of.stream().filter(r -> r.fault() == fault).count())
                        .append(", ");
            }
            report.append(of.stream().filter(Round::struck).count()).append(" faults struck before the kill, ")
                    .append(of.stream().filter(Round::over).count()).append(" after the script's end), script ").append(lengths.get(k))
                    .append(" ms, ").append(points.get(k)).append(" commit points");
        }
        List<Round> wrong = all.stream().filter(r -> !r.wrong().isEmpty()).toList();
        List<Round> missed = all.stream().filter(r -> r.missed() != null).toList();
        for (Round r : missed) {
            report.append("\n  round ").append(r.number()).append(", ").append(r.kind().name()).append(", ").append(r.fault())
                    .append(": the script failed before the kill: ").append(r.missed());
        }
        for (Round r : wrong) {
            report.append("\n  round ").append(r.number()).append(", ").append(r.kind().name()).append(", ").append(r.aim()).append(", ")
                    .append(r.fault()).append(", world ").append(r.target()).append(", script ").append(r.over() ? "over" : "cut short").append(':');
            r.wrong().forEach((id, v) -> report.append(" item ").append(id).append(' ').append(v[0]).append(" -> ").append(v[1])
                    .append(v.length < 3 ? "" : v[2] == Long.MIN_VALUE ? " (its prices not in the audit log)" : " (expected " + v[2] + ")"));
        }
        System.out.println(report);
        assertTrue(wrong.isEmpty(), report.toString());
        assertTrue(minutes == 0 ? all.size() == rounds : all.size() >= Math.min(rounds, KINDS.size()), report.toString());
        for (Kind kind : KINDS) {
            assertTrue(all.stream().anyMatch(r -> r.kind() == kind && r.over()), kind.name() + "'s script never ran to its end: " + report);
        }
        // A script can fail of its own (a restock, a missed click, a fault it met): a round that did is still counted, but
        // most must run.
        assertTrue(missed.size() * 4 <= all.size(), report.toString());
    }

    private static Round round(Worker wk, int number, Random random, AtomicLongArray lengths, AtomicIntegerArray points) throws Exception {
        int k = number % KINDS.size();
        Kind kind = KINDS.get(k);
        for (String n : Stream.concat(kind.one().stream(), kind.two().stream()).toList()) {
            String id = "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + n + "')";
            Pg.exec(wk.url, "UPDATE characters SET inv_item = '{}', inv_amount = '{}', inv_noted = '{}', inv_worn = '{}' WHERE id = " + id);
            Pg.exec(wk.url, "UPDATE character_banks SET item = '{}', amount = '{}', noted = '{}', worn = CASE WHEN worn IS NULL THEN NULL"
                    + " ELSE '{}'::boolean[] END WHERE character_id = " + id);
        }
        kind.setup().write(wk.one);
        Map<Integer, Long> before = totals(wk.one);
        Path logs = wk.home.resolve("round-" + number);
        boolean hop = !kind.two().isEmpty();
        Play p = new Play(wk.one, hop ? wk.two : null);
        List<Path> audits = new ArrayList<>();
        wk.one.logsIn(logs.resolve("one")).boot();
        audits.add(wk.one.audit());
        if (hop) {
            wk.two.logsIn(logs.resolve("two")).boot();
            audits.add(wk.two.audit());
        }
        int address = 2;
        for (String n : kind.one()) {
            p.clients.put(n, wk.one.logIn(n, "127.0.0." + address++));
        }
        for (String n : kind.two()) {
            p.clients.put(n, wk.two.logIn(n, "127.0.0." + address++));
        }
        // A path's first round runs its script to the end with no fault, measuring it, and is killed in the 1.5 s after it.
        boolean first = number < KINDS.size();
        Aim aim = first ? Aim.AFTER_THE_END : random.nextBoolean() ? Aim.UNIFORM : Aim.AT_A_COMMIT;
        Fault fault = first ? Fault.NONE : Fault.values()[random.nextInt(Fault.values().length)];
        KilledWorld target = hop && random.nextBoolean() ? wk.two : wk.one;
        KilledWorld other = hop ? target == wk.one ? wk.two : wk.one : null;
        long window = lengths.get(k) + 1_500;
        long otherAfter = random.nextLong(3_000);
        long faultAt = random.nextLong(window);
        long cutFor = 300 + random.nextLong(2_700);
        long start = System.nanoTime();
        Thread killer = null;
        try (CommitPoints commits = new CommitPoints(audits, false)) {
            switch (aim) {
                case UNIFORM -> killer = timed(target, other, otherAfter, start + TimeUnit.MILLISECONDS.toNanos(random.nextLong(window)));
                case AT_A_COMMIT -> {
                    // Half the time within the commit's own moments, half within two ticks of it.
                    long jitter = random.nextBoolean() ? random.nextLong(50) : random.nextLong(2 * TICK_MS);
                    killer = aimed(target, other, otherAfter, commits, 1 + random.nextInt(points.get(k)), jitter,
                            start + TimeUnit.MILLISECONDS.toNanos(window));
                }
                case AFTER_THE_END -> { }
            }
            java.util.concurrent.atomic.AtomicBoolean struck = new java.util.concurrent.atomic.AtomicBoolean();
            Thread faulty = fault == Fault.NONE ? null : fault(wk, p, fault, faultAt, cutFor, struck);
            String missed = null;
            boolean over = false;
            try {
                kind.script().run(p);
                over = true;
                long took = (System.nanoTime() - start) / 1_000_000;
                if (first) {
                    lengths.set(k, took);
                    killer = timed(target, other, otherAfter, System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(random.nextLong(1_500)));
                }
                // The worlds live on until the kill, their players kept connected.
                while (true) {
                    target.pass(Duration.ofMillis(300));
                }
            } catch (KilledWorld.Killed | IOException e) {
                if (!p.killed()) {
                    missed = String.valueOf(e);
                }
            } catch (Throwable t) {
                if (!p.killed()) {
                    missed = String.valueOf(t).lines().findFirst().orElse("");
                }
            }
            if (killer == null) {
                target.kill();
                if (other != null) {
                    other.kill();
                }
            } else {
                killer.join();
            }
            if (first) {
                points.set(k, Math.max(1, commits.count()));
            }
            if (faulty != null) {
                faulty.join();
            }
            wk.proxy.heal();
            Pg.exec(wk.url, "DROP TRIGGER IF EXISTS slow ON characters");
            wk.one.quiet();
            Map<Integer, Long> after = totals(wk.one);
            Map<Integer, long[]> wrong = new LinkedHashMap<>();
            Map<Integer, Long> change = kind.expect() == null ? Map.of() : kind.expect().change(wk.one, audits);
            if (change == null) {
                wrong.put(COINS, new long[] {before.get(COINS), after.get(COINS), Long.MIN_VALUE});
                change = Map.of();
            }
            for (int id : ITEMS) {
                long was = before.get(id);
                long is = after.get(id);
                if (change.containsKey(id)) {
                    if (is != was + change.get(id)) {
                        wrong.put(id, new long[] {was, is, was + change.get(id)});
                    }
                    continue;
                }
                Rule rule = kind.rules().getOrDefault(id, Rule.SAME);
                if (rule == Rule.SAME && is != was || rule == Rule.NO_MORE && is > was) {
                    wrong.put(id, new long[] {was, is});
                }
            }
            return new Round(number, kind, aim, fault, struck.get(), target == wk.one ? "one" : "two", lengths.get(k), over, missed, wrong);
        }
    }

    /** A thread that kills {@code target} at {@code at} (a nano time), and the other world, if any, {@code otherAfter} ms later. */
    private static Thread timed(KilledWorld target, KilledWorld other, long otherAfter, long at) {
        return Thread.ofPlatform().daemon().name("killer").start(() -> {
            try {
                long wait = at - System.nanoTime();
                if (wait > 0) {
                    TimeUnit.NANOSECONDS.sleep(wait);
                }
                kill(target, other, otherAfter);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        });
    }

    /**
     * A thread that kills {@code target} {@code jitterMs} after {@code commits} has seen its {@code n}th commit point, or
     * after {@code deadline} (a nano time) if it has not by then; and the other world, if any, {@code otherAfter} ms later.
     */
    private static Thread aimed(KilledWorld target, KilledWorld other, long otherAfter, CommitPoints commits, int n, long jitterMs,
            long deadline) {
        return Thread.ofPlatform().daemon().name("killer").start(() -> {
            try {
                while (commits.count() < n && System.nanoTime() < deadline) {
                    Thread.sleep(1);
                }
                Thread.sleep(jitterMs);
                kill(target, other, otherAfter);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        });
    }

    private static void kill(KilledWorld target, KilledWorld other, long otherAfter) throws InterruptedException {
        target.kill();
        if (other != null) {
            Thread.sleep(otherAfter);
            other.kill();
        }
    }

    /**
     * A thread that makes {@code fault} on the database's side {@code atMs} into the round, unless a world is killed by
     * then; {@code struck} once it has (a lost answer once a commit was held and the link cut).
     */
    private static Thread fault(Worker wk, Play p, Fault fault, long atMs, long cutFor, java.util.concurrent.atomic.AtomicBoolean struck) {
        return Thread.ofPlatform().daemon().name("fault").start(() -> {
            try {
                Thread.sleep(atMs);
                if (p.killed()) {
                    return;
                }
                switch (fault) {
                    case CUT -> {
                        wk.proxy.partition();
                        struck.set(true);
                        Thread.sleep(cutFor);
                        wk.proxy.heal();
                    }
                    case LOST_ANSWER -> {
                        // The next transaction that writes a character sleeps at its commit; the world's link is cut while
                        // it does, so the commit lands and the world is told the database is out of reach.
                        Pg.exec(wk.url, "CREATE CONSTRAINT TRIGGER slow AFTER UPDATE ON characters DEFERRABLE INITIALLY DEFERRED"
                                + " FOR EACH ROW EXECUTE FUNCTION slow()");
                        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
                        while (Pg.one(wk.url, SLEEPING) == 0 && !p.killed() && System.nanoTime() < deadline) {
                            Thread.sleep(2);
                        }
                        if (Pg.one(wk.url, SLEEPING) > 0) {
                            wk.proxy.partition();
                            struck.set(true);
                        }
                        // Taken once every transaction at its commit has committed: each holds the table until then.
                        Pg.exec(wk.url, "DROP TRIGGER IF EXISTS slow ON characters");
                        wk.proxy.heal();
                    }
                    case RESTART -> {
                        struck.set(true);
                        wk.pg.restart();
                    }
                    case CRASH -> {
                        struck.set(true);
                        wk.pg.crash();
                    }
                    case NONE -> { }
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } catch (IOException e) {
                throw new java.io.UncheckedIOException(e);
            }
        });
    }

    /** SplitMix64's finaliser: seeds a round apart give draws apart, as {@link Random}'s first draws of near seeds are not. */
    private static long mix(long z) {
        z = (z ^ z >>> 30) * 0xBF58476D1CE4E5B9L;
        z = (z ^ z >>> 27) * 0x94D049BB133111EBL;
        return z ^ z >>> 31;
    }

    /** How many of each item the realm is stored with: every character's, the auction house's listings and claims. */
    private static Map<Integer, Long> totals(KilledWorld w) {
        Map<Integer, Long> t = new LinkedHashMap<>();
        for (int id : ITEMS) {
            t.put(id, w.stored(id));
        }
        return t;
    }

    private static void delete(Path p) throws IOException {
        if (!Files.exists(p)) {
            return;
        }
        try (Stream<Path> s = Files.walk(p)) {
            for (Path f : s.sorted(Comparator.reverseOrder()).toList()) {
                Files.delete(f);
            }
        }
    }
}

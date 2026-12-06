package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.TcpProxy;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.net.ServerSocket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The soak (docs/item-integrity.md §9, §14.7). A deployment of three worlds, each in a JVM of its own, on a Postgres of
 * the test's own that they reach through a proxy: Uranium as world 1, Cabbage, with the auction house, as worlds 2 and
 * 3. The load generator's players play every world ({@code fastrsc.load.Crowd}, in a JVM of its own), and a hand-over
 * activity runs on every path of §4, each a run of a scripted hand-over between players of its own: on Uranium a trade,
 * a duel's stake, a drop taken once public, a death to a player in the wilderness, a death to an NPC whose pile another
 * takes, a cracker, the Seers party chest, a gnome ball thrown, and another's public drop grabbed by Telekinetic Grab as
 * a third player takes it; on Cabbage a drop taken in a loot-sharing party, a shop's sales and buy, an auction sale bought
 * and collected, one cancelled, a trade whose confirm and a listing come in one tick, and a trade whose receiver hops
 * from world 2 to world 3 and trades the item on there. The receivers' saves are by logout, and in the hop's by the hop.
 * <p>Once each activity has run once, every interval (drawn within a quarter of it) a world is killed ({@code SIGKILL})
 * at a moment drawn over 8 s or aimed within two ticks of its next commit point, after a fault on the database's side
 * drawn as the kill harness draws it (none, the link cut, a commit answer lost, Postgres restarted or crashed), and
 * taken over: booted again, its new instance reaping the dead one. After each kill the ledger is audited from the
 * killed world's audit log:
 * {@code conserve} for each item id the activities use (a duplicate is a pass stored for the taker and not the giver)
 * and {@code check all} (a span between two committed saves that the logged changes do not explain). After each run
 * of an activity, its players offline, each item id it uses is counted over its players and, for the auction house's,
 * the house, as the kill harness counts it: exactly as before the run, or at most as often for one that can lie on the
 * ground at a kill or that a spell uses up, the shop's coins by its audit log's prices. Any wrong count fails the soak.
 * <p>{@code -Dfastrsc.soak.minutes} (8), {@code -Dfastrsc.soak.killEvery} (seconds, 60), {@code -Dfastrsc.soak.players}
 * (the crowd a world, 6), {@code -Dfastrsc.soak.seed}, {@code -Dfastrsc.soak.heap} (a world's JVM's, 512m) and
 * {@code -Dfastrsc.soak.dir} (its files, else a temporary directory). Needs {@code -Dfastrsc.dataRoot}, the deployment's
 * jar ({@code :backbone:fatJar}) and the crowd's class path, which the build passes. The two sides of a hand-over are
 * saved together, a trade's and a duel's saves are joint, an operation is one transaction:
 * deliberate deviations (design §2, D-joint-saves, D-handovers-saved-together, D-auction-operations).
 */
@Tag("soak")
class SoakTest {

    private static final int COINS = KilledWorld.COINS;
    private static final int PICKAXE = KilledWorld.BRONZE_PICKAXE;
    private static final int IRON_MACE = 0;
    private static final int IRON_SHORT_SWORD = 1;
    private static final int WOODEN_SHIELD = 4;
    private static final int MEDIUM_IRON_HELMET = 5;
    private static final int LARGE_IRON_HELMET = 6;
    private static final int BRONZE_LONG_SWORD = 70;
    private static final int BRONZE_AXE = 87;
    private static final int CHRISTMAS_CRACKER = 575;
    /** The party hats a cracker on a world without custom sprites holds (ChristmasCracker.java:21-28). */
    private static final int[] PARTY_HATS = {576, 577, 578, 579, 580, 581};
    /** Not an item: the cracker and the hats counted as one, as a pull leaves one or the other. */
    private static final int CRACKER_OR_HAT = -CHRISTMAS_CRACKER;
    private static final int GNOME_BALL = 981;

    private static final int DUEL_REQUEST = 103;
    private static final int DUEL_OFFER = 33;
    private static final int DUEL_FIRST_ACCEPT = 176;
    private static final int DUEL_SECOND_ACCEPT = 77;
    private static final int PLAYER_ATTACK = 171;
    private static final int INTERFACE_OPTIONS = 199;
    private static final int PARTY = 12;
    private static final int PARTY_INVITE = 2;
    private static final int PARTY_ACCEPT = 3;
    private static final int SHOPKEEPER = 55;
    private static final int SHOP_ASSISTANT = 83;
    private static final int EVENT_STAFF = 7;
    /** The chest the {@code seers} command puts up (Event.java:912), at 495, 467 downstairs (Event.java:907). */
    private static final int SEERS_PARTY_CHEST = 18;
    /** The exchange wait between two of a player's auction actions (InterfaceOptionHandler.java:311, :323, :332), with room. */
    private static final Duration EXCHANGE = Duration.ofMillis(3_500);
    private static final int X = 120;
    private static final int Y = 648;
    private static final String SLEEPING =
            "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()";

    private enum Rule { SAME, NO_MORE }

    private enum Fault { NONE, CUT, LOST_ANSWER, RESTART, CRASH }

    private enum Aim { UNIFORM, AT_A_COMMIT }

    /** A world of the deployment: killed and booted again by the soak, waited for by the activities. */
    private static final class Station {
        final int number;
        final KilledWorld w;
        /** The world's {@code game_tick}. */
        final long tickMs;
        volatile boolean up;
        final AtomicInteger deaths = new AtomicInteger();

        Station(int number, KilledWorld w, long tickMs) {
            this.number = number;
            this.w = w;
            this.tickMs = tickMs;
        }

        void awaitUp() throws InterruptedException {
            long deadline = System.nanoTime() + TimeUnit.MINUTES.toNanos(5);
            while (!up) {
                if (System.nanoTime() > deadline) {
                    throw new IllegalStateException("world " + number + " not back up in 5 minutes");
                }
                Thread.sleep(100);
            }
        }

        /** The audit log's file name stem: the world's name, lower case. */
        String auditName() {
            return Deployed.name(number).toLowerCase(java.util.Locale.ROOT);
        }
    }

    /** A run of an activity: its stations, its players' clients and where each logged in. */
    private static final class Run {
        final Station one;
        final Station two;
        final Map<String, Client> clients = new LinkedHashMap<>();
        final Map<String, Station> at = new HashMap<>();
        final String addresses;
        int address = 2;

        Run(Station one, Station two, String addresses) {
            this.one = one;
            this.two = two;
            this.addresses = addresses;
        }

        Client c(String name) {
            return clients.get(name);
        }

        /** {@code name} logged in on {@code s} from an address of its own, a refused login tried again as a client would. */
        Client logIn(Station s, String name) throws Exception {
            String from = addresses + address++;
            for (int i = 0; ; i++) {
                try {
                    Client c = s.w.logIn(name, from);
                    clients.put(name, c);
                    at.put(name, s);
                    return c;
                } catch (AssertionError e) {
                    if (i == 9) {
                        throw e;
                    }
                    s.w.pass(Duration.ofSeconds(1));
                }
            }
        }
    }

    private interface Script {
        void run(Run r) throws Exception;
    }

    private interface Setup {
        void write(KilledWorld w);
    }

    /** Each id's expected change over the run, from what is stored and what the audit log holds since the run began. */
    private interface Expect {
        Map<Integer, Long> change(KilledWorld w, List<Path> audits, long fromMs) throws IOException;
    }

    /**
     * An activity: whether it runs on Cabbage (worlds 2 and 3) or Uranium (world 1), its players on its first world and on
     * its second, what they are written with before a run, whether it uses the auction house, each item id it counts
     * with its rule, an expectation where the rule is not enough, and its script.
     */
    private record Activity(String name, boolean cabbage, List<String> first, List<String> second, Setup setup, boolean house,
            Map<Integer, Rule> items, Expect expect, Script script) {}

    private static final List<Activity> ACTIVITIES = List.of(
            new Activity("trade", false, List.of("ta", "tb"), List.of(), w -> w.give("ta", IRON_MACE, 1).at("ta", X, Y).at("tb", X + 1, Y),
                    false, Map.of(IRON_MACE, Rule.SAME), null, r -> {
                        KilledWorld w = r.one.w;
                        w.pass(Duration.ofSeconds(1));
                        HandOvers.trade(w, r.c("ta"), r.c("tb"), IRON_MACE, 1);
                        w.until(HandOvers.held(() -> w.stored("tb", IRON_MACE) == 1), "the trade's saves");
                    }),
            // The loser at 1 of 10 hits, the winner's 99s: the loser's first hit taken ends the duel, its stake to the
            // ground as the winner's, both saved at the death (WorldDeathTest). The lower level strikes first
            // (PlayerDuelHandler.java:283-296), so the winner's hits are made full each run: the loser's first swings would
            // wear them down run by run until one killed it.
            new Activity("stake", false, List.of("ka", "kb"), List.of(), w -> w.give("ka", IRON_SHORT_SWORD, 1).at("ka", X, Y)
                    .at("kb", X + 1, Y).skill("kb", KilledWorld.ATTACK, 99, 99).skill("kb", KilledWorld.STRENGTH, 99, 99)
                    .skill("kb", KilledWorld.HITS, 10, 10).skill("ka", KilledWorld.HITS, 1, 10), false, Map.of(IRON_SHORT_SWORD, Rule.NO_MORE),
                    null, r -> {
                        KilledWorld w = r.one.w;
                        Client a = r.c("ka");
                        Client b = r.c("kb");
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
                    }),
            // A player's drop is its own for 64 s of game time (GroundItem.java:129, :165); then anyone's.
            new Activity("drop", false, List.of("pa", "pb"), List.of(), w -> w.give("pa", WOODEN_SHIELD, 1).at("pa", X, Y).at("pb", X, Y),
                    false, Map.of(WOODEN_SHIELD, Rule.NO_MORE), null, r -> {
                        KilledWorld w = r.one.w;
                        w.pass(Duration.ofSeconds(2));
                        w.drop(r.c("pa"), 0);
                        w.pass(Duration.ofSeconds(70));
                        w.takeUntilTaken(r.c("pb"), X, Y, WOODEN_SHIELD);
                    }),
            // Equal levels, so the wilderness lets the killer attack; the victim, at 1 of 99 hits, hits back, and the
            // killer's 99 keep it alive (WorldDeathTest). Level 2 of the wilderness, 19 tiles from any NPC's spawn, so no
            // skeleton takes the kill; the killer is told it won (Player.java:2225), and its save holds the coins.
            new Activity("death to a player", false, List.of("va", "vb"), List.of(), w -> {
                        w.give("va", COINS, 1_000).at("va", 180, 420).at("vb", 181, 420);
                        for (String n : new String[] {"va", "vb"}) {
                            w.skill(n, KilledWorld.ATTACK, 99, 99).skill(n, KilledWorld.STRENGTH, 99, 99);
                        }
                        w.skill("va", KilledWorld.HITS, 1, 99).skill("vb", KilledWorld.HITS, 99, 99);
                    }, false, Map.of(COINS, Rule.NO_MORE), null, r -> {
                        KilledWorld w = r.one.w;
                        Client victim = r.c("va");
                        Client killer = r.c("vb");
                        w.pass(Duration.ofSeconds(2));
                        for (int i = 0; i < 10 && !victim.seen.died(); i++) {
                            killer.send(PLAYER_ATTACK, KilledWorld.shorts(w.index(victim)));
                            w.pass(Duration.ofSeconds(3));
                        }
                        w.died(victim);
                        w.heard(killer, "You have defeated");
                        w.takeUntilTaken(killer, 180, 420, COINS);
                        w.logOut(killer, "vb");
                        w.until(HandOvers.held(() -> w.stored("vb", COINS) == 1_000), "the killer's save holds the coins");
                    }),
            new Activity("cracker", false, List.of("ca", "cb"), List.of(), w -> w.give("ca", CHRISTMAS_CRACKER, 1).at("ca", X, Y)
                    .at("cb", X + 1, Y), false, Map.of(CRACKER_OR_HAT, Rule.SAME), null, r -> {
                        KilledWorld w = r.one.w;
                        w.pass(Duration.ofSeconds(2));
                        for (int i = 0; i < 10 && r.c("ca").seen.heard("prize") == null; i++) {
                            w.useOnPlayer(r.c("ca"), r.c("cb"), 0);
                            w.pass(Duration.ofSeconds(4));
                        }
                        w.heard(r.c("ca"), "prize");
                    }),
            // The item lands on a tile of the hall drawn at random (SeersPartyChest.java:57-64).
            new Activity("party chest", false, List.of("eh", "eg", "et"), List.of(), w -> w.group("eh", EVENT_STAFF).give("eg", PICKAXE, 1)
                    .at("eh", 493, 468).at("eg", 494, 467).at("et", 493, 466), false, Map.of(PICKAXE, Rule.NO_MORE), null, r -> {
                        KilledWorld w = r.one.w;
                        Client host = r.c("eh");
                        w.pass(Duration.ofSeconds(2));
                        // The command switches the chest on or off.
                        w.command(host, "seers");
                        w.until(() -> host.seen.heard("has been enabled") != null || host.seen.heard("has been disabled") != null, "the chest switched");
                        if (host.seen.heard("has been enabled") == null) {
                            w.command(host, "seers");
                            w.heard(host, "has been enabled");
                        }
                        w.scenery(SEERS_PARTY_CHEST, 495, 467);
                        w.untilPackChanges(r.c("eg"), "putting the pickaxe in the chest", () -> w.useOnScenery(r.c("eg"), 495, 467, 0));
                        w.fetch(r.c("et"), PICKAXE);
                    }),
            new Activity("script", false, List.of("ga", "gb"), List.of(), w -> w.give("ga", GNOME_BALL, 1).at("ga", X, Y).at("gb", X + 1, Y),
                    false, Map.of(GNOME_BALL, Rule.SAME), null, r -> {
                        KilledWorld w = r.one.w;
                        w.pass(Duration.ofSeconds(1));
                        w.untilPackChanges(r.c("gb"), "being thrown the gnome ball", () -> w.useOnPlayer(r.c("ga"), r.c("gb"), 0));
                    }),
            // Another's drop, once public, grabbed from the next tile while a third player on its tile takes it: one gets
            // it. The grab uses up its runes.
            new Activity("telegrab", false, List.of("ra", "rb", "rc"), List.of(), w -> w.give("ra", PICKAXE, 1).give("rb", HandOvers.AIR_RUNE, 1)
                    .give("rb", HandOvers.LAW_RUNE, 1).skill("rb", KilledWorld.MAGIC, 40, 40).at("ra", X, Y).at("rb", X + 1, Y).at("rc", X, Y),
                    false, Map.of(PICKAXE, Rule.NO_MORE, HandOvers.AIR_RUNE, Rule.NO_MORE, HandOvers.LAW_RUNE, Rule.NO_MORE), null,
                    r -> HandOvers.telegrabRace(r.one.w, r.c("ra"), r.c("rb"), r.c("rc"), PICKAXE, X, Y)),
            // A goblin's kill leaves the victim's coins on the ground; another, whose levels keep the goblins off it,
            // takes them once its client sees them. The victim's one hit is its maximum too, so no restoration raises it
            // while it wins a fight.
            new Activity("death to an NPC", false, List.of("na", "nb"), List.of(), w -> {
                        w.give("na", COINS, 1_000).at("na", 116, 632).at("nb", 115, 632).skill("na", KilledWorld.HITS, 1, 1);
                        for (int skill : new int[] {KilledWorld.ATTACK, KilledWorld.DEFENSE, KilledWorld.STRENGTH, KilledWorld.HITS}) {
                            w.skill("nb", skill, 99, 99);
                        }
                    }, false, Map.of(COINS, Rule.NO_MORE), null, r -> HandOvers.deathToAnNpc(r.one.w, r.c("na"), r.c("nb"), COINS)),
            // A loot-sharing party's drop is every member's at once (GroundItem.java:107-130). Each leaves any party of
            // an earlier run first; the leader's command switches the sharing on or off.
            new Activity("drop in a party", true, List.of("da", "db"), List.of(), w -> w.give("da", WOODEN_SHIELD, 1).at("da", X, Y).at("db", X, Y),
                    false, Map.of(WOODEN_SHIELD, Rule.NO_MORE), null, r -> {
                        KilledWorld w = r.one.w;
                        Client a = r.c("da");
                        Client b = r.c("db");
                        w.command(a, "leaveparty");
                        w.command(b, "leaveparty");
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
                        w.until(() -> b.seen.heard("Loot Sharing has been @gre@Enabled") != null || b.seen.heard("Loot Sharing has been @red@Disabled") != null,
                                "the loot sharing switched");
                        if (b.seen.heard("Loot Sharing has been @gre@Enabled") == null) {
                            w.command(a, "shareloot");
                            w.heard(b, "Loot Sharing has been @gre@Enabled");
                        }
                        w.drop(a, 0);
                        w.takeUntilTaken(b, X, Y, WOODEN_SHIELD);
                    }),
            // Inside Lumbridge's general store, where either keeper opens its stock (GeneralStore.java:116-119).
            new Activity("shop", true, List.of("sa", "sb"), List.of(), w -> w.give("sa", BRONZE_LONG_SWORD, 1).give("sa", BRONZE_LONG_SWORD, 1)
                    .give("sb", COINS, 1_000).at("sa", 134, 641).at("sb", 135, 641), false, Map.of(BRONZE_LONG_SWORD, Rule.NO_MORE),
                    SoakTest::shopCoins, r -> {
                        KilledWorld w = r.one.w;
                        Client a = r.c("sa");
                        Client b = r.c("sb");
                        w.pass(Duration.ofSeconds(1));
                        openShop(w, a);
                        openShop(w, b);
                        w.untilPackChanges(a, "selling a sword", () -> w.sell(a, BRONZE_LONG_SWORD));
                        w.untilPackChanges(a, "selling the other sword", () -> w.sell(a, BRONZE_LONG_SWORD));
                        w.untilPackChanges(b, "buying a sword", () -> w.buy(b, BRONZE_LONG_SWORD));
                    }),
            // By an auction clerk and the bankers in Varrock's east bank, over 100 total levels (Auctioneers.java:49).
            new Activity("auction sale", true, List.of("aa", "ab"), List.of(), w -> auctioneers(w, "aa", "ab").give("aa", BRONZE_AXE, 1)
                    .give("ab", COINS, 100), true, Map.of(BRONZE_AXE, Rule.SAME, COINS, Rule.SAME), null, r -> {
                        KilledWorld w = r.one.w;
                        long listing = listed(w, r.c("aa"), r.c("ab"), "aa");
                        w.auction(r.c("ab"), 0, (int) listing, 1);
                        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auctions WHERE id = " + listing + " AND sold_out") == 1), "sold");
                        w.pass(EXCHANGE);
                        w.collect(r.c("aa"));
                        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auction_claims WHERE NOT claimed AND character_id = "
                                + character("aa")) == 0), "collected");
                    }),
            new Activity("auction cancel", true, List.of("aa", "ab"), List.of(), w -> auctioneers(w, "aa", "ab").give("aa", BRONZE_AXE, 1)
                    .give("ab", COINS, 100), true, Map.of(BRONZE_AXE, Rule.SAME, COINS, Rule.SAME), null, r -> {
                        KilledWorld w = r.one.w;
                        long listing = listed(w, r.c("aa"), r.c("ab"), "aa");
                        w.auction(r.c("aa"), 2, (int) listing);
                        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auctions WHERE id = " + listing + " AND cancelled") == 1),
                                "cancelled");
                    }),
            // A hand-over and an operation by the same player in one tick, so in one save pass: the seller's confirm ends
            // the trade, and its listing comes in the same write (AuctionDeathTest).
            new Activity("trade and list", true, List.of("xa", "xb"), List.of(), w -> auctioneers(w, "xa", "xb").give("xa", LARGE_IRON_HELMET, 1)
                    .give("xb", COINS, 100), true, Map.of(LARGE_IRON_HELMET, Rule.SAME, COINS, Rule.SAME), null, r -> {
                        KilledWorld w = r.one.w;
                        Client s = r.c("xa");
                        Client b = r.c("xb");
                        long before = retried(() -> Pg.one(w.url, "SELECT count(*) FROM auctions WHERE seller = " + character("xa")));
                        w.openAuction(s);
                        w.pass(EXCHANGE);
                        b.send(HandOvers.TRADE_REQUEST, KilledWorld.shorts(w.index(s)));
                        w.pass(Duration.ofSeconds(1));
                        s.send(HandOvers.TRADE_REQUEST, KilledWorld.shorts(w.index(b)));
                        w.pass(Duration.ofMillis(1_500));
                        b.send(HandOvers.TRADE_OFFER, KilledWorld.offer(COINS, 100));
                        w.pass(Duration.ofMillis(1_500));
                        b.send(HandOvers.TRADE_ACCEPT);
                        s.send(HandOvers.TRADE_ACCEPT);
                        w.pass(Duration.ofMillis(1_500));
                        b.send(HandOvers.TRADE_CONFIRM);
                        w.pass(Duration.ofSeconds(1));
                        ByteArrayOutputStream both = new ByteArrayOutputStream();
                        both.write(Client.frame(HandOvers.TRADE_CONFIRM));
                        both.write(KilledWorld.auctionFrame(1, LARGE_IRON_HELMET, 1, 100));
                        s.write(both.toByteArray());
                        w.until(HandOvers.held(() -> Pg.one(w.url, "SELECT count(*) FROM auctions WHERE seller = " + character("xa")) > before), "listed");
                    }),
            // The receiver leaves world 2 as soon as the trade is saved, logs into world 3 and trades the helmet on there.
            new Activity("hop", true, List.of("ha", "hb"), List.of("hc"), w -> w.give("ha", MEDIUM_IRON_HELMET, 1).at("ha", X, Y)
                    .at("hb", X + 1, Y).at("hc", X + 2, Y), false, Map.of(MEDIUM_IRON_HELMET, Rule.SAME), null, r -> {
                        KilledWorld one = r.one.w;
                        KilledWorld two = r.two.w;
                        one.pass(Duration.ofSeconds(1));
                        HandOvers.trade(one, r.c("ha"), r.c("hb"), MEDIUM_IRON_HELMET, 1);
                        one.until(HandOvers.held(() -> one.stored("hb", MEDIUM_IRON_HELMET) == 1), "the first trade's saves");
                        one.logOut(r.c("hb"), "hb");
                        r.clients.remove("hb");
                        Client hopped = r.logIn(r.two, "hb");
                        two.pass(Duration.ofSeconds(1));
                        HandOvers.trade(two, hopped, r.c("hc"), MEDIUM_IRON_HELMET, 1);
                        two.until(HandOvers.held(() -> two.stored("hc", MEDIUM_IRON_HELMET) == 1), "the second trade's saves");
                    }));

    /**
     * The store's stock opened by either keeper (GeneralStore.java:116-119), the other tried when one does not answer: the
     * crowd's players talk to the keepers too, and a keeper in a talk is "busy at the moment" (NpcTalkTo.java:62).
     */
    private static void openShop(KilledWorld w, Client c) throws Exception {
        for (int i = 0; ; i++) {
            try {
                w.talk(c, i % 2 == 0 ? SHOPKEEPER : SHOP_ASSISTANT, 0, KilledWorld.SHOP);
                return;
            } catch (AssertionError e) {
                if (i == 5) {
                    throw e;
                }
            }
        }
    }

    private static String character(String name) {
        return "(SELECT c.id FROM characters c JOIN accounts i ON i.id = c.account_id WHERE lower(i.username) = '" + name + "')";
    }

    /** The two players by the clerk; the house is left as it is, its listings' ids going on. */
    private static KilledWorld auctioneers(KilledWorld w, String a, String b) {
        for (String n : new String[] {a, b}) {
            w.at(n, 152, 502).skill(n, KilledWorld.ATTACK, 99, 99);
        }
        return w;
    }

    /** Both in the auction house, {@code seller}'s axe listed for 100 coins: the listing's id. */
    private static long listed(KilledWorld w, Client a, Client b, String seller) throws Exception {
        String last = "SELECT coalesce(max(id), 0) FROM auctions WHERE seller = " + character(seller);
        long before = retried(() -> Pg.one(w.url, last));
        w.openAuction(a);
        w.openAuction(b);
        w.pass(EXCHANGE);
        w.auction(a, 1, BRONZE_AXE, 1, 100);
        w.until(HandOvers.held(() -> Pg.one(w.url, last) > before), "listed");
        w.pass(EXCHANGE);
        return retried(() -> Pg.one(w.url, last));
    }

    /**
     * The shop's coins: the seller stored after its first {@code 2 - swords} sales of the run gained their prices, the
     * buyer stored after its buy paid its price; each price as the audit log's movement lines since the run began have it.
     */
    private static Map<Integer, Long> shopCoins(KilledWorld w, List<Path> audits, long fromMs) throws IOException {
        long sales = 2 - w.stored("sa", BRONZE_LONG_SWORD);
        long buys = w.stored("sb", BRONZE_LONG_SWORD);
        List<Long> paid = new ArrayList<>();
        List<Long> took = new ArrayList<>();
        for (String[] m : HandOvers.auditLines(audits, "M", fromMs)) {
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

    /** What a run of an activity found. */
    private record Ran(Activity activity, boolean over, boolean killed, String missed, Map<Integer, long[]> wrong) {}

    /** What a kill and the audit after it found. */
    private record Killed(int world, Aim aim, Fault fault, boolean struck, long duplicates, long losses, long unexplained, String found) {}

    /** The soak's deployment and what it found, shared by its threads. */
    private static final class Soak {
        final Path dir;
        final OwnPostgres pg;
        final String url;
        final TcpProxy proxy;
        final List<Station> stations = new ArrayList<>();
        final List<Ran> runs = Collections.synchronizedList(new ArrayList<>());
        final List<Killed> kills = Collections.synchronizedList(new ArrayList<>());
        volatile boolean stopping;

        Soak(Path dir) throws IOException {
            this.dir = dir;
            this.pg = new OwnPostgres(dir.resolve("pg"));
            this.url = pg.fresh("soak");
            this.proxy = new TcpProxy(pg.port());
        }
    }

    @Test
    void every_path_under_load_with_worlds_killed_stores_each_item_as_it_promises(@TempDir Path temp) throws Exception {
        String crowdClassPath = System.getProperty("fastrsc.crowd.classpath");
        if (crowdClassPath == null) {
            throw new IllegalStateException("no -Dfastrsc.crowd.classpath: :backbone:soakTest passes the crowd's class path");
        }
        long minutes = Long.getLong("fastrsc.soak.minutes", 8);
        long killEvery = Long.getLong("fastrsc.soak.killEvery", 60);
        int players = Integer.getInteger("fastrsc.soak.players", 6);
        long seed = Long.getLong("fastrsc.soak.seed", System.nanoTime());
        String heap = System.getProperty("fastrsc.soak.heap", "512m");
        Path dir = Path.of(System.getProperty("fastrsc.soak.dir", temp.toString()));
        Files.createDirectories(dir);
        Random random = new Random(seed);
        long start = System.nanoTime();
        long end = start + TimeUnit.MINUTES.toNanos(minutes);
        Soak soak = new Soak(dir);
        Process crowd = null;
        try {
            Path root = Deployed.dataRoot();
            List<String> uranium = ACTIVITIES.stream().filter(a -> !a.cabbage()).flatMap(a -> a.first().stream()).distinct().toList();
            List<String> cabbage = ACTIVITIES.stream().filter(Activity::cabbage).flatMap(a -> Stream.concat(a.first().stream(), a.second().stream()))
                    .distinct().toList();
            Deployed.accountsOf(soak.url, root, KilledWorld.URANIUM.conf(), Fixtures.RADIUM, uranium.toArray(String[]::new));
            Deployed.accountsOf(soak.url, root, KilledWorld.CABBAGE.conf(), Fixtures.KIMCHI, cabbage.toArray(String[]::new));
            Pg.exec(soak.url, "INSERT INTO auction_book SELECT id, 1, 1 FROM realms WHERE name = 'kimchi'");
            // One sleep a transaction, at its commit, wherever a character is written.
            Pg.exec(soak.url, "CREATE FUNCTION slow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN"
                    + " IF coalesce(current_setting('kill.slept', true), '') = '' THEN"
                    + " PERFORM set_config('kill.slept', '1', true); PERFORM pg_sleep(1.5); END IF; RETURN NEW; END $$");
            StringBuilder worlds = new StringBuilder();
            for (int n = 1; n <= 3; n++) {
                KilledWorld.Kind kind = n == 1 ? KilledWorld.URANIUM : KilledWorld.CABBAGE;
                int port = freePort();
                KilledWorld w = KilledWorld.on(soak.url, n, dir.resolve("world-" + n), kind).through(soak.proxy.port()).heap(heap)
                        .overriding("server_port=" + port + ", audit_movements=true, want_pcap_logging=false").logsIn(dir.resolve("world-" + n).resolve("logs"));
                Station s = new Station(n, w, n == 1 ? 640 : 430);
                soak.stations.add(s);
                w.boot();
                s.up = true;
                worlds.append(worlds.isEmpty() ? "" : ",").append(n).append('=').append(n == 1 ? Fixtures.RADIUM : Fixtures.KIMCHI).append(':')
                        .append(kind.conf()).append(':').append(port);
            }
            crowd = new ProcessBuilder(ProcessHandle.current().info().command().orElse("java"), "-Xmx768m", "-cp", crowdClassPath,
                    "fastrsc.load.Crowd", "--db", soak.url, "--data-root", root.toString(), "--worlds", worlds.toString(), "--players",
                    String.valueOf(players), "--seed", String.valueOf(seed)).redirectErrorStream(true).redirectOutput(dir.resolve("crowd.log").toFile())
                    .start();
            CountDownLatch firstCycles = new CountDownLatch(2);
            Station one = soak.stations.get(0);
            Station two = soak.stations.get(1);
            Station three = soak.stations.get(2);
            List<Thread> drivers = List.of(
                    driver(soak, ACTIVITIES.stream().filter(a -> !a.cabbage()).toList(), one, null, "127.0.1.", new Random(seed + 1), firstCycles),
                    driver(soak, ACTIVITIES.stream().filter(Activity::cabbage).toList(), two, three, "127.0.2.", new Random(seed + 2), firstCycles));
            // Every activity once before the first kill, then a kill each interval, drawn within a quarter of it.
            while (firstCycles.getCount() > 0 && System.nanoTime() < end) {
                firstCycles.await(1, TimeUnit.SECONDS);
            }
            while (true) {
                long wait = TimeUnit.SECONDS.toNanos(killEvery) * (75 + random.nextInt(51)) / 100;
                if (System.nanoTime() + wait > end) {
                    break;
                }
                TimeUnit.NANOSECONDS.sleep(wait);
                Station target = soak.stations.get(random.nextInt(3));
                soak.kills.add(kill(soak, target, Aim.values()[random.nextInt(2)], Fault.values()[random.nextInt(Fault.values().length)], random));
            }
            soak.stopping = true;
            for (Thread d : drivers) {
                d.join(TimeUnit.MINUTES.toMillis(5));
            }
            crowd.getOutputStream().close();
            crowd.waitFor(60, TimeUnit.SECONDS);
            // The ledger once more on every world, the run still going.
            for (Station s : soak.stations) {
                soak.kills.add(audit(s, 0, null, Fault.NONE, false));
            }
        } finally {
            soak.stopping = true;
            if (crowd != null) {
                crowd.destroyForcibly();
            }
            for (Station s : soak.stations) {
                s.w.close();
            }
            soak.proxy.close();
            soak.pg.close();
        }
        report(soak, seed, minutes, killEvery, players, (System.nanoTime() - start) / 1_000_000_000L);
    }

    private static void report(Soak soak, long seed, long minutes, long killEvery, int players, long seconds) throws IOException {
        List<Killed> kills = soak.kills.stream().filter(k -> k.aim() != null).toList();
        StringBuilder r = new StringBuilder("soak, seed " + seed + ": " + seconds + " s of " + minutes + " minutes, worlds 1 (Uranium), 2 and 3 (Cabbage), "
                + players + " crowd players a world, a kill every " + killEvery + " s or so: " + kills.size() + " kills");
        for (int n = 1; n <= 3; n++) {
            int world = n;
            r.append(n == 1 ? " (world " : ", ").append(n).append(' ').append(kills.stream().filter(k -> k.world() == world).count());
        }
        r.append("; ");
        for (Aim aim : Aim.values()) {
            r.append(aim.name().toLowerCase(java.util.Locale.ROOT)).append(' ').append(kills.stream().filter(k -> k.aim() == aim).count()).append(", ");
        }
        for (Fault fault : Fault.values()) {
            r.append(fault.name().toLowerCase(java.util.Locale.ROOT)).append(' ').append(kills.stream().filter(k -> k.fault() == fault).count()).append(", ");
        }
        r.append(kills.stream().filter(Killed::struck).count()).append(" faults struck before the kill)");
        try (Stream<String> lines = Files.lines(soak.dir.resolve("crowd.log"))) {
            List<String> last = lines.filter(l -> l.startsWith("crowd: playing, world")).toList();
            for (String l : last.subList(Math.max(0, last.size() - 3), last.size())) {
                r.append("\n  ").append(l);
            }
        }
        for (Activity a : ACTIVITIES) {
            List<Ran> of = soak.runs.stream().filter(x -> x.activity() == a).toList();
            r.append("\n  ").append(a.name()).append(": ").append(of.size()).append(" runs, ").append(of.stream().filter(Ran::over).count())
                    .append(" to the end, ").append(of.stream().filter(Ran::killed).count()).append(" with a kill of its world, ")
                    .append(of.stream().filter(x -> x.missed() != null).count()).append(" scripts that failed with no kill");
        }
        long duplicates = soak.kills.stream().mapToLong(Killed::duplicates).sum();
        long losses = soak.kills.stream().mapToLong(Killed::losses).sum();
        long unexplained = soak.kills.stream().mapToLong(Killed::unexplained).sum();
        r.append("\n  the ledger after each kill and at the end: ").append(duplicates).append(" duplicates, ").append(losses)
                .append(" losses (what a dead world kept), ").append(unexplained).append(" spans the logged changes do not explain");
        List<Ran> missed = soak.runs.stream().filter(x -> x.missed() != null).toList();
        for (Ran x : missed) {
            r.append("\n  ").append(x.activity().name()).append(": the script failed with no kill: ").append(x.missed());
        }
        List<Ran> wrong = soak.runs.stream().filter(x -> !x.wrong().isEmpty()).toList();
        for (Ran x : wrong) {
            r.append("\n  ").append(x.activity().name()).append(x.killed() ? ", its world killed" : "").append(':');
            x.wrong().forEach((id, v) -> r.append(" item ").append(id).append(' ').append(v[0]).append(" -> ").append(v[1])
                    .append(v.length < 3 ? "" : v[2] == Long.MIN_VALUE ? " (its prices not in the audit log)" : " (expected " + v[2] + ")"));
        }
        for (Killed k : soak.kills) {
            if (k.duplicates() > 0 || k.unexplained() > 0) {
                r.append("\n  the ledger of world ").append(k.world()).append(k.aim() == null ? " at the end" : " after a kill").append(":\n")
                        .append(k.found());
            }
        }
        System.out.println(r);
        Files.writeString(soak.dir.resolve("report.txt"), r);
        assertTrue(wrong.isEmpty() && duplicates == 0 && unexplained == 0, r.toString());
        assertTrue(!kills.isEmpty(), "no world was killed: " + r);
        for (Activity a : ACTIVITIES) {
            assertTrue(soak.runs.stream().anyMatch(x -> x.activity() == a && x.over()), a.name() + "'s script never ran to its end: " + r);
        }
        // A script can fail of its own (a restock, a missed click, a fault it met): a run that did is still counted, but
        // most must run.
        assertTrue(missed.size() * 4 <= soak.runs.size(), r.toString());
    }

    /** A thread that runs the activities over and over, in an order drawn each time, until the soak stops. */
    private static Thread driver(Soak soak, List<Activity> activities, Station one, Station two, String addresses, Random random,
            CountDownLatch firstCycle) {
        return Thread.ofPlatform().daemon().name("soak " + (two == null ? "Uranium" : "Cabbage")).start(() -> {
            try {
                for (boolean first = true; !soak.stopping; first = false) {
                    List<Activity> order = new ArrayList<>(activities);
                    Collections.shuffle(order, random);
                    for (Activity a : order) {
                        if (soak.stopping) {
                            break;
                        }
                        Ran ran = run(soak, a, one, two, addresses);
                        if (ran != null) {
                            soak.runs.add(ran);
                        }
                    }
                    if (first) {
                        firstCycle.countDown();
                    }
                }
            } catch (Throwable t) {
                soak.runs.add(new Ran(activities.getFirst(), false, false, "the driver broke off: " + t, Map.of()));
                firstCycle.countDown();
            }
        });
    }

    /**
     * One run of {@code a}: its players written with its items once they are offline, logged in, its script, every one of
     * them logged out, and once they are offline again, each item id counted. Null if its players were still in a world
     * after a minute and a half: what is stored for them is not final.
     */
    private static Ran run(Soak soak, Activity a, Station one, Station two, String addresses) throws Exception {
        List<String> cast = Stream.concat(a.first().stream(), a.second().stream()).toList();
        Station second = a.second().isEmpty() ? null : two;
        // Counted before the wait: a kill between the wait and the run's first step is the run's.
        int deaths = one.deaths.get() + (second == null ? 0 : second.deaths.get());
        one.awaitUp();
        if (second != null) {
            second.awaitUp();
        }
        if (!offline(soak, cast)) {
            return new Ran(a, false, false, "its players were still in a world before the run", Map.of());
        }
        retry(() -> {
            for (String n : cast) {
                Pg.exec(soak.url, "UPDATE characters SET inv_item = '{}', inv_amount = '{}', inv_noted = '{}', inv_worn = '{}' WHERE id = " + character(n));
                Pg.exec(soak.url, "UPDATE character_banks SET item = '{}', amount = '{}', noted = '{}', worn = CASE WHEN worn IS NULL THEN NULL"
                        + " ELSE '{}'::boolean[] END WHERE character_id = " + character(n));
            }
            a.setup().write(one.w);
        });
        long fromMs = System.currentTimeMillis();
        Map<Integer, Long> before = retried(() -> totals(soak, a, one.w));
        Run r = new Run(one, second, addresses);
        String missed = null;
        boolean over = false;
        try {
            for (String n : a.first()) {
                r.logIn(one, n);
            }
            for (String n : a.second()) {
                r.logIn(second, n);
            }
            a.script().run(r);
            over = true;
        } catch (Throwable t) {
            missed = String.valueOf(t).lines().findFirst().orElse("");
        }
        for (Map.Entry<String, Client> e : r.clients.entrySet()) {
            Station s = r.at.get(e.getKey());
            try {
                if (!e.getValue().ended()) {
                    s.w.logOut(e.getValue(), e.getKey());
                }
            } catch (Throwable t) {
                if (missed == null) {
                    missed = "logging " + e.getKey() + " out: " + String.valueOf(t).lines().findFirst().orElse("");
                }
                e.getValue().close();
            }
        }
        boolean killed = one.deaths.get() + (second == null ? 0 : second.deaths.get()) != deaths;
        one.awaitUp();
        if (second != null) {
            second.awaitUp();
        }
        if (!offline(soak, cast)) {
            return new Ran(a, over, killed, killed ? null : "its players were still in a world after the run", Map.of());
        }
        Map<Integer, Long> after = retried(() -> totals(soak, a, one.w));
        Map<Integer, long[]> wrong = new LinkedHashMap<>();
        Map<Integer, Long> change = a.expect() == null ? Map.of() : retried(() -> a.expect().change(one.w, List.of(one.w.audit()), fromMs));
        if (change == null) {
            wrong.put(COINS, new long[] {before.getOrDefault(COINS, 0L), after.getOrDefault(COINS, 0L), Long.MIN_VALUE});
            change = Map.of();
        }
        for (int id : before.keySet()) {
            long was = before.get(id);
            long is = after.get(id);
            if (change.containsKey(id)) {
                if (is != was + change.get(id)) {
                    wrong.put(id, new long[] {was, is, was + change.get(id)});
                }
                continue;
            }
            Rule rule = a.items().getOrDefault(id, Rule.SAME);
            if (rule == Rule.SAME && is != was || rule == Rule.NO_MORE && is > was) {
                wrong.put(id, new long[] {was, is});
            }
        }
        return new Ran(a, over, killed, killed ? null : missed, wrong);
    }

    /** Whether every one of {@code cast} is out of every world within a minute and a half. */
    private static boolean offline(Soak soak, List<String> cast) throws Exception {
        String names = String.join(", ", cast.stream().map(n -> "'" + n + "'").toList());
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(90);
        while (System.nanoTime() < deadline) {
            try {
                if (Pg.one(soak.url, "SELECT count(*) FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE s.world IS NOT NULL"
                        + " AND lower(a.username) IN (" + names + ")") == 0) {
                    return true;
                }
            } catch (IllegalStateException e) {
                // the database restarting
            }
            Thread.sleep(500);
        }
        return false;
    }

    /** The activity's items over its players and, for the auction house's, the house's listings and claims. */
    private static Map<Integer, Long> totals(Soak soak, Activity a, KilledWorld w) {
        Map<Integer, Long> t = new LinkedHashMap<>();
        Map<Integer, Rule> items = new java.util.TreeMap<>(a.items());
        if (a.expect() != null) {
            items.putIfAbsent(COINS, Rule.SAME);
        }
        for (int id : items.keySet()) {
            long n = 0;
            for (String name : Stream.concat(a.first().stream(), a.second().stream()).toList()) {
                if (id == CRACKER_OR_HAT) {
                    n += w.stored(name, CHRISTMAS_CRACKER);
                    for (int hat : PARTY_HATS) {
                        n += w.stored(name, hat);
                    }
                } else {
                    n += w.stored(name, id);
                }
            }
            if (a.house()) {
                n += Pg.one(soak.url, "SELECT (SELECT coalesce(sum(amount_left), 0) FROM auctions WHERE item_id = " + id + " AND NOT sold_out)"
                        + " + (SELECT coalesce(sum(amount), 0) FROM auction_claims WHERE item_id = " + id + " AND NOT claimed)");
            }
            t.put(id, n);
        }
        return t;
    }

    private interface Call<T> {
        T call() throws Exception;
    }

    private interface Act {
        void run() throws Exception;
    }

    /** {@code act}, tried again for up to a minute while the database cannot be reached: a restart the soak makes. */
    private static void retry(Act act) throws Exception {
        retried(() -> {
            act.run();
            return null;
        });
    }

    /** As {@link #retry}, for a call with a result. */
    private static <T> T retried(Call<T> call) throws Exception {
        long deadline = System.nanoTime() + TimeUnit.MINUTES.toNanos(1);
        while (true) {
            try {
                return call.call();
            } catch (IllegalStateException e) {
                if (System.nanoTime() > deadline) {
                    throw e;
                }
                Thread.sleep(500);
            }
        }
    }

    /**
     * {@code target} killed after {@code fault}, at a moment drawn over 8 s or within two ticks of its next commit point,
     * booted again 1 to 5 s later in place of the dead instance, and its ledger audited.
     */
    private static Killed kill(Soak soak, Station target, Aim aim, Fault fault, Random random) throws Exception {
        AtomicBoolean struck = new AtomicBoolean();
        long cutFor = 300 + random.nextLong(2_700);
        long jitter = random.nextBoolean() ? random.nextLong(50) : random.nextLong(2 * target.tickMs);
        long uniform = random.nextLong(8_000);
        long downFor = 1_000 + random.nextLong(4_000);
        try (CommitPoints commits = new CommitPoints(List.of(target.w.audit()), true)) {
            Thread faulty = fault == Fault.NONE ? null : fault(soak, fault, cutFor, struck, target);
            if (aim == Aim.UNIFORM) {
                Thread.sleep(uniform);
            } else {
                long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
                while (commits.count() == 0 && System.nanoTime() < deadline) {
                    Thread.sleep(1);
                }
                Thread.sleep(jitter);
            }
            target.up = false;
            target.deaths.incrementAndGet();
            target.w.kill();
            if (faulty != null) {
                faulty.join();
            }
        }
        soak.proxy.heal();
        retry(() -> Pg.exec(soak.url, "DROP TRIGGER IF EXISTS slow ON characters"));
        Thread.sleep(downFor);
        retry(target.w::boot);
        target.up = true;
        return audit(target, target.number, aim, fault, struck.get());
    }

    /** A thread that makes {@code fault} on the database's side now, unless {@code target} is killed first. */
    private static Thread fault(Soak soak, Fault fault, long cutFor, AtomicBoolean struck, Station target) {
        return Thread.ofPlatform().daemon().name("soak fault").start(() -> {
            try {
                switch (fault) {
                    case CUT -> {
                        soak.proxy.partition();
                        struck.set(true);
                        Thread.sleep(cutFor);
                        soak.proxy.heal();
                    }
                    case LOST_ANSWER -> {
                        // The next transaction that writes a character sleeps at its commit; the worlds' link is cut while
                        // it does, so the commit lands and its world is told the database is out of reach.
                        Pg.exec(soak.url, "CREATE CONSTRAINT TRIGGER slow AFTER UPDATE ON characters DEFERRABLE INITIALLY DEFERRED"
                                + " FOR EACH ROW EXECUTE FUNCTION slow()");
                        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30);
                        while (Pg.one(soak.url, SLEEPING) == 0 && target.up && System.nanoTime() < deadline) {
                            Thread.sleep(2);
                        }
                        if (Pg.one(soak.url, SLEEPING) > 0) {
                            soak.proxy.partition();
                            struck.set(true);
                        }
                        // Taken once every transaction at its commit has committed: each holds the table until then.
                        Pg.exec(soak.url, "DROP TRIGGER IF EXISTS slow ON characters");
                        soak.proxy.heal();
                    }
                    case RESTART -> {
                        struck.set(true);
                        soak.pg.restart();
                    }
                    case CRASH -> {
                        struck.set(true);
                        soak.pg.crash();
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

    private static final Pattern DUPLICATES = Pattern.compile("duplicates \\(stored for the taker, not for the giver\\): (\\d+)");
    private static final Pattern LOSSES = Pattern.compile("losses, or what the world kept when it died \\(stored for the giver, not for the taker\\): (\\d+)");
    private static final Pattern UNEXPLAINED = Pattern.compile("(\\d+) characters, (\\d+) spans that the logged changes do not explain");

    /**
     * The ledger of {@code s} from its audit log: {@code conserve} for each item id the activities use, and {@code check
     * all}. What either finds wrong is kept, in the tool's words.
     */
    private static Killed audit(Station s, int world, Aim aim, Fault fault, boolean struck) throws IOException {
        java.util.TreeSet<Integer> ids = new java.util.TreeSet<>();
        for (Activity a : ACTIVITIES) {
            for (int id : a.items().keySet()) {
                if (id == CRACKER_OR_HAT) {
                    ids.add(CHRISTMAS_CRACKER);
                    for (int hat : PARTY_HATS) {
                        ids.add(hat);
                    }
                } else {
                    ids.add(id);
                }
            }
        }
        long duplicates = 0;
        long losses = 0;
        StringBuilder found = new StringBuilder();
        for (int id : ids) {
            String out = tool(s, "conserve", String.valueOf(id));
            Matcher d = DUPLICATES.matcher(out);
            Matcher l = LOSSES.matcher(out);
            long dups = d.find() ? Long.parseLong(d.group(1)) : -1;
            losses += l.find() ? Long.parseLong(l.group(1)) : 0;
            if (dups != 0) {
                duplicates += Math.abs(dups);
                found.append(out);
            }
        }
        String check = tool(s, "check", "all");
        Matcher u = UNEXPLAINED.matcher(check);
        long unexplained = u.find() ? Long.parseLong(u.group(2)) : -1;
        if (unexplained != 0) {
            found.append(check);
        }
        return new Killed(world == 0 ? s.number : world, aim, fault, struck, duplicates, losses, Math.abs(unexplained), found.toString());
    }

    private static String tool(Station s, String... command) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        String[] args = new String[2 + command.length];
        args[0] = s.w.audit().toString();
        args[1] = s.auditName();
        System.arraycopy(command, 0, args, 2, command.length);
        try (PrintStream out = new PrintStream(b, true, StandardCharsets.UTF_8)) {
            fastrsc.server.audit.AuditTool.run(args, out);
        }
        return b.toString(StandardCharsets.UTF_8);
    }

    private static int freePort() throws IOException {
        try (ServerSocket s = new ServerSocket(0)) {
            return s.getLocalPort();
        }
    }
}

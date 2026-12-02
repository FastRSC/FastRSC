package fastrsc.backbone.store;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.Fixtures;
import fastrsc.backbone.Pg;
import fastrsc.backbone.TcpProxy;
import fastrsc.backbone.WorldNode;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.testing.AuctionLedger;
import fastrsc.server.market.AuctionStore;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.Handover;
import fastrsc.server.persist.Unreachable;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

/**
 * The realm's auction house in the database, shared by its worlds (docs/auction-house.md §2): each operation one
 * transaction of its rows and its character, decided on the rows as locked, and a lost answer told from the operation's
 * mark. Each test holds the conservation invariant ({@link AuctionLedger}). One transaction per operation:
 * a deliberate deviation (design §2, D-auction-operations).
 * Two worlds sharing the house, a purchase decided again on rows another world changed:
 * a deliberate deviation (design §2, D-auction-shared).
 */
class AuctionStoreTest {

    private static final int COINS = 10;
    private static final int PICKAXE = 156;

    private String url;
    private Deployment deployment;
    private WorldNode one;
    private WorldNode two;
    private PgCharacterStore a;
    private PgCharacterStore b;
    private long keys;

    @BeforeEach
    void up() {
        url = Pg.fresh();
        deployment = Fixtures.pg(url, "auction test", Endpoint.Mode.STEPPED);
        one = deployment.register(1, "One", Fixtures.CABBAGE, false);
        two = deployment.register(2, "Two", Fixtures.CABBAGE, false);
        a = new PgCharacterStore(one, Fixtures.defaults(), 4);
        b = new PgCharacterStore(two, Fixtures.defaults(), 4);
    }

    @AfterEach
    void down() {
        a.close();
        b.close();
        one.close();
        two.close();
        deployment.close();
    }

    private static CharacterRow held(PgCharacterStore s, String name) {
        return s.claim(s.create(Fixtures.registration(name, "pw")).join()).join().orElseThrow();
    }

    /** {@code r} with this inventory and an empty bank. */
    private static CharacterRow with(CharacterRow r, int... idAmounts) {
        List<CharacterRow.Slot> inv = new ArrayList<>();
        for (int i = 0; i < idAmounts.length; i += 2) {
            inv.add(new CharacterRow.Slot(inv.size(), idAmounts[i], idAmounts[i + 1], false, false));
        }
        return withSlots(r, inv, List.of());
    }

    private static CharacterRow withSlots(CharacterRow r, List<CharacterRow.Slot> inv, List<CharacterRow.Slot> bank) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), inv, r.equipment(), bank, r.cache(),
                r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(),
                r.expCaps(), r.accountVersion(), r.accountBanned());
    }

    /** The operation's rows: its player's first, then the players its saves go with, none carrying a hand-over. */
    private static List<CharacterStore.ToSave> rows(CharacterRow... rows) {
        List<CharacterStore.ToSave> out = new ArrayList<>();
        for (CharacterRow r : rows) {
            out.add(new CharacterStore.ToSave(r, false, false, 0, List.of(), 0));
        }
        return out;
    }

    private AuctionStore.Sell sell(CharacterRow seller, int item, int amount, int price) {
        return new AuctionStore.Sell(++keys, item, amount, price, (int) seller.id(), seller.username(), 1_794_618_000L);
    }

    private AuctionStore.Buy buy(CharacterRow buyer, int auction, int amount, int each) {
        return new AuctionStore.Buy(++keys, auction, (int) buyer.id(), buyer.username(), amount, amount * each, 1_794_618_100L, "Bronze Pickaxe");
    }

    private static Throwable failure(CompletableFuture<?> f) {
        Throwable e = assertThrows(CompletionException.class, f::join);
        return e.getCause();
    }

    /**
     * Two worlds' buyers ask for the last of a listing at once, round after round: one sale each round, the other refused
     * as gone and written nothing, each pickaxe and coin stored once.
     */
    @Test
    void two_worlds_buying_the_last_of_a_listing_make_one_sale() {
        int rounds = 20;
        CharacterRow seller = with(held(a, "Seller"), PICKAXE, rounds);
        a.save(seller).join();
        CharacterRow left = with(held(a, "Lefty"), COINS, 10_000);
        CharacterRow right = with(held(b, "Righty"), COINS, 10_000);
        a.save(left).join();
        b.save(right).join();
        Map<Integer, Long> before = AuctionLedger.stored(url);
        int[] coins = {10_000, 10_000};
        int[] picks = {0, 0};
        int sold = 0;
        for (int round = 1; round <= rounds; round++) {
            seller = with(seller, PICKAXE, rounds - round);
            AuctionStore.Answer listed = a.auction(sell(seller, PICKAXE, 1, 100), rows(seller)).answer().join();
            int id = listed.auctions().getFirst().id();
            CompletableFuture<AuctionStore.Answer> fl = a.auction(buy(left, id, 1, 100), rows(with(left, COINS, coins[0] - 100, PICKAXE, picks[0] + 1))).answer();
            CompletableFuture<AuctionStore.Answer> fr = b.auction(buy(right, id, 1, 100), rows(with(right, COINS, coins[1] - 100, PICKAXE, picks[1] + 1))).answer();
            CompletableFuture.allOf(fl.exceptionally(t -> null), fr.exceptionally(t -> null)).join();
            assertTrue(fl.isCompletedExceptionally() != fr.isCompletedExceptionally(), "round " + round + ": one sale");
            CompletableFuture<AuctionStore.Answer> lost = fl.isCompletedExceptionally() ? fl : fr;
            AuctionStore.Refused refused = assertInstanceOf(AuctionStore.Refused.class, failure(lost));
            assertEquals(AuctionStore.Refused.Why.GONE, refused.why());
            assertTrue(refused.rows().auctions().getFirst().soldOut(), "the refusal carries the row as locked");
            int won = fl.isCompletedExceptionally() ? 1 : 0;
            coins[won] -= 100;
            picks[won]++;
            sold++;
            AuctionLedger.same(before, AuctionLedger.stored(url), "round " + round);
        }
        assertEquals(rounds, sold);
        assertEquals(rounds * 100L, Pg.one(url, "SELECT sum(amount) FROM auction_claims WHERE explanation LIKE 'Sold %'"),
                "the seller's coins: one claim a sale");
    }

    /** A cancel decided on a listing another world has since sold some of is refused, and decided again returns what is left. */
    @Test
    void a_cancel_after_another_worlds_purchase_is_refused_as_changed() {
        CharacterRow seller = with(held(a, "Seller"));
        CharacterRow buyer = with(held(b, "Buyer"), COINS, 1_000);
        a.save(with(seller, PICKAXE, 5)).join();
        b.save(buyer).join();
        Map<Integer, Long> before = AuctionLedger.stored(url);
        int id = a.auction(sell(seller, PICKAXE, 5, 500), rows(seller)).answer().join().auctions().getFirst().id();
        b.auction(buy(buyer, id, 2, 100), rows(with(buyer, COINS, 800, PICKAXE, 2))).answer().join();
        AuctionStore.Refused r = assertInstanceOf(AuctionStore.Refused.class,
                failure(a.auction(new AuctionStore.Cancel(++keys, id, 5), rows(with(seller, PICKAXE, 5))).answer()));
        assertEquals(AuctionStore.Refused.Why.CHANGED, r.why());
        assertEquals(3, r.rows().auctions().getFirst().amountLeft());
        AuctionLedger.same(before, AuctionLedger.stored(url), "the refused cancel wrote nothing");
        AuctionStore.Answer cancelled = a.auction(new AuctionStore.Cancel(++keys, id, 3), rows(with(seller, PICKAXE, 3))).answer().join();
        assertTrue(cancelled.auctions().getFirst().cancelled());
        AuctionLedger.same(before, AuctionLedger.stored(url), "the cancel");
        assertEquals(3, Pg.one(url, "SELECT version FROM auctions WHERE id = " + id), "listed, bought, cancelled");
    }

    /** Refusals write nothing: the buyer's own listing, one gone, another player's claims; the character's row untouched. */
    @Test
    void a_refused_operation_writes_nothing() {
        CharacterRow seller = with(held(a, "Seller"), COINS, 50);
        CharacterRow other = with(held(b, "Other"), COINS, 50);
        a.save(with(seller, PICKAXE, 1, COINS, 50)).join();
        b.save(other).join();
        int id = a.auction(sell(seller, PICKAXE, 1, 10), rows(with(seller, COINS, 50))).answer().join().auctions().getFirst().id();
        Map<Integer, Long> before = AuctionLedger.stored(url);
        long written = Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + seller.id());
        assertEquals(AuctionStore.Refused.Why.OWN, ((AuctionStore.Refused) failure(a.auction(buy(seller, id, 1, 10), rows(with(seller, COINS, 40, PICKAXE, 1))).answer())).why());
        assertEquals(AuctionStore.Refused.Why.GONE, ((AuctionStore.Refused) failure(a.auction(buy(seller, id + 7, 1, 10), rows(with(seller, COINS, 40, PICKAXE, 1))).answer())).why());
        assertEquals(AuctionStore.Refused.Why.CHANGED, ((AuctionStore.Refused) failure(b.auction(buy(other, id, 2, 10), rows(with(other, COINS, 30, PICKAXE, 2))).answer())).why(), "more than is left");
        assertEquals(AuctionStore.Refused.Why.CHANGED, ((AuctionStore.Refused) failure(b.auction(buy(other, id, 1, 9), rows(with(other, COINS, 41, PICKAXE, 1))).answer())).why(), "at another price");
        b.auction(buy(other, id, 1, 10), rows(with(other, COINS, 40, PICKAXE, 1))).answer().join();
        int claim = (int) Pg.one(url, "SELECT id FROM auction_claims");
        assertEquals(AuctionStore.Refused.Why.CHANGED, ((AuctionStore.Refused) failure(b.auction(new AuctionStore.Collect(++keys,
                (int) other.id(), List.of(claim), 5), rows(with(other, COINS, 50, PICKAXE, 1))).answer())).why(), "the seller's claim");
        assertEquals(written, Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + seller.id()), "never written");
        a.auction(new AuctionStore.Collect(++keys, (int) seller.id(), List.of(claim), 5), rows(with(seller, COINS, 60))).answer().join();
        assertEquals(AuctionStore.Refused.Why.CHANGED, ((AuctionStore.Refused) failure(a.auction(new AuctionStore.Collect(++keys,
                (int) seller.id(), List.of(claim), 6), rows(with(seller, COINS, 70))).answer())).why(), "collected already");
        AuctionLedger.same(before, AuctionLedger.stored(url), "after the refusals, the sale and the collection");
    }

    /** One past the largest id the realm ever gave, across its worlds, and past rows the book never counted. */
    @Test
    void the_book_numbers_listings_and_claims_across_worlds() {
        CharacterRow s1 = with(held(a, "Sone"));
        CharacterRow s2 = with(held(b, "Stwo"));
        Pg.exec(url, "INSERT INTO auctions (realm, id, item_id, amount, amount_left, price, seller, seller_name, buyers, sold_out,"
                + " cancelled, time_ws) SELECT id, 40, 1, 1, 0, 1, 1, 'x', '', true, false, 1 FROM realms WHERE name = 'cabbage'");
        List<Integer> ids = new ArrayList<>();
        for (int i = 0; i < 3; i++) {
            ids.add(a.auction(sell(s1, PICKAXE, 1, 1), rows(s1)).answer().join().auctions().getFirst().id());
            ids.add(b.auction(sell(s2, PICKAXE, 1, 1), rows(s2)).answer().join().auctions().getFirst().id());
        }
        assertEquals(List.of(41, 42, 43, 44, 45, 46), ids);
        int cancelled = b.auction(new AuctionStore.Remove(++keys, 42, "Removed by mod", 7), List.of()).answer().join().claims().getFirst().id();
        assertEquals(1, cancelled);
        assertEquals(List.of(), a.loadAuctions().join().auctions().stream().filter(x -> x.id() == 42 && !x.soldOut()).toList());
    }

    /**
     * The rows each operation wrote go to every world of the realm, the writer's own among them; a sale's lines for its
     * seller to the others.
     */
    @Test
    void the_rows_go_on_the_bus_with_the_transaction() {
        CharacterRow seller = with(held(a, "Seller"));
        CharacterRow buyer = with(held(b, "Buyer"), COINS, 10);
        int id = a.auction(sell(seller, PICKAXE, 1, 10), rows(seller)).answer().join().auctions().getFirst().id();
        b.auction(buy(buyer, id, 1, 10), rows(with(buyer, PICKAXE, 1))).answer().join();
        assertEquals(2, Pg.one(url, "SELECT count(*) FROM bus_messages WHERE kind = " + fastrsc.backbone.social.Wire.AUCTION
                + " AND to_world = -1"), "the listing's rows and the sale's");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM bus_messages WHERE kind = " + fastrsc.backbone.social.Wire.AUCTION
                + " AND to_world = 0 AND from_world = 2"), "the sale's lines");
    }

    /**
     * The database out of reach before the operation commits: it fails as unreachable, and is told not landed once the
     * database answers; nothing was written, and the character's next save goes through.
     */
    @Test
    void an_outage_before_the_commit_is_told_not_landed() throws Exception {
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED)) {
            WorldNode three = far.register(3, "Three", Fixtures.CABBAGE, false);
            try (PgCharacterStore cut = new PgCharacterStore(three, Fixtures.defaults(), 2)) {
                CharacterRow seller = with(held(cut, "Seller"), PICKAXE, 1);
                cut.save(seller).join();
                Map<Integer, Long> before = AuctionLedger.stored(url);
                Pg.exec(url, "CREATE FUNCTION slow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(1.5); RETURN NEW; END $$");
                Pg.exec(url, "CREATE TRIGGER slow BEFORE INSERT ON auction_marks FOR EACH ROW EXECUTE FUNCTION slow()");
                AuctionStore.Sell op = sell(seller, PICKAXE, 1, 10);
                CompletableFuture<AuctionStore.Answer> f = cut.auction(op, rows(with(seller))).answer();
                untilSleeping(1);
                proxy.partition();
                assertTrue(Unreachable.is(failure(f)), "unreachable");
                untilSleeping(0);
                Pg.exec(url, "DROP TRIGGER slow ON auction_marks");
                assertTrue(Unreachable.is(failure(cut.auctionLanded(seller.id(), op.key()))), "unknown while out of reach");
                proxy.heal();
                assertFalse(cut.auctionLanded(seller.id(), op.key()).get(30, TimeUnit.SECONDS));
                AuctionLedger.same(before, AuctionLedger.stored(url), "nothing written");
                assertEquals(0, Pg.one(url, "SELECT count(*) FROM auctions"));
                cut.save(with(seller, PICKAXE, 1, COINS, 3)).get(30, TimeUnit.SECONDS);
            } finally {
                three.close();
            }
        }
    }

    /**
     * The answer lost after the commit: unknown, again and again while the database stays out of reach, then told landed
     * from the operation's mark; the database holds the operation's after, each item once.
     */
    @Test
    void a_run_of_lost_answers_after_the_commit_is_told_landed() throws Exception {
        String database = url.substring(url.lastIndexOf('/') + 1);
        try (TcpProxy proxy = new TcpProxy(Pg.server().getPort());
                Deployment far = Fixtures.pg(Pg.url(proxy.port(), database), "far", Endpoint.Mode.STEPPED)) {
            WorldNode three = far.register(3, "Three", Fixtures.CABBAGE, false);
            try (PgCharacterStore cut = new PgCharacterStore(three, Fixtures.defaults(), 2)) {
                CharacterRow seller = with(held(cut, "Seller"), PICKAXE, 1);
                cut.save(seller).join();
                Map<Integer, Long> before = AuctionLedger.stored(url);
                Pg.exec(url, "CREATE FUNCTION slow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(1.5); RETURN NULL; END $$");
                Pg.exec(url, "CREATE CONSTRAINT TRIGGER slow AFTER INSERT ON auction_marks DEFERRABLE INITIALLY DEFERRED FOR EACH ROW"
                        + " EXECUTE FUNCTION slow()");
                AuctionStore.Sell op = sell(seller, PICKAXE, 1, 10);
                CompletableFuture<AuctionStore.Answer> f = cut.auction(op, rows(with(seller))).answer();
                untilSleeping(1);
                proxy.partition();
                assertTrue(Unreachable.is(failure(f)), "unreachable");
                untilSleeping(0);
                Pg.exec(url, "DROP TRIGGER slow ON auction_marks");
                assertEquals(1, Pg.one(url, "SELECT count(*) FROM auctions"), "it landed");
                for (int i = 0; i < 3; i++) {
                    assertTrue(Unreachable.is(failure(cut.auctionLanded(seller.id(), op.key()))), "unknown while out of reach, " + i);
                }
                proxy.heal();
                assertTrue(cut.auctionLanded(seller.id(), op.key()).get(30, TimeUnit.SECONDS));
                assertFalse(cut.auctionLanded(seller.id(), op.key() + 1).get(30, TimeUnit.SECONDS), "another key is not this one");
                AuctionLedger.same(before, AuctionLedger.stored(url), "the listing holds the pickaxe the seller no longer does");
                cut.save(with(seller, COINS, 3)).get(30, TimeUnit.SECONDS);
                assertEquals(0, Pg.one(url, "SELECT count(*) FROM characters c, unnest(c.inv_item) i WHERE i = " + PICKAXE));
            } finally {
                three.close();
            }
        }
    }

    /**
     * An operation writes the players its saves go with in its transaction, on their lanes, with the hand-overs they
     * carry: refused, none of them is written; landed, all are, each hand-over once.
     */
    @Test
    void an_operation_writes_the_players_its_saves_go_with_in_its_one_transaction() {
        CharacterRow seller = with(held(a, "Seller"), PICKAXE, 2);
        CharacterRow giver = with(held(a, "Giver"), PICKAXE, 1);
        a.save(seller).join();
        a.save(giver).join();
        Map<Integer, Long> before = AuctionLedger.stored(url);
        // The giver handed the seller a pickaxe in the tick: both rows as they stand after it, the hand-over on the taker's.
        Handover h = new Handover(1, 77, giver.id(), seller.id(), PICKAXE, false, 1, "trade", 1_794_618_000_000L);
        List<CharacterStore.ToSave> refused = List.of(new CharacterStore.ToSave(with(seller, PICKAXE, 3), false, false, 0, List.of(h), 0),
                new CharacterStore.ToSave(with(giver), false, false, 0, List.of(), 0));
        long sellerWritten = Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + seller.id());
        long giverWritten = Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + giver.id());
        assertInstanceOf(AuctionStore.Refused.class, failure(a.auction(buy(seller, 999, 1, 1), refused).answer()));
        assertEquals(sellerWritten, Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + seller.id()), "the player unwritten");
        assertEquals(giverWritten, Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + giver.id()), "its partner unwritten");
        assertEquals(0, Pg.one(url, "SELECT count(*) FROM handovers"), "the hand-over unwritten");
        AuctionLedger.same(before, AuctionLedger.stored(url), "the refusal");
        List<CharacterStore.ToSave> listed = List.of(new CharacterStore.ToSave(with(seller), false, false, 0, List.of(h), 0),
                new CharacterStore.ToSave(with(giver), false, false, 0, List.of(), 0));
        a.auction(sell(seller, PICKAXE, 3, 30), listed).answer().join();
        long xid = Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + seller.id());
        assertEquals(xid, Pg.one(url, "SELECT xmin::text::bigint FROM characters WHERE id = " + giver.id()), "one transaction");
        assertEquals(xid, Pg.one(url, "SELECT xmin::text::bigint FROM auctions"), "with the listing");
        assertEquals(1, Pg.one(url, "SELECT count(*) FROM handovers WHERE pairing = 77 AND taker = " + seller.id()), "the hand-over, once");
        AuctionLedger.same(before, AuctionLedger.stored(url), "the giver's pickaxe and the seller's two, listed");
    }

    /**
     * Whether an operation landed is this instance's mark of its key, read under the character's row lock: a commit still
     * finishing is waited for, and a mark an earlier boot of the world left with the same key is not this one.
     */
    @Test
    void whether_an_operation_landed_is_read_under_the_characters_lock_from_this_instances_mark() throws Exception {
        CharacterRow seller = held(a, "Seller");
        long earlier = one.instance() - 1;
        Pg.exec(url, "INSERT INTO auction_marks (character_id, instance, op_key) VALUES (" + seller.id() + ", " + earlier + ", 5)");
        assertFalse(a.auctionLanded(seller.id(), 5).get(30, TimeUnit.SECONDS), "an earlier instance's key 5");
        java.util.Properties user = new java.util.Properties();
        user.setProperty("user", "postgres");
        try (java.sql.Connection c = new org.postgresql.Driver().connect(url, user)) {
            c.setAutoCommit(false);
            try (java.sql.Statement st = c.createStatement()) {
                st.execute("SELECT 1 FROM characters WHERE id = " + seller.id() + " FOR UPDATE");
                st.execute("UPDATE auction_marks SET instance = " + one.instance() + ", op_key = 6 WHERE character_id = " + seller.id());
            }
            CompletableFuture<Boolean> landed = a.auctionLanded(seller.id(), 6);
            Thread.sleep(500);
            assertFalse(landed.isDone(), "waits for the commit holding the character");
            c.commit();
            assertTrue(landed.get(30, TimeUnit.SECONDS), "the commit's mark");
        }
    }

    /**
     * A listing removed after some of it sold leaves a claim of what is left, as a moderator's delete does; upstream's
     * expiry claims the amount first listed, a deliberate deviation (design §2, U168).
     */
    @Test
    void a_removed_listings_claim_is_what_is_left_of_it() {
        CharacterRow seller = with(held(a, "Seller"), PICKAXE, 5);
        CharacterRow buyer = with(held(b, "Buyer"), COINS, 100);
        a.save(seller).join();
        b.save(buyer).join();
        Map<Integer, Long> before = AuctionLedger.stored(url);
        int id = a.auction(sell(seller, PICKAXE, 5, 50), rows(with(seller))).answer().join().auctions().getFirst().id();
        b.auction(buy(buyer, id, 2, 10), rows(with(buyer, COINS, 80, PICKAXE, 2))).answer().join();
        AuctionStore.Answer removed = a.auction(new AuctionStore.Remove(++keys, id, "Expired", 9), List.of()).answer().join();
        assertEquals(3, removed.claims().getFirst().amount(), "the three left, not the five listed");
        AuctionLedger.same(before, AuctionLedger.stored(url), "the removal");
    }

    /** Until {@code n} backends sleep in {@code pg_sleep}. */
    private void untilSleeping(int n) throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(20);
        while (Pg.one(url, "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()") != n) {
            assertTrue(System.nanoTime() < deadline, n + " sleeping");
            Thread.sleep(20);
        }
    }
}

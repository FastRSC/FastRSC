package fastrsc.server.market;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * The auction tables on the game thread ({@link AuctionTables}): upstream's queries answered from the rows a world holds,
 * and rows from its own answers and other worlds' taken only over an older version of their id.
 */
class AuctionTablesTest {

    private static AuctionStore.Auction auction(int id, int left, boolean soldOut, int version) {
        return new AuctionStore.Auction(id, 14, 5, left, left * 20, 1, "seller", "", soldOut, false, 1_794_618_000L, version);
    }

    private static AuctionStore.Claim claim(int id, int player, boolean claimed, int version) {
        return new AuctionStore.Claim(id, player, 10, 100, 5, 0, claimed, "Sold", version);
    }

    @Test
    void the_queries_answer_from_the_rows_in_id_order() {
        AuctionTables t = new AuctionTables(new AuctionStore.Tables(List.of(auction(3, 5, false, 1), auction(1, 2, false, 1),
                auction(2, 0, true, 2)), List.of(claim(2, 1, false, 1), claim(1, 1, false, 1), claim(3, 1, true, 2), claim(4, 2, false, 1))));
        assertEquals(2, t.auctionCount(), "a sold-out row is not counted");
        assertEquals(List.of(1, 3), t.auctionItems().stream().map(Listing::auctionId).toList());
        assertNull(t.auctionItem(2), "a sold-out row is not an auction item");
        assertEquals(List.of(1, 2), t.collectibleItems(1).stream().map(AuctionStore.Claim::id).toList(), "unclaimed, the player's");
    }

    /** Rows arriving in any order, from the world's own answers and the bus, leave the latest of each id. */
    @Test
    void a_row_is_taken_only_over_an_older_version() {
        AuctionTables t = new AuctionTables(new AuctionStore.Tables(List.of(auction(1, 5, false, 1)), List.of(claim(1, 1, false, 1))));
        assertTrue(t.apply(auction(1, 3, false, 3)));
        assertFalse(t.apply(auction(1, 4, false, 2)), "an older row arriving late is not taken");
        assertFalse(t.apply(auction(1, 4, false, 3)), "nor one of the same version");
        assertEquals(3, t.auctionItem(1).amountLeft);
        assertEquals(List.of(auction(5, 1, false, 1)), t.apply(new AuctionStore.Answer(List.of(auction(1, 9, false, 1), auction(5, 1, false, 1)),
                List.of(claim(1, 1, true, 2)))), "the rows taken");
        assertEquals(List.of(), t.collectibleItems(1));
        assertFalse(t.apply(claim(1, 1, false, 1)), "a collected claim stays collected");
    }

    @Test
    void the_hours_left_wrap_as_the_open_packet_writes_them() {
        Listing l = AuctionTables.listing(auction(1, 5, false, 1));
        long now = 1_794_618_000L * 1000 + 430 * 10;
        int hours = l.hoursLeft(now);
        assertEquals(596_523, hours);
        assertEquals(0x2b, hours & 0xFF, "the recordings' byte");
    }
}

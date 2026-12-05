package fastrsc.backbone.engine;

import static fastrsc.backbone.engine.AuctionDeathTest.COINS;
import static fastrsc.backbone.engine.AuctionDeathTest.EXCHANGE;
import static fastrsc.backbone.engine.AuctionDeathTest.PICKAXE;
import static fastrsc.backbone.engine.AuctionDeathTest.lock;
import static fastrsc.backbone.engine.AuctionDeathTest.waiting;
import static fastrsc.backbone.engine.AuctionDeathTest.world;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.backbone.Pg;
import java.nio.file.Path;
import java.sql.Connection;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * An auction house operation's Cabbage world killed ({@code SIGKILL}) while the operation waits for a row the test holds,
 * and just after it commits: the before, then the after, and every coin and pickaxe stored once
 * ({@link KilledWorld#stored(int)}). One transaction per operation: a deliberate deviation (design §2, D-auction-operations).
 * A subclass per operation, so the operations run in test JVMs side by side.
 * Needs {@code -Dfastrsc.dataRoot} and the deployment's jar ({@code :backbone:fatJar}).
 */
abstract class AuctionOperationDeathTest {

    enum Op { SELL, BUY, CANCEL, COLLECT }

    abstract Op op();

    @Test
    void killed_while_it_waits_is_stored_before(@TempDir Path dir) throws Exception {
        killed(dir, false);
    }

    @Test
    void killed_after_its_commit_is_stored_after(@TempDir Path dir) throws Exception {
        killed(dir, true);
    }

    private void killed(Path dir, boolean committed) throws Exception {
        Op op = op();
        String what = op + (committed ? " killed after its commit" : " killed while it waits");
        try (KilledWorld w = world(dir, false).boot()) {
            long coins = w.stored(COINS);
            long picks = w.stored(PICKAXE);
            Client seller = w.logIn("seller");
            Client buyer = w.logIn("buyer");
            w.openAuction(seller);
            w.openAuction(buyer);
            w.pass(EXCHANGE);
            // What comes before the operation killed.
            if (op != Op.SELL) {
                w.auction(seller, 1, PICKAXE, 1, 100);
                w.until(() -> Pg.one(w.url, "SELECT count(*) FROM auctions") == 1, "listed");
                w.pass(EXCHANGE);
            }
            if (op == Op.COLLECT) {
                w.auction(buyer, 0, 1, 1);
                w.until(() -> Pg.one(w.url, "SELECT count(*) FROM auction_claims") == 1, "sold");
                w.pass(EXCHANGE);
            }
            String row = switch (op) {
                case SELL -> "SELECT * FROM auction_book FOR UPDATE";
                case BUY, CANCEL -> "SELECT * FROM auctions WHERE id = 1 FOR UPDATE";
                case COLLECT -> "SELECT * FROM auction_claims WHERE id = 1 FOR UPDATE";
            };
            String after = switch (op) {
                case SELL -> "SELECT count(*) FROM auctions";
                case BUY -> "SELECT count(*) FROM auctions WHERE sold_out AND NOT cancelled";
                case CANCEL -> "SELECT count(*) FROM auctions WHERE cancelled";
                case COLLECT -> "SELECT count(*) FROM auction_claims WHERE claimed";
            };
            Connection held = committed ? null : lock(w.url, row);
            try {
                switch (op) {
                    case SELL -> w.auction(seller, 1, PICKAXE, 1, 100);
                    case BUY -> w.auction(buyer, 0, 1, 1);
                    case CANCEL -> w.auction(seller, 2, 1);
                    case COLLECT -> w.collect(seller);
                }
                if (committed) {
                    w.until(() -> Pg.one(w.url, after) == 1, what + ": committed");
                } else {
                    waiting(w);
                }
                w.kill();
            } finally {
                if (held != null) {
                    held.rollback();
                    held.close();
                }
            }
            assertEquals(committed ? 1 : 0, Pg.one(w.url, after), what + ": the operation's " + (committed ? "after" : "before"));
            assertEquals(coins, w.stored(COINS), what + ": the coins stored once");
            assertEquals(picks, w.stored(PICKAXE), what + ": the pickaxe stored once");
            long holder = switch (op) {
                case SELL, CANCEL -> w.stored("seller", PICKAXE);
                case BUY -> w.stored("buyer", PICKAXE);
                case COLLECT -> w.stored("seller", COINS);
            };
            long expected = switch (op) {
                case SELL -> committed ? 0 : 1;
                case CANCEL, BUY -> committed ? 1 : 0;
                case COLLECT -> committed ? 100 : 0;
            };
            assertEquals(expected, holder, what + ": the character as the operation left it, or as it found it");
            if (op == Op.BUY) {
                // The purchase's hand-over row is in its transaction (D-handover-rows).
                assertEquals(committed ? 1 : 0, Pg.one(w.url, "SELECT count(*) FROM handovers WHERE cause = 'auction'"),
                        what + ": the hand-over's row with the purchase");
            }
        }
    }

    static final class Sell extends AuctionOperationDeathTest {
        @Override
        Op op() {
            return Op.SELL;
        }
    }

    static final class Buy extends AuctionOperationDeathTest {
        @Override
        Op op() {
            return Op.BUY;
        }
    }

    static final class Cancel extends AuctionOperationDeathTest {
        @Override
        Op op() {
            return Op.CANCEL;
        }
    }

    static final class Collect extends AuctionOperationDeathTest {
        @Override
        Op op() {
            return Op.COLLECT;
        }
    }
}

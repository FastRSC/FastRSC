package fastrsc.backbone.engine;

import static fastrsc.backbone.engine.AuctionWorlds.COINS;
import static fastrsc.backbone.engine.AuctionWorlds.PICKAXE;
import static fastrsc.backbone.engine.AuctionWorlds.give;
import static fastrsc.backbone.engine.AuctionWorlds.player;
import static fastrsc.backbone.engine.AuctionWorlds.until;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

import fastrsc.backbone.Pg;
import fastrsc.backbone.testing.AuctionLedger;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A cluster of linked characters whose transaction meets the database out of reach, live (docs/item-integrity.md §14.4):
 * its commit may have landed or not, so no member is written without the rest until it is asked again whole. A trade's
 * two saves are one transaction: a deliberate deviation (design §2, D-joint-saves).
 * Needs {@code -Dfastrsc.dataRoot}.
 */
class ClusterOutageTest {

    private static final String SLEEPING = "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()";

    /**
     * R1: a trade's cluster meets an outage at its pass, its commit landed, and one of its members then hands an item to
     * a third player, whose saves now go with the cluster's. A clean stop writes each cluster as one group, so the member's write is
     * never refused while the newcomer's gain commits: the item is stored once.
     */
    @Test
    void a_clean_stop_after_an_outage_stores_a_hand_over_to_a_newcomer_once(@TempDir Path logs) throws Exception {
        try (AuctionWorlds w = AuctionWorlds.bootProxied(logs, 1, url -> {
            give(url, "cee", PICKAXE, 1, false);
            give(url, "dee", COINS, 100, false);
        }, "cee", "dee", "eff")) {
            w.logIn(1, "cee");
            w.logIn(1, "dee");
            w.logIn(1, "eff");
            Map<Integer, Long> stored = AuctionLedger.stored(w.url);
            long cee = Pg.one(w.url, "SELECT " + AuctionWorlds.character("cee"));
            // The trade's transaction held at its commit until the test cuts the world off: it lands, and the world is
            // told the database is out of reach.
            Pg.exec(w.url, "CREATE FUNCTION slow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_sleep(1.5); RETURN NEW; END $$");
            Pg.exec(w.url, "CREATE CONSTRAINT TRIGGER slow AFTER UPDATE ON characters DEFERRABLE INITIALLY DEFERRED FOR EACH ROW"
                    + " WHEN (NEW.id = " + cee + ") EXECUTE FUNCTION slow()");
            w.on(1, g -> {
                Player c = player(g, "cee");
                Player d = player(g, "dee");
                Item coins = d.inventory.stream().filter(i -> i.id == COINS).findFirst().orElseThrow();
                d.inventory.remove(coins);
                c.inventory.add(coins);
                g.passed(d, c, COINS, false, 100, "trade", 1);
                g.saveTogether.accept(c, d);
                return null;
            });
            until(() -> Pg.one(w.url, SLEEPING) == 1, "the trade's transaction at its commit");
            w.proxy.partition();
            // Taken once the cut transaction has committed, which holds the table until then.
            Pg.exec(w.url, "DROP TRIGGER slow ON characters");
            assertEquals(100, Pg.one(w.url, "SELECT coalesce(sum(u.a), 0) FROM characters c, unnest(c.inv_item, c.inv_amount) u (i, a)"
                    + " WHERE u.i = " + COINS + " AND c.id = " + cee), "the trade landed");
            until(() -> w.log(1).contains("saves wait for it"), "the world told the database is out of reach");
            w.proxy.heal();
            // Within the two seconds before the world asks the cluster again: cee hands the pickaxe to eff.
            w.on(1, g -> {
                Player c = player(g, "cee");
                Player f = player(g, "eff");
                Item pick = c.inventory.stream().filter(i -> i.id == PICKAXE).findFirst().orElseThrow();
                c.inventory.remove(pick);
                f.inventory.add(pick);
                g.passed(c, f, PICKAXE, false, 1, "trade", 2);
                g.saveTogether.accept(c, f);
                return null;
            });
            w.stop(1);
            AuctionLedger.same(stored, AuctionLedger.stored(w.url), "each coin and the pickaxe stored once after the stop");
            assertFalse(w.log(1).contains("is not saved: an auction"), "no auction house operation in the way");
        }
    }
}

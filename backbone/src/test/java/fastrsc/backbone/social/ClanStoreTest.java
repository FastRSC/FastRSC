package fastrsc.backbone.social;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Pg;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.ClanState;
import java.sql.Statement;
import org.junit.jupiter.api.Test;

/** The record's refusals of rank changes that would leave a clan without a leader, and of changes to a clan that has none. */
class ClanStoreTest {

    private static ClanStore.Verdict apply(Database db, ClanOp op) {
        return db.tx(c -> ClanStore.apply(c, op));
    }

    /**
     * Clan 1 is led by m1 with m2 and m3 ({@link ClanStoreScaleTest#seed}). A rank change naming m1 in any case is refused
     * as the leader's own (design §2), so m1 still leads; a rank change of a member still applies.
     */
    @Test
    void a_rank_change_of_the_leader_in_any_case_is_refused() {
        Database db = Pg.open(Pg.fresh(), "clan leader rank");
        try {
            ClanStoreScaleTest.seed(db, 2);
            for (ClanOp op : new ClanOp[] {new ClanOp.Rank(1, "m1", "m1", 0), new ClanOp.Rank(1, "m1", "M1", 0),
                    new ClanOp.Rank(1, "m1", "M1", 2), new ClanOp.Rank(1, "M1", "m1", 1)}) {
                ClanStore.Verdict v = apply(db, op);
                assertEquals(ClanState.ALREADY_THE_LEADER, v.refusal(), op.toString());
            }
            ClanStore.Verdict promoted = apply(db, new ClanOp.Rank(1, "m1", "M2", 2));
            assertTrue(promoted.accepted());
            assertNull(promoted.refusal());
            ClanState.Clan clan = ClanStore.load(db).clan(1);
            assertEquals("m1", clan.leader.username);
            assertEquals(ClanState.LEADER, clan.member("m1").rank);
            assertEquals(2, clan.member("m2").rank);
        } finally {
            db.close();
        }
    }

    /**
     * A clan whose rows rank no member leader, as upstream's boot loads one (ClanManager.java:144-146): its rank and
     * settings changes are refused as a non-leader's, and the record does not throw.
     */
    @Test
    void a_clan_with_no_leader_refuses_rank_and_settings_changes() {
        Database db = Pg.open(Pg.fresh(), "clan no leader");
        try {
            ClanStoreScaleTest.seed(db, 2);
            db.tx(c -> {
                try (Statement s = c.createStatement()) {
                    s.execute("UPDATE clan_members SET rank = 0 WHERE clan_id = 2");
                }
                return null;
            });
            assertNull(ClanStore.load(db).clan(2).leader);
            for (ClanOp op : new ClanOp[] {new ClanOp.Rank(2, "m4", "m5", 2), new ClanOp.Rank(2, "m4", "m5", 1),
                    new ClanOp.Settings(2, "m4", 0, 2)}) {
                ClanStore.Verdict v = apply(db, op);
                assertEquals(ClanState.NOT_THE_LEADER, v.refusal(), op.toString());
            }
            assertEquals(ClanState.ALREADY_THE_LEADER, apply(db, new ClanOp.Rank(1, "m1", "M1", 0)).refusal());
        } finally {
            db.close();
        }
    }
}

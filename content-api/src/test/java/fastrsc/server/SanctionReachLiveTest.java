package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import java.nio.file.Path;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A staff member below a sanction's limits neither lifts nor shortens one they could not give, in game as on the website,
 * a deliberate deviation (design §2, D-sanction-reach): a Player Moderator's {@code ::unmute}, {@code ::mute … f} and
 * {@code ::unmuteall} of an Admin's mute for good, and a Super Moderator's {@code ::ipban} and {@code ::ipmute} of a host
 * an Admin holds for good, are refused or skipped, the player named by {@code ::muteall} on every path, a target not online
 * here on its stored mute as the store holds it; one they could give is changed as upstream changes it. And an address
 * that names no host relates no one for {@code ::muteall}: the player is webclient-only, muted alone, a deliberate deviation (design §2, D-related-addresses).
 * Needs {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class SanctionReachLiveTest {

    /** {@link ContentLiveWorld#LIVE} on ticks of 160 ms; without the test capability each duration keeps its ms. */
    private static final Map<String, String> LIVE = ContentLiveWorld.with(Map.of("game_tick", "160"), ContentLiveWorld.LIVE);

    private static final ContentLiveWorld.Character[] CAST = {
        new ContentLiveWorld.Character("boss", 1, 120, 648), new ContentLiveWorld.Character("smod", 2, 120, 649),
        new ContentLiveWorld.Character("pmod", 8, 120, 650), new ContentLiveWorld.Character("pleb", 10, 120, 644, "10.5.5.5"),
        new ContentLiveWorld.Character("absent", 10, 120, 645, "10.5.5.5"), new ContentLiveWorld.Character("ghost", 10, 120, 646, "0.0.0.0"),
        new ContentLiveWorld.Character("ghost2", 10, 120, 647, "0.0.0.0"), new ContentLiveWorld.Character("ten", 10, 120, 643, "10.0.0.0"),
        new ContentLiveWorld.Character("web", 10, 120, 642, "127.0.0.1"), new ContentLiveWorld.Character("stale", 10, 120, 641, "10.4.4.4"),
        new ContentLiveWorld.Character("kin", 10, 120, 640, "10.5.5.5"),
    };

    @Test
    void aMuteForGoodIsNeitherLiftedNorShortenedBelowModerator(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.QUICK, CAST);
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client pmod = live.logIn("pmod");
                ContentLiveWorld.Client pleb = live.logIn("pleb")) {
            live.ticks(3);
            boss.command("mute pleb -1");
            ContentLiveWorld.waitFor(() -> boss.text().contains("You have given pleb a permanent mute."), "an Admin's mute for good");
            boss.command("mute absent -1");
            ContentLiveWorld.waitFor(() -> boss.text().contains("You have given absent a permanent mute."), "an offline one");
            live.ticks(3);

            String refused = "pleb has a longer mute in force.";
            pmod.command("unmute pleb");
            ContentLiveWorld.waitFor(() -> count(pmod.text(), refused) == 1, "::unmute refused");
            pmod.command("mute pleb 60 false spam f");
            ContentLiveWorld.waitFor(() -> count(pmod.text(), refused) == 2, "::mute … f refused");
            pmod.command("unmute absent");
            ContentLiveWorld.waitFor(() -> pmod.text().contains("absent has a longer mute in force."), "offline, refused on the stored mute");
            pmod.command("unmuteall pleb");
            ContentLiveWorld.waitFor(() -> count(pmod.text(), refused) == 3, "::unmuteall of the player named refused");
            pmod.command("unmuteall kin");
            ContentLiveWorld.waitFor(() -> pmod.text().contains("0 account(s) related to kin have been unmuted. (3 skipped)"), "::unmuteall answered");
            assertEquals(false, pmod.text().contains("You have lifted the mute of"), pmod.text());

            boss.command("mute pleb 60 false spam f");
            ContentLiveWorld.waitFor(() -> boss.text().contains("You have given pleb a 60 minute mute."), "an Admin shortens it");
            pmod.command("unmute pleb");
            ContentLiveWorld.waitFor(() -> pmod.text().contains("You have lifted the mute of pleb."), "one they could give, lifted");
        }
    }

    /** {@code ::unmuteall} and {@code ::muteall} of a webclient-only player, muted alone, test the player named too. */
    @Test
    void aWebclientOnlyPlayerNamedByMuteAllIsHeldToTheRule(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.QUICK, CAST);
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client pmod = live.logIn("pmod")) {
            live.ticks(3);
            boss.command("mute web -1");
            ContentLiveWorld.waitFor(() -> boss.text().contains("You have given web a permanent mute."), "an Admin's mute for good");
            live.ticks(3);
            pmod.command("unmuteall web");
            ContentLiveWorld.waitFor(() -> count(pmod.text(), "web has a longer mute in force.") == 1, "::unmuteall refused");
            pmod.command("muteall web 5 false spam f");
            ContentLiveWorld.waitFor(() -> count(pmod.text(), "web has a longer mute in force.") == 2, "::muteall … f refused");
            assertEquals(false, pmod.text().contains("was a webclient-only player"), pmod.text());
            assertEquals(-1L, (long) live.call(w -> w.staffIndex.lowerEquals("web").muteExpires));
        }
    }

    /**
     * The reach of a target not online here is read in the store: a mute made where this world's staff index has not yet
     * taken it, as on another world or the website, holds.
     */
    @Test
    void aMuteTheStaffIndexHasNotTakenYetHolds(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.QUICK, CAST);
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client pmod = live.logIn("pmod")) {
            live.ticks(3);
            boss.command("mute stale -1");
            ContentLiveWorld.waitFor(() -> boss.text().contains("You have given stale a permanent mute."), "an offline mute for good");
            live.ticks(5);
            live.call(w -> {
                w.staffIndex.lowerEquals("stale").mute(0, null);
                w.staffIndex.lowerEquals("stale").mute(1, null);
                return null;
            });
            pmod.command("unmute stale");
            ContentLiveWorld.waitFor(() -> pmod.text().contains("stale has a longer mute in force."), "refused on the store's mute");
        }
    }

    /**
     * Live, a reach's store read runs off the game thread: while the store holds it the tick goes on and the command waits
     * unanswered; a read that fails refuses the command, which changes nothing.
     */
    @Test
    void aSlowStoreHoldsNoTickAndOneThatFailsRefuses(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", LIVE, CAST);
                ContentLiveWorld.Client pmod = live.logIn("pmod");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            java.util.concurrent.CountDownLatch locked = new java.util.concurrent.CountDownLatch(1);
            java.util.concurrent.CountDownLatch release = new java.util.concurrent.CountDownLatch(1);
            java.util.concurrent.CompletableFuture<Void> holder = java.util.concurrent.CompletableFuture.runAsync(() -> db.tx(c -> {
                try (Statement st = c.createStatement()) {
                    st.execute("LOCK TABLE users IN ACCESS EXCLUSIVE MODE");
                }
                locked.countDown();
                try {
                    release.await();
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
                return null;
            }));
            try {
                locked.await();
                pmod.command("mute absent 60");
                String waiting = " FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND query LIKE 'SELECT a.username, u.banned_until_ms%'";
                ContentLiveWorld.waitFor(() -> count(db, "SELECT count(*)" + waiting) == 1, "the read waiting on the store");
                live.ticks(10);
                assertEquals(false, pmod.text().contains("absent"), pmod.text());
                assertEquals(1, count(db, "SELECT count(pg_cancel_backend(pid))" + waiting));
            } finally {
                release.countDown();
                holder.join();
            }
            String refused = "The database is out of reach: nothing was changed.";
            ContentLiveWorld.waitFor(() -> pmod.text().contains(refused), "::mute refused");
            live.ticks(3);
            assertEquals(false, pmod.text().contains("You have given absent"), pmod.text());
            assertNull(live.call(w -> w.staffIndex.lowerEquals("absent").muteExpires));
        }
    }

    /** A read the store holds past the limit refuses the command as one that fails, and the queue goes on. */
    @Test
    void aReadPastTheLimitIsRefused(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", LIVE, CAST);
                ContentLiveWorld.Client pmod = live.logIn("pmod");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            String refused = "The database is out of reach: nothing was changed.";
            try (Locked users = Locked.of(db, "users")) {
                long asked = System.nanoTime();
                pmod.command("mute absent 60");
                ContentLiveWorld.waitFor(() -> count(db, "SELECT count(*)" + ACCOUNT_READ) == 1, "the read waiting on the store");
                waitLong(() -> pmod.text().contains(refused), fastrsc.content.api.util.StaffRank.READ_LIMIT.plusSeconds(10));
                long waited = (System.nanoTime() - asked) / 1_000_000;
                assertTrue(waited >= fastrsc.content.api.util.StaffRank.READ_LIMIT.toMillis(), "refused at the limit, after " + waited + " ms");
            }
            live.ticks(3);
            pmod.command("mute absent 60");
            ContentLiveWorld.waitFor(() -> pmod.text().contains("You have given absent a 60 minute mute."), "the next command takes its turn");
        }
    }

    private static void waitLong(ContentLiveWorld.Check check, java.time.Duration within) throws Exception {
        long until = System.nanoTime() + within.toNanos();
        while (!check.holds()) {
            assertTrue(System.nanoTime() < until, "timed out after " + within);
            Thread.sleep(100);
        }
    }

    /**
     * A sanction the world takes while a reach's read waits, as one made on another world or the website reaches its staff
     * index, is tested again as the command finishes: the command is refused.
     */
    @Test
    void aSanctionTheWorldTakesWhileTheReadWaitsIsTestedAtTheFinish(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", LIVE, CAST);
                ContentLiveWorld.Client pmod = live.logIn("pmod");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            try (Locked users = Locked.of(db, "users")) {
                pmod.command("mute absent 60");
                ContentLiveWorld.waitFor(() -> count(db, "SELECT count(*)" + ACCOUNT_READ) == 1, "the read waiting on the store");
                live.call(w -> {
                    w.staffIndex.lowerEquals("absent").mute(0, -1L);
                    return null;
                });
            }
            ContentLiveWorld.waitFor(() -> pmod.text().contains("absent has a longer mute in force."), "refused at the finish");
            assertEquals(false, pmod.text().contains("You have given absent"), pmod.text());
        }
    }

    /**
     * Sanction commands on one target finish in the order issued: an {@code ::unmute} that needs no read waits for the
     * {@code ::muteall} before it, whose read of the related accounts waits on the store, and so lifts what it made.
     */
    @Test
    void aCommandThatNeedsNoReadWaitsForTheOneBeforeIt(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", LIVE, CAST);
                ContentLiveWorld.Client pmod = live.logIn("pmod");
                ContentLiveWorld.Client pleb = live.logIn("pleb");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            try (Locked users = Locked.of(db, "users")) {
                pmod.command("muteall pleb 60");
                ContentLiveWorld.waitFor(() -> count(db, "SELECT count(*)" + ACCOUNT_READ) == 1, "the related accounts' read waiting on the store");
                live.ticks(2);
                pmod.command("unmute pleb");
                live.ticks(5);
                assertEquals(false, pmod.text().contains("related to pleb"), "::muteall waits on the read");
                assertEquals(false, pmod.text().contains("the mute of pleb"), "::unmute waits for it");
            }
            String muted = "related to pleb have been muted.";
            String lifted = "You have lifted the mute of pleb.";
            ContentLiveWorld.waitFor(() -> pmod.text().contains(lifted), "the ::unmute answered");
            assertTrue(pmod.text().indexOf(muted) >= 0 && pmod.text().indexOf(muted) < pmod.text().indexOf(lifted), pmod.text());
            long now = live.call(w -> w.wallTime());
            long left = live.of("pleb", p -> p.flags.muteExpires());
            assertTrue(left >= 0 && left <= now, "lifted last: " + left + " at " + now);
        }
    }

    /**
     * A {@code ::mute … 0} of the player a waiting {@code ::muteall} names, or of one of its related accounts, waits its turn
     * behind it, and the {@code ::muteall}'s own check of the related accounts never waits on it: both finish, in the order
     * issued, the lift last.
     */
    @Test
    void aMuteAfterAMuteAllOfItsPlayerOrARelatedOneFinishesAfterIt(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", LIVE, CAST);
                ContentLiveWorld.Client pmod = live.logIn("pmod");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            for (String[] pair : new String[][]{{"absent", "absent"}, {"absent", "kin"}}) {
                String named = pair[0];
                String lifted = pair[1];
                int before = count(pmod.text(), "related to " + named + " have been muted.");
                int liftedBefore = count(pmod.text(), "You have lifted the mute of " + lifted + ".");
                try (Locked users = Locked.of(db, "users")) {
                    pmod.command("muteall " + named + " 60");
                    ContentLiveWorld.waitFor(() -> count(db, "SELECT count(*)" + ACCOUNT_READ) == 1, "::muteall's read waiting on the store");
                    live.ticks(2);
                    pmod.command("mute " + lifted + " 0");
                    live.ticks(5);
                    assertEquals(before, count(pmod.text(), "related to " + named + " have been muted."), "::muteall waits on the read");
                    assertEquals(liftedBefore, count(pmod.text(), "You have lifted the mute of " + lifted + "."), "the lift waits its turn");
                }
                ContentLiveWorld.waitFor(() -> count(pmod.text(), "You have lifted the mute of " + lifted + ".") == liftedBefore + 1, "both finish");
                String text = pmod.text();
                assertTrue(text.lastIndexOf("related to " + named + " have been muted.") < text.lastIndexOf("You have lifted the mute of " + lifted + "."),
                        "in the order issued");
                live.ticks(3);
            }
        }
    }

    /** The store's read of an account's sanctions, as Postgres shows it waiting on a lock. */
    private static final String ACCOUNT_READ = " FROM pg_stat_activity WHERE wait_event_type = 'Lock' AND query LIKE 'SELECT a.username, u.banned_until_ms%'";

    /** A table locked against every read until closed. */
    private record Locked(java.util.concurrent.CountDownLatch release, java.util.concurrent.CompletableFuture<Void> holder) implements AutoCloseable {
        static Locked of(Database db, String table) throws InterruptedException {
            java.util.concurrent.CountDownLatch locked = new java.util.concurrent.CountDownLatch(1);
            java.util.concurrent.CountDownLatch release = new java.util.concurrent.CountDownLatch(1);
            java.util.concurrent.CompletableFuture<Void> holder = java.util.concurrent.CompletableFuture.runAsync(() -> db.tx(c -> {
                try (Statement st = c.createStatement()) {
                    st.execute("LOCK TABLE " + table + " IN ACCESS EXCLUSIVE MODE");
                }
                locked.countDown();
                try {
                    release.await();
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
                return null;
            }));
            locked.await();
            return new Locked(release, holder);
        }

        @Override
        public void close() {
            release.countDown();
            holder.join();
        }
    }

    @Test
    void aHostHeldForGoodIsNotShortenedBelowAdmin(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.QUICK, CAST);
                ContentLiveWorld.Client boss = live.logIn("boss");
                ContentLiveWorld.Client smod = live.logIn("smod")) {
            live.ticks(3);
            boss.command("ipban 10.6.6.6 -1");
            ContentLiveWorld.waitFor(() -> boss.text().contains("has been banned permanently"), "an Admin's IP ban for good");
            boss.command("ipmute 10.6.6.6 -1");
            ContentLiveWorld.waitFor(() -> boss.text().contains("has been muted permanently"), "an Admin's IP mute for good");
            smod.command("ipban 10.6.6.6 60");
            ContentLiveWorld.waitFor(() -> smod.text().contains("IP 10.6.6.6 has a longer ban in force."), "::ipban refused");
            smod.command("ipmute 10.6.6.6 60");
            ContentLiveWorld.waitFor(() -> smod.text().contains("IP 10.6.6.6 has a longer mute in force."), "::ipmute refused");
            assertEquals(List.of(-1L, -1L), live.call(w -> List.of(w.packetFilter.ipBans().get("10.6.6.6"), w.packetFilter.ipMutes().get("10.6.6.6"))));

            smod.command("ipban 10.7.7.7 600");
            ContentLiveWorld.waitFor(() -> smod.text().contains("for 600 minutes"), "a ban they could give");
            smod.command("ipban 10.7.7.7 30");
            ContentLiveWorld.waitFor(() -> smod.text().contains("for 30 minutes"), "one they could give, shortened as upstream lets it");
        }
    }

    @Test
    void anAddressThatNamesNoHostRelatesNoOne(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", ContentLiveWorld.QUICK, CAST);
                ContentLiveWorld.Client smod = live.logIn("smod");
                Database db = Database.open(live.database())) {
            live.ticks(3);
            smod.command("muteall ghost 5");
            ContentLiveWorld.waitFor(() -> smod.text().contains("ghost was a webclient-only player."), "::muteall answered");
            assertEquals(List.of(), query(db, "SELECT a.username FROM accounts a JOIN users u ON u.id = a.user_id"
                    + " WHERE u.mute_until_ms <> 0 AND a.username IN ('ghost2', 'ten')"),
                    "neither the other player made at 0.0.0.0 nor 10.0.0.0 muted");
        }
    }

    private static int count(Database db, String sql) {
        return db.idempotent(c -> {
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery(sql)) {
                rs.next();
                return rs.getInt(1);
            }
        });
    }

    private static int count(String text, String line) {
        int n = 0;
        for (int i = text.indexOf(line); i >= 0; i = text.indexOf(line, i + 1)) {
            n++;
        }
        return n;
    }

    private static List<String> query(Database db, String sql) {
        return db.idempotent(c -> {
            List<String> out = new ArrayList<>();
            try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery(sql)) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
            return out;
        });
    }
}

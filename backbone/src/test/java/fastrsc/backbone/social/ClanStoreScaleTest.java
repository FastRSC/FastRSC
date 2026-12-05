package fastrsc.backbone.social;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Database;
import fastrsc.backbone.Pg;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.ClanState;
import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The record's clan ops at scale ({@link ClanStore#apply}): each decides as it would on a read of every clan, reads only
 * the clans it is decided by, and its latency at 10, 1,000 and 10,000 clans.
 */
class ClanStoreScaleTest {

    /** Members a seeded clan has, and identities beyond them that are in no clan. */
    private static final int MEMBERS = 3;
    private static final int FREE = 200;

    /** {@code count} accounts named {@code name} with hash {@code hash} of {@code g} in 1..count, each with a user of its own. */
    private static void accounts(Statement s, String name, String hash, int count) throws SQLException {
        s.execute("INSERT INTO users (label, password, created_ms) SELECT " + name + ", 'x', 0 FROM generate_series(1, " + count + ") g");
        s.execute("INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT " + name + ", " + hash
                + ", u.id, 0, '0.0.0.0' FROM generate_series(1, " + count + ") g JOIN users u ON u.label = " + name);
    }

    /**
     * {@code clans} clans made straight into the record: clan i is "Clan i", tagged "T" and i, led by m(3i-2) with
     * m(3i-1) and m(3i); and {@link #FREE} identities f1... in no clan.
     */
    static void seed(Database db, int clans) {
        db.tx(c -> {
            try (Statement s = c.createStatement()) {
                accounts(s, "'m' || g", "-g", clans * MEMBERS);
                accounts(s, "'f' || g", "-1000000 - g", FREE);
                // Keyed as ClanStore.key folds an ASCII name: its lower case.
                s.execute("INSERT INTO clans (id, name, tag, leader, kick_setting, invite_setting, allow_search_join, clan_points, version,"
                        + " name_key, tag_key) SELECT g, 'Clan ' || g, 'T' || g, 'm' || (" + MEMBERS + " * g - " + (MEMBERS - 1) + "),"
                        + " 1, 1, 2, 0, 1, 'clan ' || g, 't' || g FROM generate_series(1, " + clans + ") g");
                s.execute("INSERT INTO clan_members (clan_id, ord, account_id, username, rank, kills, deaths, username_key)"
                        + " SELECT (g - 1) / " + MEMBERS + " + 1, (g - 1) % " + MEMBERS + ", i.id, i.username,"
                        + " CASE WHEN (g - 1) % " + MEMBERS + " = 0 THEN 1 ELSE 0 END, 0, 0, i.username"
                        + " FROM generate_series(1, " + clans * MEMBERS + ") g JOIN accounts i ON i.username = 'm' || g");
                s.execute("UPDATE clan_book SET next_id = " + (clans + 1));
            }
            return null;
        });
        db.tx(c -> {
            try (Statement s = c.createStatement()) {
                s.execute("ANALYZE accounts, clans, clan_members");
            }
            return null;
        });
    }

    private static Database fresh(String name) {
        return Pg.open(Pg.fresh(), name);
    }

    private static ClanStore.Verdict apply(Database db, ClanOp op) {
        return db.tx(c -> ClanStore.apply(c, op));
    }

    /**
     * ClanStore's decision as a read of every clan makes it: the op checked and applied against the whole record, a
     * made clan taking the book's next id. The reference the record must agree with.
     */
    private static final class Reference {
        final ClanState s;
        int next;

        Reference(ClanState s) {
            this.s = s;
            this.next = s.nextId();
        }

        ClanStore.Verdict apply(ClanOp op) {
            if (op instanceof ClanOp.Chat) {
                return s.clan(op.clan()) == null ? new ClanStore.Verdict(false, op.clan(), 0, "no such clan")
                        : new ClanStore.Verdict(true, op.clan(), 0, null);
            }
            String refusal = s.refusal(op);
            if (refusal != null) {
                return new ClanStore.Verdict(false, op.clan(), 0, refusal);
            }
            int id = op instanceof ClanOp.Create ? next++ : op.clan();
            ClanState.Clan clan = s.apply(op, id).clan();
            return new ClanStore.Verdict(true, id, clan.version, null);
        }
    }

    /**
     * Four hundred ops drawn at random, many racing the record's rules: names and tags taken in another case, and in
     * cases only Java's {@code equalsIgnoreCase} folds together (the Kelvin sign and k, dotted capital I and i, final and
     * plain sigma); leaders already in a clan, joins to full or gone clans, leaves of non-members and of last members.
     * Every verdict, and the record after, is what the reference makes of the same ops on the whole record.
     */
    @Test
    void each_op_decides_as_a_read_of_every_clan_would() {
        Database db = fresh("clan decisions");
        try {
            seed(db, 40);
            db.tx(c -> {
                try (Statement s = c.createStatement()) {
                    accounts(s, "'big' || g", "-2000000 - g", ClanState.MAX_SIZE);
                }
                return null;
            });
            Reference ref = new Reference(ClanStore.load(db));
            List<String> names = new ArrayList<>(List.of("Clan 3", "CLAN 3", "clan 7", "T5", "t9", "Kelvin", "Kelvin", "KELVIN",
                    "İstanbul", "istanbul", "ISTANBUL", "Σιγμα", "σιγμα",
                    "ςιγμα", "Straße", "STRASSE", "Ångström", "åNGSTRÖM", "Fresh", "FRESH"));
            for (int i = 0; i < 30; i++) {
                names.add("New " + i);
            }
            List<String> people = new ArrayList<>();
            for (int i = 1; i <= 40 * MEMBERS; i++) {
                people.add(i % 7 == 0 ? ("m" + i).toUpperCase(Locale.ROOT) : "m" + i);
            }
            for (int i = 1; i <= 30; i++) {
                people.add(i % 3 == 0 ? "F" + i : "f" + i);
            }
            Random r = new Random(20261114);
            // A clan filled to the most it holds, then one more join.
            ClanOp make = new ClanOp.Create(0, "Full", "FULL", "big1");
            assertEquals(ref.apply(make), apply(db, make));
            int full = ref.s.byNameOrTag("Full").id;
            for (int i = 2; i <= ClanState.MAX_SIZE + 1; i++) {
                ClanOp join = new ClanOp.Join(full, "big" + i, 10, -1);
                assertEquals(ref.apply(join), apply(db, join), join.toString());
            }
            for (int n = 0; n < 400; n++) {
                List<ClanState.Clan> live = ref.s.clans();
                ClanState.Clan some = live.get(r.nextInt(live.size()));
                int clanId = r.nextInt(10) == 0 ? ref.next + r.nextInt(3) - 2 : some.id;
                String someone = people.get(r.nextInt(people.size()));
                String member = some.members.get(r.nextInt(some.members.size())).username;
                // The game refuses the leader's own rank (Clans' RANK_PLAYER, InterfaceOptionHandler.java:459-462).
                List<ClanState.Member> led = some.members.stream().filter(m -> m != some.leader).toList();
                ClanOp op = switch (r.nextInt(7)) {
                    case 0, 1 -> new ClanOp.Create(0, names.get(r.nextInt(names.size())), names.get(r.nextInt(names.size())),
                            r.nextBoolean() ? someone : member);
                    case 2 -> new ClanOp.Join(clanId, someone, 10, -1);
                    case 3 -> new ClanOp.Leave(r.nextBoolean() ? some.id : clanId, r.nextInt(3) == 0 ? someone
                            : r.nextBoolean() ? member.toUpperCase(Locale.ROOT) : member);
                    case 4 -> led.isEmpty() ? new ClanOp.Chat(some.id, someone, 10, -1, "alone " + n)
                            : new ClanOp.Rank(some.id, r.nextInt(4) == 0 ? someone : some.leader.username,
                                    led.get(r.nextInt(led.size())).username, r.nextInt(3));
                    case 5 -> new ClanOp.Settings(some.id, r.nextInt(4) == 0 ? member : some.leader.username, r.nextInt(4), r.nextInt(4));
                    default -> new ClanOp.Chat(clanId, someone, 10, -1, "hello " + n);
                };
                assertEquals(ref.apply(op), apply(db, op), "op " + n + ": " + op);
            }
            assertEquals(ClanBookTest.describe(ref.s), ClanBookTest.describe(ClanStore.load(db)));
        } finally {
            db.close();
        }
    }

    /** What one op's transaction read of clans and clan_members, by its scans: rows fetched and rows scanned. */
    private static long[] read(Connection c) throws SQLException {
        long[] out = new long[2];
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT relname, coalesce(seq_tup_read, 0)"
                + " + coalesce(idx_tup_fetch, 0) FROM pg_stat_xact_user_tables WHERE relname IN ('clans', 'clan_members')")) {
            while (rs.next()) {
                out[rs.getString(1).equals("clans") ? 0 : 1] = rs.getLong(2);
            }
        }
        return out;
    }

    /** At 10,000 clans, each op reads a handful of rows of each table: its clan, the ones its names could match. */
    @Test
    void each_op_reads_only_the_clans_it_needs() {
        Database db = fresh("clan reads");
        try {
            seed(db, 10_000);
            for (ClanOp op : ops(10_000, 0)) {
                // Read within the op's transaction, before and after it: the counts also hold earlier ones not yet reported.
                long[] rows = db.tx(c -> {
                    long[] before = read(c);
                    ClanStore.apply(c, op);
                    long[] after = read(c);
                    return new long[] {after[0] - before[0], after[1] - before[1]};
                });
                assertTrue(rows[0] <= 10 && rows[1] <= 3 * MEMBERS + 10, op + " read " + Arrays.toString(rows));
            }
        } finally {
            db.close();
        }
    }

    /** One round of every kind of op against a record of {@code clans} seeded clans; {@code k} keeps names and members apart. */
    private static List<ClanOp> ops(int clans, int k) {
        int target = 1 + (k * 7919) % clans;
        String leader = "m" + (MEMBERS * target - (MEMBERS - 1));
        String free = "f" + (1 + k % FREE);
        return List.of(
                new ClanOp.Create(0, "Made " + k, "M" + k, "f" + (1 + (k + FREE / 2) % FREE)),
                new ClanOp.Create(0, "CLAN " + target, "X" + k, free),
                new ClanOp.Join(target, free, 10, -1),
                new ClanOp.Leave(target, free),
                new ClanOp.Rank(target, leader, "m" + (MEMBERS * target), k % 2 == 0 ? ClanState.GENERAL : ClanState.NORMAL),
                new ClanOp.Settings(target, leader, 0, k % 3),
                new ClanOp.Chat(target, leader, 10, -1, "hello " + k));
    }

    private static final String[] KINDS = {"create", "create refused", "join", "leave", "rank", "settings", "chat"};

    /**
     * Each kind of op, thirty times, against 10, 1,000 and 10,000 clans of three members: the median and the 90th
     * percentile of its transaction, in milliseconds. Printed, and kept in {@code -Dbackbone.clanLatency.out} when set.
     */
    @Test
    void latency_at_ten_a_thousand_and_ten_thousand_clans() throws Exception {
        List<String> report = new ArrayList<>();
        report.add(String.format("%-16s %16s %16s %16s", "op (ms, p50/p90)", "10 clans", "1,000 clans", "10,000 clans"));
        long[][][] times = new long[3][KINDS.length][];
        int[] sizes = {10, 1_000, 10_000};
        int rounds = 30;
        for (int z = 0; z < sizes.length; z++) {
            Database db = fresh("clan latency " + sizes[z]);
            try {
                seed(db, sizes[z]);
                for (int k = -5; k < rounds; k++) {
                    List<ClanOp> ops = ops(sizes[z], k + 5);
                    for (int o = 0; o < ops.size(); o++) {
                        ClanOp op = ops.get(o);
                        long t0 = System.nanoTime();
                        apply(db, op);
                        long t = System.nanoTime() - t0;
                        if (times[z][o] == null) {
                            times[z][o] = new long[rounds];
                        }
                        // The first five rounds warm the connection's statements and the server's caches.
                        if (k >= 0) {
                            times[z][o][k] = t;
                        }
                    }
                }
            } finally {
                db.close();
            }
        }
        for (int o = 0; o < KINDS.length; o++) {
            StringBuilder line = new StringBuilder(String.format("%-16s", KINDS[o]));
            for (int z = 0; z < sizes.length; z++) {
                long[] t = times[z][o].clone();
                Arrays.sort(t);
                line.append(String.format(" %16s", String.format("%.2f / %.2f", t[t.length / 2] / 1e6, t[t.length * 9 / 10] / 1e6)));
            }
            report.add(line.toString());
        }
        report.forEach(System.out::println);
        String out = System.getProperty("backbone.clanLatency.out");
        if (out != null) {
            java.nio.file.Files.write(java.nio.file.Path.of(out), report);
        }
    }
}

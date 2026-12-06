package fastrsc.backbone.admin;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.backbone.Pg;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The combat level the staff pages sort by in SQL ({@link Users#combatLevelSql}) is the one they show, computed in Java
 * ({@link Users#combatLevel(int[], int)}, ViewUpdater.combatLevel): equal for every mask a realm's conf can give (-1, no
 * combat level, and each of 0 to 7) over random skill sets and the edges: all 1s, all 99s, melee against ranged at and
 * either side of its switch, prayer and magic through every level, and too few skills.
 */
class CombatLevelSqlTest {

    private static final int[] MASKS = {-1, 0, 1, 2, 3, 4, 5, 6, 7};

    @Test
    void theSqlGivesTheJavaLevelUnderEveryMask() throws Exception {
        List<int[]> sets = skillSets();
        try (Connection c = Pg.server().getPostgresDatabase().getConnection()) {
            try (Statement s = c.createStatement()) {
                s.execute("CREATE TEMP TABLE levels (id integer PRIMARY KEY, skill_max integer[] NOT NULL)");
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO levels VALUES (?, ?)")) {
                for (int i = 0; i < sets.size(); i++) {
                    p.setInt(1, i);
                    p.setArray(2, c.createArrayOf("integer", Arrays.stream(sets.get(i)).boxed().toArray()));
                    p.addBatch();
                }
                p.executeBatch();
            }
            for (int mask : MASKS) {
                int checked = 0;
                try (Statement s = c.createStatement();
                        ResultSet rs = s.executeQuery("SELECT id, " + Users.combatLevelSql("skill_max", mask) + " FROM levels ORDER BY id")) {
                    while (rs.next()) {
                        int[] set = sets.get(rs.getInt(1));
                        assertEquals(Users.combatLevel(set, mask), rs.getInt(2), "mask " + mask + ", max levels " + Arrays.toString(set));
                        checked++;
                    }
                }
                assertEquals(sets.size(), checked, "mask " + mask);
            }
        }
        assertTrue(sets.stream().map(s -> Users.combatLevel(s, 7)).distinct().count() > 50, "the sets span the levels");
    }

    private static List<int[]> skillSets() {
        List<int[]> out = new ArrayList<>();
        out.add(filled(1));
        out.add(filled(99));
        out.add(filled(0));
        out.add(new int[6]);
        out.add(new int[0]);
        Random r = new Random(7);
        for (int i = 0; i < 5_000; i++) {
            int[] s = new int[18];
            for (int k = 0; k < s.length; k++) {
                s[k] = 1 + r.nextInt(99);
            }
            out.add(s);
        }
        // Melee against ranged: twice attack plus strength at, one under and one over three times ranged.
        for (int ranged = 1; ranged <= 99; ranged++) {
            for (int d = -1; d <= 1; d++) {
                int attack = 3 * ranged + d;
                if (attack % 2 != 0 || attack / 2 < 2 || attack / 2 > 198) {
                    continue;
                }
                int sum = attack / 2;
                int[] s = filled(1);
                s[0] = Math.min(99, sum - 1);
                s[2] = sum - s[0];
                s[4] = ranged;
                s[1] = 1 + r.nextInt(99);
                s[3] = 1 + r.nextInt(99);
                out.add(s);
            }
        }
        // Prayer and magic through every level, the rest fixed, each eighth of a level crossed.
        for (int level = 1; level <= 99; level++) {
            for (int base : new int[] {1, 40, 99}) {
                int[] prayer = filled(base);
                prayer[5] = level;
                out.add(prayer);
                int[] magic = filled(base);
                magic[6] = level;
                out.add(magic);
            }
        }
        return out;
    }

    private static int[] filled(int level) {
        int[] s = new int[18];
        Arrays.fill(s, level);
        return s;
    }
}

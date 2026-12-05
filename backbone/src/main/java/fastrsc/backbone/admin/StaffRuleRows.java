package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.server.staff.StaffRules;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.EnumMap;
import java.util.Map;

/**
 * The deployment's staff rules: {@link StaffRules#DEFAULT} with each {@code staff_rules} row's least group in its
 * capability's place (V7__staff_reads.sql). The admin module reads them at every staff read and each world at its
 * boot, so both hold the same rules. A row naming a capability this jar does not have is refused, as a group off the
 * staff chain is.
 */
public final class StaffRuleRows {

    private StaffRuleRows() {}

    public static StaffRules read(Database db) {
        return db.snapshot(StaffRuleRows::read);
    }

    public static StaffRules read(Connection c) throws SQLException {
        Map<StaffRules.Capability, Integer> min = new EnumMap<>(StaffRules.Capability.class);
        try (PreparedStatement p = c.prepareStatement("SELECT capability, min_group FROM staff_rules"); ResultSet rs = p.executeQuery()) {
            while (rs.next()) {
                min.put(StaffRules.Capability.ofKey(rs.getString(1)), rs.getInt(2));
            }
        }
        return StaffRules.with(min);
    }

    /** {@code c}'s least group set to {@code group} for every reader, the admin module at once and each world at its boot. */
    public static void set(Database db, StaffRules.Capability c, int group) {
        StaffRules.with(Map.of(c, group));
        db.tx(x -> {
            try (PreparedStatement p = x.prepareStatement("INSERT INTO staff_rules (capability, min_group) VALUES (?, ?)"
                    + " ON CONFLICT (capability) DO UPDATE SET min_group = excluded.min_group")) {
                p.setString(1, c.key());
                p.setInt(2, group);
                p.executeUpdate();
            }
            return null;
        });
    }
}

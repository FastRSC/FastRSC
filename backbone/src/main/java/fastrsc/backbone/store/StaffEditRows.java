package fastrsc.backbone.store;

import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;

/**
 * The {@code staff_edits} rows' answers (docs/staff-edits.md): each written only while the edit is still open, so an
 * answer comes once whatever repeats it. An edit made writes its staff row in the same statement.
 */
public final class StaffEditRows {

    /** The staff row's action of an edit made. */
    public static final String ACTION = "staff_edit";

    private StaffEditRows() {}

    /**
     * The edit {@code requestId} made by world {@code world} (0 the website), with what it read and left and its line, and
     * its staff row; false, and nothing written, when it is no longer open. Called in the transaction that stores the edit:
     * a world's save of the character, which commits only while the world holds its session, or the website's write of a
     * character no world holds. So whatever attempt the world was posted, an edit it made is marked when the save storing
     * it commits: the attempt is not tested, as a later attempt posted to the same session (one the website saw missed while
     * the world did not answer) finds the edit made there and makes nothing.
     */
    public static boolean made(Connection c, int world, String requestId, String before, String after, String line)
            throws SQLException {
        try (PreparedStatement p = c.prepareStatement("WITH u AS (UPDATE staff_edits SET status = 'applied', before = ?::jsonb,"
                + " after = ?::jsonb, result = ?, retry_at = NULL, updated_at = now() WHERE request_id = ?::uuid"
                + " AND status IN ('pending', 'missed') RETURNING request_id, account_id, character_id, issuer_name, issuer_user, op, before, after, result)"
                + " INSERT INTO staff_actions (world, account_id, issuer, issuer_user_id, action, detail)"
                + " SELECT ?, u.account_id, u.issuer_name, u.issuer_user, '" + ACTION + "', jsonb_build_object('request', u.request_id,"
                + " 'realm', (SELECT r.name FROM characters ch JOIN realms r ON r.id = ch.realm WHERE ch.id = u.character_id),"
                + " 'op', u.op, 'before', u.before, 'after', u.after, 'result', u.result) FROM u")) {
            p.setString(1, before);
            p.setString(2, after);
            p.setString(3, line);
            p.setString(4, requestId);
            p.setInt(5, world);
            return p.executeUpdate() == 1;
        }
    }

    /**
     * The edit {@code requestId} not made at {@code attempt}: refused with {@code line}, or missed where {@code line} is
     * null; false when it is no longer pending at that attempt.
     */
    public static boolean notMade(Connection c, String requestId, int attempt, String line) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE staff_edits SET status = ?, result = coalesce(?, result), updated_at = now()"
                + " WHERE request_id = ?::uuid AND status = 'pending' AND attempt = ?")) {
            p.setString(1, line == null ? "missed" : "refused");
            p.setString(2, line);
            p.setString(3, requestId);
            p.setInt(4, attempt);
            return p.executeUpdate() == 1;
        }
    }
}

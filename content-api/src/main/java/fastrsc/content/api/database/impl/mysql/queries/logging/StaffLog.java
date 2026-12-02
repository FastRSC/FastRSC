package fastrsc.content.api.database.impl.mysql.queries.logging;

import fastrsc.content.api.database.impl.mysql.queries.Query;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.GameLogRow;

/**
 * Upstream's {@code StaffLog} (database/impl/mysql/queries/logging/StaffLog.java): a {@code staff_logs} row. A null staff
 * member throws, as upstream's read of its config does (StaffLog.java:43-44, :57-58, :68-69, :78-79). A constructor without an affected player leaves its name {@code NULL} and its tile and IP at the
 * columns' defaults; one without the extra leaves it {@code NULL} (StaffLog.java:103-118).
 */
public final class StaffLog extends Query {

    private final String staffUsername;
    /** The staff member's and the affected player's characters; 0 for none. */
    private final long staffId;
    private final long affectedId;
    private final int action;
    private final String affectedUsername;
    private final int staffX;
    private final int staffY;
    private final int affectedX;
    private final int affectedY;
    private final String staffIp;
    private final String affectedIp;
    private final String extra;

    /** StaffLog.java:42-54. */
    public StaffLog(Player staffMember, int action, Player affectedPlayer) {
        this(staffMember, action, affectedPlayer, true, null);
    }

    /** StaffLog.java:56-65. */
    public StaffLog(Player staffMember, int action, String extra) {
        this(staffMember, action, null, false, extra == null ? "" : extra);
    }

    /** StaffLog.java:67-75. */
    public StaffLog(Player staffMember, int action) {
        this(staffMember, action, null, false, null);
    }

    /** StaffLog.java:77-91. */
    public StaffLog(Player staffMember, int action, Player affectedPlayer, String extra) {
        this(staffMember, action, affectedPlayer, true, extra == null ? "" : extra);
    }

    /**
     * StaffLog.java:77-91 of a player online on another world, as the account change {@code o} found it: named, with the
     * character that world held at the commit; its tile and IP are that world's, so they stay at the columns' defaults,
     * as for no player. Nobody is named when no world held it by then, as for a player offline. A deliberate deviation (design §2, D-account-target-elsewhere).
     */
    public static StaffLog elsewhere(Player staffMember, int action, CharacterStore.ChangeOutcome o, String extra) {
        boolean held = o.heldCharacter() != 0 && o.state() != null;
        return new StaffLog(staffMember, action, held ? o.state().username() : "", held ? o.heldCharacter() : 0, 0, 0, "",
                extra == null ? "" : extra);
    }

    private StaffLog(Player staffMember, int action, Player affectedPlayer, boolean affected, String extra) {
        this(staffMember, action, !affected ? null : affectedPlayer == null ? "" : affectedPlayer.getUsername(),
                affected && affectedPlayer != null ? affectedPlayer.engine().databaseId : 0,
                affected && affectedPlayer != null ? affectedPlayer.getX() : 0, affected && affectedPlayer != null ? affectedPlayer.getY() : 0,
                !affected ? null : affectedPlayer == null ? "" : recordedIp(affectedPlayer), extra);
    }

    /**
     * A player's address as a row records it: its current one, and 0.0.0.0, which names no host, for an operator-local
     * session's, as every other row of its address has it, a deliberate deviation (design §2, D-public-clients).
     */
    private static String recordedIp(Player p) {
        return p.engine().operatorLocal ? "0.0.0.0" : p.getCurrentIP();
    }

    private StaffLog(Player staffMember, int action, String affectedUsername, long affectedId, int affectedX, int affectedY,
            String affectedIp, String extra) {
        super(staffMember.getWorld().getServer().wallTime() / 1000);
        this.action = action;
        this.staffUsername = staffMember.getUsername();
        this.staffId = staffMember.engine().databaseId;
        this.staffX = staffMember.getX();
        this.staffY = staffMember.getY();
        this.staffIp = recordedIp(staffMember);
        this.affectedUsername = affectedUsername;
        this.affectedId = affectedId;
        this.affectedX = affectedX;
        this.affectedY = affectedY;
        this.affectedIp = affectedIp;
        this.extra = extra;
    }

    /** StaffLog.java:100-119. */
    @Override
    public GameLogRow row() {
        return GameLogRow.of(GameLogRow.Table.STAFF_LOGS, time, staffId, affectedId, staffUsername, action, affectedUsername, staffX, staffY,
                affectedX, affectedY, staffIp, affectedIp, extra);
    }
}

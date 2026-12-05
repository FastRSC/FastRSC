package fastrsc.server.staff;

/**
 * The reach of a staff member below a sanction's limits, shared by the commands and the website: a ban, mute, IP ban or IP
 * mute they could not give themselves (for good, or longer than their limit) is neither lifted nor shortened by them.
 * Upstream's limits bound what is given (Moderator.java:1226-1238, PlayerModerator.java:442-452,
 * SuperModerator.java:540-553, :644-655) but not what is overwritten, so a Player Moderator's {@code ::unmute}, or a
 * Super Moderator's {@code ::ipmute} of a minute, undoes an Admin's sanction for good; here it is refused,
 * a deliberate deviation (design §2, D-sanction-reach).
 */
public final class SanctionReach {

    private SanctionReach() {}

    /** A sanction, its noun, the least group its limits spare, and the longest the groups below may give, in minutes. */
    public enum Kind {
        BAN("ban", StaffRules.MOD, 10_080),
        MUTE("mute", StaffRules.MOD, 10_080),
        IP_BAN("ban", StaffRules.ADMIN, 1_440),
        IP_MUTE("mute", StaffRules.ADMIN, 1_440);

        private final String noun;
        private final int spared;
        private final long minutes;

        Kind(String noun, int spared, long minutes) {
            this.noun = noun;
            this.spared = spared;
            this.minutes = minutes;
        }
    }

    /**
     * Whether {@code group} may not change a stored sanction ending {@code stored} (-1 for good, 0 for none, else wall
     * ms) to one ending {@code end} (-1 for good, {@code now} or 0 for a lift): below the kind's limits, the stored one
     * outlasts what they may give, and the new one ends sooner.
     */
    public static boolean refused(Kind kind, int group, long stored, long end, long now) {
        if (spares(kind, group)) {
            return false;
        }
        boolean beyond = stored == -1 || stored > now + kind.minutes * 60_000L;
        if (!beyond) {
            return false;
        }
        return end != -1 && (stored == -1 || stored > end);
    }

    /** Whether {@code group} is at or above the kind's limits, so that nothing it holds is beyond their reach. */
    public static boolean spares(Kind kind, int group) {
        return group >= 0 && group <= kind.spared;
    }

    /**
     * Whether a staff member of {@code staffGroup} may not sanction a target of {@code targetGroup}: staff of their rank or
     * above (a lower group is a higher rank), a player's group (10) aside. Upstream's test of a target its world holds
     * ({@code !targetPlayer.isDefaultUser() && player.getGroupID() >= targetPlayer.getGroupID()}, Moderator.java:1240-1245,
     * PlayerModerator.java:409-412, SuperModerator.java:555-558, :657-660), which the commands and the website both ask here.
     */
    public static boolean protects(int staffGroup, int targetGroup) {
        return targetGroup != StaffRules.USER && staffGroup >= targetGroup;
    }

    /** The line refusing it: {@code who} names the player or the host. */
    public static String line(String who, Kind kind) {
        return who + " has a longer " + kind.noun + " in force.";
    }

    /** The later of two ends, -1 (for good) the latest. */
    public static long later(long a, long b) {
        return a == -1 || b == -1 ? -1 : Math.max(a, b);
    }
}

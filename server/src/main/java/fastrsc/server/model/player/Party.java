package fastrsc.server.model.player;

import java.util.ArrayList;
import java.util.List;

/**
 * A party, upstream's {@code Party} (content/party/Party.java): kept in memory only, its store calls commented
 * out (PartyManager.java:41-55). Its id and points are never set, so both stay 0.
 */
public final class Party {

    /** {@code Constants.MAX_PARTY_SIZE} (Constants.java:85). */
    public static final int MAX_SIZE = 5;
    /** {@code PartyRank}: normal, leader, general (PartyRank.java:4-8). */
    public static final int NORMAL = 0;
    public static final int LEADER = 1;
    public static final int GENERAL = 2;

    public final int id = 0;
    public String name;
    public String tag;
    public Member leader;
    public final List<Member> members = new ArrayList<>();
    /** Kick, invite and search-join, each 0 when a party is made, all 1 once its first member joins (Party.java:34-38). */
    public final int[] settings = new int[3];
    public final int points = 0;
    /** Content's view of this party, made once: content compares parties by identity (RegularPlayer.java:732). */
    public Object content;
    /** The world feed's key for it, which the hosted engine compares parties by; 0 until the feed gives it one. */
    public int feedKey;

    /**
     * {@code PartyPlayer} (content/party/PartyPlayer.java): the member's name and its player while it is attached. Loot
     * and experience sharing are switched only by the leader's commands (RegularPlayer.java:779-811).
     */
    public static final class Member {
        public final String username;
        public Player player;
        public int rank;
        public int shareLoot;
        public int shareExp;

        public Member(String username) {
            this.username = username;
        }

        /** {@code isOnline} (PartyPlayer.java:44-46). */
        public boolean online() {
            return player != null && !player.unregistering;
        }
    }

    /** {@code PartyInvite} (content/party/PartyInvite.java): its timeout, the "Party Invite" event. */
    public static final class Invite {
        public final Player inviter;
        public final Player invited;
        public fastrsc.server.event.GameEvent timeout;

        public Invite(Player inviter, Player invited) {
            this.inviter = inviter;
            this.invited = invited;
        }
    }

    /** {@code getPlayer}: the first member of the name, ignoring case (Party.java:140-147). */
    public Member member(String username) {
        for (Member m : members) {
            if (m.username.equalsIgnoreCase(username)) {
                return m;
            }
        }
        return null;
    }

    /**
     * {@code isAllowed} (Party.java:232-243): a setting of 0 lets anyone, 1 the leader, 2 or 3 the leader or a
     * general; read on the asking player's own party.
     */
    public boolean allowed(int setting, Player p) {
        if (p.party == null) {
            return false;
        }
        if (settings[setting] == 0) {
            return true;
        } else if (settings[setting] == 1 && p.party.member(p.username).rank == LEADER) {
            return true;
        }
        return (settings[setting] == 2 || settings[setting] == 3)
                && (p.party.member(p.username).rank == LEADER || p.party.member(p.username).rank == GENERAL);
    }
}

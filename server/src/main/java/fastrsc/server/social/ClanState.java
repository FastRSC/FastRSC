package fastrsc.server.social;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * The clans of a deployment as upstream's {@code ClanManager} holds them (content/clan/ClanManager.java): each
 * {@link Clan} with its members in order, its leader among them, its three settings and its points. Every change is a
 * {@link ClanOp}, applied the same way wherever the state lives: a world on its own, a world's view of the deployment,
 * and the deployment's own record of it. Not thread-safe: a world's copy is its game thread's.
 */
public final class ClanState {

    /** {@code Constants.MAX_CLAN_SIZE} (Constants.java:81). */
    public static final int MAX_SIZE = 200;
    /** {@code ClanRank} (ClanRank.java:4-6). */
    public static final int NORMAL = 0;
    public static final int LEADER = 1;
    public static final int GENERAL = 2;

    /** A member: upstream's {@code ClanPlayer} without its player reference, which is each world's own. */
    public static final class Member {
        public final String username;
        public int rank;
        public int kills;
        public int deaths;

        public Member(String username, int rank, int kills, int deaths) {
            this.username = username;
            this.rank = rank;
            this.kills = kills;
            this.deaths = deaths;
        }

        Member copy() {
            return new Member(username, rank, kills, deaths);
        }

        boolean same(Member o) {
            return username.equals(o.username) && rank == o.rank && kills == o.kills && deaths == o.deaths;
        }
    }

    /**
     * A clan (content/clan/Clan.java). {@code version} counts the changes made to it, so a world that loaded a clan
     * can tell a change it already holds from one it does not.
     */
    public static final class Clan {
        public final int id;
        public final String name;
        public final String tag;
        public Member leader;
        public final List<Member> members = new ArrayList<>();
        /** Kick, invite and search-join, as {@code clanSetting} (Clan.java:18). */
        public final int[] settings = new int[3];
        public int points;
        public int version;

        public Clan(int id, String name, String tag) {
            this.id = id;
            this.name = name;
            this.tag = tag;
        }

        /** {@code Clan.getPlayer}: the first member with the name, ignoring case (Clan.java:134-141). */
        public Member member(String username) {
            for (Member m : members) {
                if (m.username.equalsIgnoreCase(username)) {
                    return m;
                }
            }
            return null;
        }

        /**
         * {@code Clan.isAllowed} (Clan.java:217-228) for a member of this clan: setting 0 lets everyone, 1 the leader, 2
         * and 3 the leader and generals. A setting past the array throws as upstream's does.
         */
        public boolean allowed(int setting, String username) {
            int s = settings[setting];
            Member m = member(username);
            if (s == 0) {
                return true;
            } else if (s == 1 && m.rank == LEADER) {
                return true;
            }
            return (s == 2 || s == 3) && (m.rank == LEADER || m.rank == GENERAL);
        }

        Clan copy() {
            Clan c = new Clan(id, name, tag);
            for (Member m : members) {
                Member n = m.copy();
                c.members.add(n);
                if (m == leader) {
                    c.leader = n;
                }
            }
            System.arraycopy(settings, 0, c.settings, 0, 3);
            c.points = points;
            c.version = version;
            return c;
        }

        /** Whether {@code o} holds the same clan as this, member for member. */
        public boolean same(Clan o) {
            if (o == null || id != o.id || !name.equals(o.name) || !tag.equals(o.tag) || points != o.points
                    || !Arrays.equals(settings, o.settings) || members.size() != o.members.size()) {
                return false;
            }
            for (int i = 0; i < members.size(); i++) {
                if (!members.get(i).same(o.members.get(i))) {
                    return false;
                }
            }
            return (leader == null) == (o.leader == null) && (leader == null || leader.username.equals(o.leader.username));
        }
    }

    /**
     * What applying an op did, for the messages that follow it: the clan as it now stands, the member a leave took off,
     * whether that was the leader, whether the clan went with its last member.
     */
    public record Effect(ClanOp op, Clan clan, Member removed, boolean leaderLeft, boolean deleted) {}

    private final List<Clan> clans = new ArrayList<>();
    private int nextId = 1;

    /** Upstream's list, in its order: as loaded, then each clan made appended. */
    public List<Clan> clans() {
        return clans;
    }

    /** The id the next clan made gets: one past every id ever given. */
    public int nextId() {
        return nextId;
    }

    /** {@code nextId} once {@code id} is given; a world's own unconfirmed clans' negative ids move it not at all. */
    private void given(int id) {
        nextId = Math.max(nextId, id + 1);
    }

    public void nextId(int id) {
        nextId = id;
    }

    public Clan clan(int id) {
        for (Clan c : clans) {
            if (c.id == id) {
                return c;
            }
        }
        return null;
    }

    /** {@code ClanManager.getClan}: the first clan named or tagged so, ignoring case (ClanManager.java:72-80). */
    public Clan byNameOrTag(String s) {
        for (Clan c : clans) {
            if (c.name.equalsIgnoreCase(s)) {
                return c;
            } else if (c.tag.equalsIgnoreCase(s)) {
                return c;
            }
        }
        return null;
    }

    /** The clan with a member of this name, as {@code checkAndAttachToClan} finds it (ClanManager.java:82-93). */
    public Clan clanOf(String username) {
        for (Clan c : clans) {
            if (c.member(username) != null) {
                return c;
            }
        }
        return null;
    }

    public ClanState copy() {
        ClanState s = new ClanState();
        for (Clan c : clans) {
            s.clans.add(c.copy());
        }
        s.nextId = nextId;
        return s;
    }

    /** A loaded clan, appended as {@code loadClans} appends it (ClanManager.java:121-157). */
    public void load(Clan c) {
        clans.add(c);
        nextId = Math.max(nextId, c.id + 1);
    }

    /** A create whose name or tag a clan has (InterfaceOptionHandler.java:390-403), upstream's box. */
    public static final String NAME_TAKEN = "There is already a clan with this Clan Name or Clan Tag";
    /** A create by a member of a clan (InterfaceOptionHandler.java:385-388), upstream's box. */
    public static final String IN_A_CLAN = "You are already in a clan";
    /** A rank or settings change by a player who does not lead the clan (InterfaceOptionHandler.java:455-458, :476-479). */
    public static final String NOT_THE_LEADER = "You are not the leader of this clan";
    /** A rank change of the clan's leader (InterfaceOptionHandler.java:459-462). */
    public static final String ALREADY_THE_LEADER = "You are already the leader of the clan";
    /** The refusals upstream answers with no message (Clan.java:28, :55-57, :84-91). */
    public static final String NO_SUCH_CLAN = "no such clan";
    public static final String FULL = "full";
    public static final String JOINER_IN_A_CLAN = "already in a clan";
    public static final String NOT_A_MEMBER = "not a member";
    public static final String UNCHANGED = "unchanged";

    /**
     * Why {@code op} cannot apply to this state, or null when it can: what two worlds may race on. The checks of the
     * handlers that make each op (names, ranks, settings) are theirs; these are only the ones another world's change can
     * break between them and the deployment's record. A clan with no leader, as upstream's boot loads one whose leader
     * lost the rank (ClanManager.java:144-146), refuses every rank and settings change.
     */
    public String refusal(ClanOp op) {
        return switch (op) {
            case ClanOp.Create c -> byNameOrTag(c.name()) != null || byNameOrTag(c.tag()) != null ? NAME_TAKEN
                    : clanOf(c.leader()) != null ? IN_A_CLAN : null;
            case ClanOp.Join j -> {
                Clan c = clan(j.clan());
                yield c == null ? NO_SUCH_CLAN : c.members.size() >= MAX_SIZE ? FULL
                        : clanOf(j.username()) != null ? JOINER_IN_A_CLAN : null;
            }
            case ClanOp.Leave l -> {
                Clan c = clan(l.clan());
                yield c == null || c.member(l.username()) == null ? NOT_A_MEMBER : null;
            }
            case ClanOp.Rank r -> {
                // In the order of the handler's checks, then updateRankPlayer's (InterfaceOptionHandler.java:448-463,
                // Clan.java:84-91).
                Clan c = clan(r.clan());
                if (c == null) {
                    yield NOT_A_MEMBER;
                }
                if (c.leader == null || !c.leader.username.equalsIgnoreCase(r.actor())) {
                    yield NOT_THE_LEADER;
                }
                // The leader is tested ignoring case, as the member is found, a deliberate deviation (design §2, U14):
                // upstream's exact test (InterfaceOptionHandler.java:459-462) lets the leader's name in another case through, and
                // Clan.updateRankPlayer (Clan.java:82-116) then demotes the leader and passes the lead to nobody.
                if (c.leader.username.equalsIgnoreCase(r.username())) {
                    yield ALREADY_THE_LEADER;
                }
                Member m = c.member(r.username());
                yield m == null ? NOT_A_MEMBER : m.rank == r.rank() ? UNCHANGED : null;
            }
            case ClanOp.Settings s -> {
                Clan c = clan(s.clan());
                yield c == null || c.leader == null || !c.leader.username.equals(s.actor()) ? NOT_THE_LEADER : null;
            }
            case ClanOp.Chat ch -> clan(ch.clan()) == null ? NO_SUCH_CLAN : null;
        };
    }

    /**
     * Applies {@code op}, which {@link #refusal} accepts: what upstream's {@code Clan} methods do to the clan
     * (Clan.java:27-116, InterfaceOptionHandler.java:395-410, :466-500), without the messages, which are the caller's.
     * A made clan takes {@code id}.
     */
    public Effect apply(ClanOp op, int id) {
        switch (op) {
            case ClanOp.Create c -> {
                Clan clan = new Clan(id, c.name(), c.tag());
                // Clan.addPlayer's first member leads, and every setting starts at 1 (Clan.java:34-38).
                Member m = new Member(c.leader(), LEADER, 0, 0);
                clan.leader = m;
                Arrays.fill(clan.settings, 1);
                clan.members.add(m);
                clan.version = 1;
                clans.add(clan);
                given(id);
                return new Effect(op, clan, null, false, false);
            }
            case ClanOp.Join j -> {
                Clan clan = clan(j.clan());
                clan.members.add(new Member(j.username(), NORMAL, 0, 0));
                clan.version++;
                return new Effect(op, clan, null, false, false);
            }
            case ClanOp.Leave l -> {
                // Clan.removePlayer (Clan.java:53-80): the first remaining member leads after a leader leaves.
                Clan clan = clan(l.clan());
                Member removed = clan.member(l.username());
                clan.members.remove(removed);
                clan.version++;
                boolean leaderLeft = false;
                if (!clan.members.isEmpty()) {
                    if (clan.leader.username.equalsIgnoreCase(l.username())) {
                        clan.leader = clan.members.getFirst();
                        clan.leader.rank = LEADER;
                        leaderLeft = true;
                    }
                    return new Effect(op, clan, removed, leaderLeft, false);
                }
                clans.remove(clan);
                return new Effect(op, clan, removed, false, true);
            }
            case ClanOp.Rank r -> {
                // Clan.updateRankPlayer (Clan.java:82-116): a rank of 1 passes the lead.
                Clan clan = clan(r.clan());
                Member m = clan.member(r.username());
                if (r.rank() == LEADER) {
                    clan.member(r.actor()).rank = NORMAL;
                    clan.leader = m;
                    m.rank = LEADER;
                } else {
                    m.rank = r.rank();
                }
                clan.version++;
                return new Effect(op, clan, null, false, false);
            }
            case ClanOp.Settings s -> {
                Clan clan = clan(s.clan());
                if (s.setting() >= 0 && s.setting() <= 2) {
                    clan.settings[s.setting()] = s.state();
                }
                clan.version++;
                return new Effect(op, clan, null, false, false);
            }
            case ClanOp.Chat ch -> {
                return new Effect(op, clan(ch.clan()), null, false, false);
            }
        }
    }
}

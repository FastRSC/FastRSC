package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Party;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntFunction;
import java.util.function.Supplier;

/**
 * Parties: the party options of 199 ({@code handleParty}, InterfaceOptionHandler.java:507-735), the invites
 * ({@code PartyInvite}), joining and leaving ({@code Party}) and the packets that show them. A login's attach and a
 * logout save's unattach (World.java:684, PlayerSaveRequest.java:82) find no member of the name, as the logout has
 * removed it (Player.java:2751-2753).
 */
public final class Parties {

    /** {@code MessageType.CLAN_CHAT} (MessageType.java:13), which party chat is sent as (Party.java:161). */
    private static final int CLAN_CHAT = 9;
    /** {@code PartyOptions} (constants/custom/PartyOptions.java). */
    private static final int INIT = 0;
    private static final int LEAVE = 1;
    private static final int CREATE_OR_INVITE = 2;
    private static final int ACCEPT_INVITE = 3;
    private static final int DECLINE_INVITE = 4;
    private static final int KICK_PLAYER = 5;
    private static final int RANK_PLAYER = 6;
    private static final int PARTY_SETTINGS = 7;
    private static final int SEND_PARTY_INFO = 8;
    private static final int INVITE_PLAYER_OR_MAKE = 9;
    /** {@code PartyRank.values()}, indexed as {@code getRankFor} does (PartyRank.java:15-17). */
    private static final String[] RANK_NAMES = {"normal", "leader", "general"};

    private final GameWorld world;
    private final Supplier<List<Player>> players;
    private final IntFunction<Player> byIndex;

    public Parties(GameWorld world, Supplier<List<Player>> players, IntFunction<Player> byIndex) {
        this.world = world;
        this.players = players;
        this.byIndex = byIndex;
    }

    /** {@code handleParty} (InterfaceOptionHandler.java:507-735). */
    public void handle(Player p, fastrsc.server.protocol.Inbound.Options o) {
        switch (o.value()) {
            case INIT -> {
                if (p.party != null) {
                    box(p, "Leave your current party before joining another", false);
                    return;
                }
                if (ironMan(p)) {
                    Items.message(p, "You are an Ironman. You stand alone.");
                    return;
                }
                create(p, null, null);
            }
            case LEAVE -> {
                if (p.party != null) {
                    removePlayer(p.party, p.username);
                }
            }
            case CREATE_OR_INVITE -> {
                Player invited = byIndex.apply(o.id());
                if (ironMan(p)) {
                    Items.message(p, "You are an Ironman. You stand alone.");
                    return;
                }
                if (p.party == null) {
                    create(p, o.name(), o.tag());
                }
                if (!mayInvite(p)) {
                    return;
                }
                if (invited != null) {
                    createInvite(p, invited);
                } else {
                    box(p, "Player is not online or could not be found!", false);
                }
            }
            case ACCEPT_INVITE -> {
                if (p.partyInvite != null) {
                    accept(p.partyInvite);
                }
            }
            case DECLINE_INVITE -> {
                if (p.partyInvite != null) {
                    decline(p.partyInvite);
                }
            }
            case KICK_PLAYER -> {
                if (p.party != null) {
                    if (p.party.leader.username.equals(o.player())) {
                        Items.message(p, "You can't kick the leader of the party.");
                        return;
                    }
                    removePlayer(p.party, o.player());
                }
            }
            case RANK_PLAYER -> {
                if (p.party != null) {
                    int rank = o.value2() >= 3 ? 0 : o.value2();
                    if (!p.party.leader.username.equals(p.username.replaceAll("_", " "))) {
                        Items.message(p, "You are not the leader of this party");
                        return;
                    }
                    if (p.party.leader.username.equals(o.player())) {
                        Items.message(p, "You are already the leader of the party");
                        return;
                    }
                    updateRank(p.party, p, o.player(), rank);
                }
            }
            case PARTY_SETTINGS -> {
                if (p.party != null) {
                    int setting = o.value2();
                    if (setting > 3) {
                        return;
                    }
                    int state = o.value3() >= 3 ? 0 : o.value3();
                    if (!p.party.leader.username.equals(p.username)) {
                        Items.message(p, "You are not the leader of this party");
                        return;
                    }
                    if (setting >= 0 && setting <= 2) {
                        if (p.party.settings[setting] == state) {
                            return;
                        }
                        p.party.settings[setting] = state;
                    }
                    Items.message(p, "[PARTY]: You have updated party settings");
                    updateSettings(p.party);
                }
            }
            case SEND_PARTY_INFO -> sendParties(p);
            case INVITE_PLAYER_OR_MAKE -> inviteOrMake(p, o);
            default -> {}
        }
    }

    /** The invite setting's test (InterfaceOptionHandler.java:559-566, :640-647): the owner alone, or a general too. */
    private static boolean mayInvite(Player p) {
        if (p.party.settings[1] == 1 && !p.party.leader.username.equalsIgnoreCase(p.username)) {
            Items.message(p, "Only the party owner can invite players to this party");
            return false;
        }
        if (p.party.settings[1] == 2 && p.party.member(p.username).rank != Party.GENERAL
                && p.party.member(p.username).rank != Party.LEADER) {
            Items.message(p, "Only the party owner can invite players to this party");
            return false;
        }
        return true;
    }

    /** {@code INVITE_PLAYER_OR_MAKE} (InterfaceOptionHandler.java:636-733): a party made when there is none and the name is free. */
    private void inviteOrMake(Player p, fastrsc.server.protocol.Inbound.Options o) {
        Player invited = online(fastrsc.server.login.Logins.usernameToHash(o.player()));
        if (p.party != null && !mayInvite(p)) {
            return;
        }
        if (ironMan(p)) {
            Items.message(p, "You are an Ironman. You stand alone.");
            return;
        }
        if (p.party == null) {
            if (invited == null) {
                box(p, "@lre@Party: % %This player is not online or does not exist %", true);
                return;
            }
            if (invited == p) {
                box(p, "@lre@Party: % %You cannot invite yourself %", true);
                return;
            }
            if (invited.party != null) {
                Items.message(invited, "@yel@" + p.username + "@whi@ tried to send you a party invite, but you are already in a party");
                box(p, "@lre@Party: % %" + invited.username + " is already in a party %", true);
                return;
            }
            create(p, o.name(), o.tag());
        } else if (invited == null) {
            box(p, "@lre@Party: % %This player is not online or does not exist %", true);
            return;
        }
        createInvite(p, invited);
    }

    /** A party made with this player its leader (InterfaceOptionHandler.java:522-531). */
    private void create(Player p, String name, String tag) {
        Party party = new Party();
        party.name = name;
        party.tag = tag;
        Party.Member m = addPlayer(party, p);
        m.rank = Party.LEADER;
        party.leader = m;
        world.parties.add(party);
        Items.message(p, "You have created a party: ");
    }

    /**
     * {@code Party.addPlayer} (Party.java:27-53): under five members, the player joins, the first as leader with
     * every setting 1, and a player joining a party with a leader is announced to every member in party chat
     * ({@code messageChat}, Party.java:157-164). Upstream's announcement tests the member's name against the same string
     * by reference (Party.java:41), so it is never sent; a deliberate deviation (design §2, U72).
     */
    private Party.Member addPlayer(Party party, Player p) {
        if (party.members.size() >= Party.MAX_SIZE) {
            return null;
        }
        // Player.setParty flags the appearance changed (Player.java:3622-3625).
        p.party = party;
        p.appearanceChanged = true;
        Party.Member m = new Party.Member(p.username);
        m.rank = Party.NORMAL;
        m.player = p;
        boolean joining = party.leader != null;
        if (party.leader == null) {
            m.rank = Party.LEADER;
            party.leader = m;
            java.util.Arrays.fill(party.settings, 1);
        }
        party.members.add(m);
        if (joining) {
            int icon = fastrsc.server.view.ViewUpdater.icon(world, p);
            for (Party.Member member : party.members) {
                if (member.player != null) {
                    member.player.send(new Outbound.ServerMessageFrom(icon, CLAN_CHAT, p.username + " has joined the party!", p.username));
                }
            }
        }
        updateGui(world, party);
        sendSetting(m.player);
        return m;
    }

    /**
     * {@code Party.removePlayer} (Party.java:55-86): an online member told and let go; the rest told; a leader who
     * left followed by the first member; the party dropped once empty.
     */
    public void removePlayer(Party party, String username) {
        Party.Member m = party.member(username);
        if (m == null) {
            return;
        }
        if (m.online()) {
            m.player.send(new Outbound.PartyLeave());
            m.player.party = null;
            m.player.appearanceChanged = true;
            Items.message(m.player, "You are no longer in a party");
            // Player.setExpShared sends it (Player.java:3136-3139), and Party.removePlayer sends it again (Party.java:66).
            m.player.expShared = 0;
            m.player.send(new Outbound.ExpShared(0));
            m.player.send(new Outbound.ExpShared(0));
        }
        party.members.remove(m);
        info(party, username + " has left the party");
        if (party.members.size() >= 1) {
            if (party.leader.username.equalsIgnoreCase(username)) {
                party.leader = party.members.get(0);
                party.leader.rank = Party.LEADER;
                info(party, "@red@Your party leader has left the party!");
                info(party, "@yel@" + party.leader.username + " is the new party leader!");
                sendParty(world, party.members.get(0).player);
                updateSettings(party.members.get(0).player.party);
            }
        } else {
            world.parties.remove(party);
        }
        updateGui(world, party);
    }

    /** {@code Party.updateRankPlayer} (Party.java:88-122): the leader alone may rank, a rank of 1 passing the lead. */
    private void updateRank(Party party, Player p, String username, int newRank) {
        Party.Member m = party.member(username);
        if (m == null) {
            return;
        }
        String rankName = RANK_NAMES[newRank];
        if (m.rank == newRank) {
            return;
        }
        if (party.leader.username.equalsIgnoreCase(p.username)) {
            if (newRank == Party.LEADER) {
                p.party.member(p.username).rank = Party.NORMAL;
                party.leader = m;
                party.leader.rank = Party.LEADER;
                info(party, "@red@Your party leader has passed the leadership!");
                info(party, "@yel@" + party.leader.username + " is the new party leader!");
                sendSetting(p);
            } else {
                if (newRank == Party.GENERAL) {
                    info(party, "Congratulations! " + m.username + " has been promoted to " + rankName + " rank.");
                } else {
                    info(party, m.username + " has been put back to " + rankName + " rank.");
                }
                m.rank = newRank;
            }
            updateGui(world, party);
            if (m.online()) {
                sendSetting(m.player);
            }
        }
    }

    /** {@code PartyInvite.createPartyInvite} (PartyInvite.java:19-144). */
    private void createInvite(Player p, Player invited) {
        if (ironMan(invited)) {
            Items.message(p, invited.username + " is an Ironman. " + (invited.male ? "He" : "She") + " stands alone.");
            return;
        }
        if (ironMan(p)) {
            Items.message(p, "You are an Ironman. You stand alone.");
            return;
        }
        if (p.party == null) {
            return;
        }
        if (p.party.members.size() >= Party.MAX_SIZE) {
            Items.message(p, "Your party has reached the maximum party members limit");
            return;
        }
        if (p.ignores.contains(invited.usernameHash)) {
            box(p, "@lre@Party: % % Remove " + invited.username + " from your ignore list and try again. %", true);
            return;
        }
        if (invited.ignores.contains(p.usernameHash)) {
            box(p, "@lre@Party: % %" + invited.username + " is not accepting party invitations right now. %", true);
            return;
        }
        // With no "party_block_invites" key getPartyInviteSetting is false (Player.java:3473-3480).
        if (invited.cache.containsKey("party_block_invites") && invited.cacheBool("party_block_invites", false)) {
            box(p, "@lre@Party: % %" + invited.username + " is not accepting party invitations right now. %", true);
            return;
        }
        if (invited.partyInvite != null) {
            box(p, "@lre@Party: % %" + invited.username + " already has an active party invitation. Please wait 30 seconds and try again %",
                    true);
            return;
        }
        if (invited.party == p.party) {
            box(p, "@lre@Party: % %" + invited.username + " is already in your party %", true);
            return;
        } else if (invited.party != null) {
            box(p, "@lre@Party: % %" + invited.username + " is already in a party %", true);
            Items.message(invited, p.username + " tried to send you a party invite, but you are already in a party");
            return;
        }
        Party.Invite invite = new Party.Invite(p, invited);
        startTimeout(invite);
        box(p, "@lre@Party: % %You have successfully invited " + invited.username + " to the Party %", true);
        // The leader's loot and experience sharing (PartyInvite.java:121-131), which ::shareloot and ::shareexp switch.
        int size = p.party.members.size();
        Party.Member leader = p.party.leader;
        Items.message(invited, "@whi@[@gre@Party@whi@]@yel@" + size + " @whi@members. (Loot Sharing) - " + (leader.shareLoot > 0 ? "@gre@YES" : "@red@NO"));
        Items.message(invited, "@whi@[@gre@Party@whi@]@yel@" + size + " @whi@members. (Exp Sharing) - " + (leader.shareExp > 0 ? "@gre@YES" : "@red@NO"));
        for (Player other : players.get()) {
            if (other.party == p.party) {
                // Player.toString (Player.java:2991-2993).
                Items.message(invited, "@gre@[Party]@whi@[Player:" + other.index + ":" + other.username + " @ (" + other.x + ", " + other.y + ")]");
            }
        }
        invited.partyInvite = invite;
        if (fastrsc.server.npc.NpcAi.inWilderness(invited.x, invited.y) || invited.inCombat()) {
            Items.message(invited, "Type ::partyaccept to accept your invitation");
        } else {
            // A party made by INIT has no name (InterfaceOptionHandler.java:522-524). Upstream's writeString of it throws
            // (PartyInvite.java:142, PacketBuilder.java:166-167) and logs the inviter out; an empty name is a
            // deliberate deviation (design §2, U15).
            invited.send(new Outbound.PartyInvitation(p.username, p.party.name == null ? "" : p.party.name));
        }
    }

    /** {@code startTimeoutCounter} (PartyInvite.java:146-157): a SingleEvent of 60 s with no owner. */
    private void startTimeout(Party.Invite invite) {
        long ticks = (long) Math.ceil((double) world.scaledGameMs(60000) / (double) world.gameTick);
        invite.timeout = new fastrsc.server.event.WorldEvent("Party Invite", ticks, () -> {
            Items.message(invite.inviter, invite.invited.username + " did not respond to your invitation");
            invite.invited.partyInvite = null;
            Items.message(invite.invited, "You did not respond to your Party invite in time");
            Items.message(invite.inviter, invite.invited.username + "'s Party invitation is no longer active");
        });
        world.events.add(invite.timeout);
    }

    /** {@code PartyInvite.accept} (PartyInvite.java:159-168): one already in a party keeps the invite. */
    public void accept(Party.Invite invite) {
        if (invite.inviter.party != null) {
            if (invite.invited.party != null) {
                return;
            }
            addPlayer(invite.inviter.party, invite.invited);
        }
        invite.invited.partyInvite = null;
        invite.timeout.stop();
    }

    /** {@code PartyInvite.decline} (PartyInvite.java:170-176). */
    private static void decline(Party.Invite invite) {
        Items.message(invite.inviter, invite.invited.username + " has declined your party invitation");
        invite.invited.partyInvite = null;
        invite.timeout.stop();
    }

    /**
     * {@code ActionSender.sendParties} (ActionSender.java:2387-2408): the world's parties sorted in place, by points then
     * name, an unnamed party first. Upstream's {@code compareTo} of an unnamed party's name throws
     * (PartyManager.java:19-24); a deliberate deviation (design §2, U15).
     */
    private void sendParties(Player p) {
        java.util.Comparator<String> names = java.util.Comparator.nullsFirst(java.util.Comparator.naturalOrder());
        world.parties.sort((a, b) -> a.points == b.points ? names.compare(a.name, b.name) : a.points > b.points ? -1 : 1);
        List<Outbound.PartyListed> listed = new ArrayList<>();
        for (Party party : world.parties) {
            listed.add(new Outbound.PartyListed(party.id, party.members.size(), party.settings[2], party.points));
        }
        p.send(new Outbound.PartyList(listed));
    }

    private Player online(long usernameHash) {
        for (Player p : players.get()) {
            if (p.usernameHash == usernameHash) {
                return p;
            }
        }
        return null;
    }

    /** {@code isIronMan} of an ironman, ultimate, hardcore or transfer account (PartyInvite.java:21-30). */
    private static boolean ironMan(Player p) {
        return p.ironMan >= 1 && p.ironMan <= 4;
    }

    private static void box(Player p, String message, boolean big) {
        p.send(new Outbound.Box(big, message));
    }

    /** {@code messagePartyInfo} (Party.java:166-173): to every member still attached. */
    private static void info(Party party, String message) {
        for (Party.Member m : party.members) {
            if (m.player != null) {
                Items.message(m.player, message);
            }
        }
    }

    /** {@code Party.sendParty} (Party.java:175-182), for a player in a party: the list to every member still attached. */
    public static void update(GameWorld world, Player p) {
        if (p.party == null) {
            return;
        }
        for (Party.Member m : p.party.members) {
            if (m.player != null) {
                sendParty(world, m.player);
            }
        }
    }

    /** {@code updatePartyGUI} (Party.java:124-130): the list to every online member. */
    private static void updateGui(GameWorld world, Party party) {
        for (Party.Member m : party.members) {
            if (m.online()) {
                sendParty(world, m.player);
            }
        }
    }

    /** {@code updatePartySettings} (Party.java:132-138). */
    private static void updateSettings(Party party) {
        for (Party.Member m : party.members) {
            if (m.online()) {
                sendSetting(m.player);
            }
        }
    }

    /** {@code ActionSender.sendParty} (ActionSender.java:2322-2361): each member's row read off its player. */
    public static void sendParty(GameWorld world, Player p) {
        Party party = p.party;
        List<Outbound.PartyRow> rows = new ArrayList<>();
        for (Party.Member m : party.members) {
            Player mp = m.player;
            int hits = mp.level[3];
            rows.add(new Outbound.PartyRow(m.username, m.rank, m.online(), hits, mp.maxLevel[3],
                    fastrsc.server.view.ViewUpdater.combatLevel(world, mp), mp.skulled() ? 1 : 0, hits < 1 ? 1 : 0, m.shareLoot,
                    mp.party.members.size(), mp.inCombat() ? 1 : 0, m.shareExp, mp.expShared));
        }
        p.send(new Outbound.PartyInfo(party.leader.username, party.leader.username.equalsIgnoreCase(p.username), rows));
    }

    /** {@code ActionSender.sendPartySetting} (ActionSender.java:2448-2457). */
    private static void sendSetting(Player p) {
        Party party = p.party;
        p.send(new Outbound.PartySettings(party.settings[0], party.settings[1], party.settings[2], party.allowed(0, p),
                party.allowed(1, p)));
    }
}

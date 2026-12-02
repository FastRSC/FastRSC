package fastrsc.server.player;

import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.ClanBook;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.ClanState;
import fastrsc.server.social.LocalClanBook;
import java.util.ArrayList;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Supplier;

/**
 * Clans on a world with {@code want_clans}: the clan options of 199 ({@code handleClan}, InterfaceOptionHandler.java:
 * 356-504), {@code Clan}, {@code ClanInvite} and {@code ClanManager}'s attach and unattach (content/clan), and the
 * packets that show them, over a {@link ClanBook}: this world's own, or the deployment's (design §8).
 *
 * <p>What a member's world does is upstream's, line for line. A member is this world's player when it is in the world
 * list ({@code playerReference} set from the login's attach, World.java:683, to the logout save's unattach,
 * PlayerSaveRequest.java:81), and online when that player is not unregistering (ClanPlayer.java:39-41); a member on
 * another clan world is online there. What another world's op does here is what upstream's method does to this world's
 * members: the clan's lines and lists to the members here, a removed member's own lines on the world it is on.
 *
 * <p>Content's clan commands (RegularPlayer.java:499-580, :767-776) reach the clans through {@link #clanOf},
 * {@link #messageChat}, {@link #createInvite}, {@link #accept}, {@link #joinRequest}, {@link #removePlayer},
 * {@link #byNameOrTag} and {@link #allowed}.
 */
public final class Clans implements ClanBook.Listener {

    /** {@code ClanOptions} (constants/custom/ClanOptions.java). */
    private static final int CREATE = 0;
    private static final int LEAVE = 1;
    private static final int INVITE_PLAYER = 2;
    private static final int ACCEPT_INVITE = 3;
    private static final int DECLINE_INVITE = 4;
    private static final int KICK_PLAYER = 5;
    private static final int RANK_PLAYER = 6;
    private static final int CLAN_SETTINGS = 7;
    private static final int SEND_CLAN_INFO = 8;
    /** {@code ClanRank.values()} by index, lower-cased as the rank lines name them (ClanRank.java:4-6). */
    private static final String[] RANK_NAMES = {"normal", "leader", "general"};
    /** {@code MessageType.CLAN_CHAT} (MessageType.java:13). */
    private static final int CLAN_CHAT = 9;
    /** InterfaceOptionHandler.java:31-33. */
    private static final String[] BAD_WORDS = {"fuck", "ass", "bitch", "admin", "mod", "dev", "developer", "nigger", "niger",
        "whore", "pussy", "porn", "penis", "chink", "faggot", "cunt", "clit", "cock"};
    private static final String NAME_SET = "^[\\p{IsAlphabetic}\\p{IsDigit}\\p{Space}]+$";

    /**
     * Who invited: this world's player, or one of another world by its name and group. Its lines go to it here, or to
     * its world.
     */
    private record Inviter(String username, Player here, int group) {}

    /** {@code ClanInvite} (ClanInvite.java:8-16) with its time-out. */
    private static final class Invite {
        final Inviter inviter;
        final Player invited;
        fastrsc.server.event.WorldEvent timeout;
        /**
         * The inviter has logged out, here or on its world: its {@code getClan()} as the logout left it, which nothing
         * changes after (ClanManager.java:95-104 unattaches only the member's {@code playerReference}).
         */
        boolean inviterGone;
        Integer inviterClan;

        Invite(Inviter inviter, Player invited) {
            this.inviter = inviter;
            this.invited = invited;
        }
    }

    private final GameWorld world;
    private ClanBook book = new LocalClanBook();
    private Supplier<List<Player>> worldList = List::of;
    /** {@code ClanPlayer.playerReference}: the members in the world list, by lower-cased name. */
    private final Map<String, Player> references = new java.util.HashMap<>();
    /** {@code Player.getClan()}, by clan id. */
    private final Map<Player, Integer> pointers = new IdentityHashMap<>();
    /** {@code Player.getActiveClanInvite()}. */
    private final Map<Player, Invite> invites = new IdentityHashMap<>();
    /** The clan list and settings each player was last sent, which a settling compares against. */
    private final Map<Player, Outbound> shownClan = new IdentityHashMap<>();
    private final Map<Player, Outbound> shownSettings = new IdentityHashMap<>();

    Clans(GameWorld world) {
        this.world = world;
        world.clanTag = p -> {
            ClanState.Clan c = clanOf(p);
            return c == null ? null : c.tag;
        };
    }

    /**
     * A world on its own with clans keeps them in its store, as upstream's {@code ClanManager} keeps them in its
     * database: loaded now, as {@code World.load} loads them at boot (World.java:409-411), and written as they change.
     * Called before {@link #wire}, which a deployment's clans replace this with.
     */
    public void keepIn(fastrsc.server.persist.ClanTables tables, java.util.function.Consumer<String> log) {
        if (enabled()) {
            book = new LocalClanBook(tables, log);
        }
    }

    /** The shutdown's save of every clan, before the market's last pass and the players' saves (World.java:439-452). */
    public void shutdown() {
        if (enabled()) {
            book.shutdown();
        }
    }

    /** The deployment's clans, when its backbone has them; a world on its own keeps its own. */
    void wire(Backbone b, Supplier<List<Player>> players) {
        this.worldList = players;
        ClanBook shared = b.clans();
        if (shared != null && world.config.custom().wantClans()) {
            book = shared;
            book.listener(this);
        }
    }

    private boolean enabled() {
        return world.config.custom().wantClans();
    }

    private ClanState state() {
        return book.state();
    }

    // ---- what content reaches ----

    /**
     * {@code Player.getClan()}. A clan this world made and the deployment has since numbered is found again by the
     * player's membership.
     */
    public ClanState.Clan clanOf(Player p) {
        return clanOf(pointers.get(p), p.username);
    }

    private ClanState.Clan clanOf(Integer id, String username) {
        if (id == null) {
            return null;
        }
        ClanState.Clan c = state().clan(id);
        return c != null ? c : state().clanOf(username);
    }

    /** {@code ClanManager.getClan} (ClanManager.java:72-80). */
    public ClanState.Clan byNameOrTag(String s) {
        return state().byNameOrTag(s);
    }

    /** {@code Clan.isAllowed(setting, player)} (Clan.java:217-228): false for one in no clan; a setting past 2 throws. */
    public boolean allowed(ClanState.Clan c, int setting, Player p) {
        return clanOf(p) != null && clanOf(p).allowed(setting, p.username);
    }

    /** {@code Player.getActiveClanInvite() != null}. */
    public boolean invited(Player p) {
        return invites.containsKey(p);
    }

    // ---- 199, option 11 ----

    /**
     * {@code handleClan} on a world with clans. What throws in it fails {@code PayloadProcessorManager.processed}, which
     * asks the player to leave once any fight ends (Player.java:2516-2524); what it sent before stays sent.
     */
    void handle(Player p, fastrsc.server.protocol.Inbound.Options o) {
        try {
            option(p, o);
        } catch (RuntimeException e) {
            p.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, fastrsc.server.persist.LoginHistory.End.ERROR, "malformed packet");
        }
    }

    private void option(Player p, fastrsc.server.protocol.Inbound.Options o) {
        switch (o.value()) {
            case CREATE -> create(p, o.name(), o.tag());
            case LEAVE -> {
                if (clanOf(p) != null) {
                    removePlayer(clanOf(p), p.username);
                }
            }
            case INVITE_PLAYER -> {
                Player invited = local(Logins.usernameToHash(o.player()));
                if (invited != null) {
                    createInvite(p, invited);
                } else if (!book.invite(p.username, p.groupId, o.player())) {
                    box(p, false, "Player is not online or could not be found!");
                }
            }
            case ACCEPT_INVITE -> {
                if (invites.containsKey(p)) {
                    accept(p);
                }
            }
            case DECLINE_INVITE -> {
                Invite invite = invites.get(p);
                if (invite != null) {
                    toInviter(invite, ClanBook.Note.MESSAGE, invite.invited.username + " has declined your invitation");
                    invites.remove(p);
                    invite.timeout.stop();
                }
            }
            case KICK_PLAYER -> {
                ClanState.Clan c = clanOf(p);
                if (c != null) {
                    if (!allowed(c, 0, p)) {
                        Items.message(p, "You are not allowed to kick.");
                        return;
                    }
                    if (c.leader.username.equals(o.player())) {
                        Items.message(p, "You can't kick the leader.");
                        return;
                    }
                    removePlayer(c, o.player());
                }
            }
            case RANK_PLAYER -> {
                ClanState.Clan c = clanOf(p);
                if (c != null) {
                    int rank = o.value2() >= 3 ? 0 : o.value2();
                    if (!c.leader.username.equals(p.username.replaceAll("_", " "))) {
                        Items.message(p, "You are not the leader of this clan");
                        return;
                    }
                    // Ignoring case, as updateRankPlayer finds the member, a deliberate deviation (design §2, U14):
                    // upstream's exact test (InterfaceOptionHandler.java:459-462) lets the leader's name in another case
                    // through, and the leader is demoted with the lead passed to nobody (Clan.java:82-116).
                    if (c.leader.username.equalsIgnoreCase(o.player())) {
                        Items.message(p, ClanState.ALREADY_THE_LEADER);
                        return;
                    }
                    updateRank(c, p, o.player(), rank);
                }
            }
            case CLAN_SETTINGS -> {
                ClanState.Clan c = clanOf(p);
                if (c != null) {
                    int setting = o.value2();
                    if (setting > 3) {
                        return;
                    }
                    int state = o.value3() >= 3 ? 0 : o.value3();
                    if (!c.leader.username.equals(p.username)) {
                        Items.message(p, "You are not the leader of this clan");
                        return;
                    }
                    if (setting >= 0 && setting <= 2 && c.settings[setting] == state) {
                        return;
                    }
                    c = book.submit(new ClanOp.Settings(c.id, p.username, setting, state)).clan();
                    Items.message(p, "[CLAN]: You have updated clan settings");
                    updateSettings(c);
                }
            }
            case SEND_CLAN_INFO -> sendClans(p);
            default -> {}
        }
    }

    /** {@code CREATE} (InterfaceOptionHandler.java:360-404). */
    private void create(Player p, String name, String tag) {
        if (name.length() < 2) {
            box(p, false, "Clan name must be at least 2 characters in length");
            return;
        } else if (name.length() > 16) {
            box(p, false, "Clan name length cannot exceed 16 characters in length");
            return;
        } else if (tag.length() < 2) {
            box(p, false, "Clan tag need to be minimum 2 characters");
            return;
        } else if (tag.length() > 5) {
            box(p, false, "Clan tag maximum length is 5 characters");
            return;
        } else if (!name.matches(NAME_SET) || !tag.matches(NAME_SET)) {
            box(p, false, "Clan name and Clan tag can only contain regular letters and numbers");
            return;
        }
        for (String s : BAD_WORDS) {
            if (name.contains(s) || tag.contains(s)) {
                box(p, false, "Bad clan name or clan tag, try with something else");
                return;
            }
        }
        if (clanOf(p) != null) {
            box(p, false, "You are already in a clan");
            return;
        }
        if (state().byNameOrTag(name) == null && state().byNameOrTag(tag) == null) {
            // Clan.addPlayer's first member, the leader (Clan.java:27-51), then ClanManager.createClan.
            ClanState.Clan c = book.submit(new ClanOp.Create(state().nextId(), name, tag, p.username)).clan();
            attachTo(p, c);
            p.appearanceChanged = true;
            messageChat(c, p.username, fastrsc.server.view.ViewUpdater.icon(world, p), p.username + " has joined the clan!");
            updateGui(c);
            sendSetting(c, p);
            Items.message(p, "You have created clan: " + name);
        } else {
            box(p, false, "There is already a clan with this Clan Name or Clan Tag");
        }
    }

    // ---- Clan ----

    /** {@code Clan.addPlayer} for a clan with a leader (Clan.java:27-51). */
    private void addPlayer(ClanState.Clan c, Player p) {
        if (c.members.size() >= ClanState.MAX_SIZE) {
            return;
        }
        c = book.submit(new ClanOp.Join(c.id, p.username, p.groupId, p.preferredIcon)).clan();
        attachTo(p, c);
        p.appearanceChanged = true;
        messageChat(c, p.username, fastrsc.server.view.ViewUpdater.icon(world, p), p.username + " has joined the clan!");
        updateGui(c);
        sendSetting(c, p);
    }

    /** {@code Clan.removePlayer} (Clan.java:53-80): a leave, or a kick by the name as given. */
    public void removePlayer(ClanState.Clan c, String username) {
        ClanState.Member m = c.member(username);
        if (m == null) {
            return;
        }
        ClanState.Effect e = book.submit(new ClanOp.Leave(c.id, username));
        removed(e);
    }

    /** What a leave does to this world's players, made here or elsewhere. */
    private void removed(ClanState.Effect e) {
        ClanState.Clan c = e.clan();
        String username = ((ClanOp.Leave) e.op()).username();
        Player ref = references.remove(e.removed().username.toLowerCase(Locale.ROOT));
        if (ref != null && !ref.unregistering) {
            sendLeave(ref);
            pointers.remove(ref);
            ref.appearanceChanged = true;
            Items.message(ref, "You have left clan: " + c.name);
        }
        info(c, username + " left " + c.name);
        if (!e.deleted() && e.leaderLeft()) {
            info(c, "@red@Your clan leader has left the clan!");
            info(c, "@yel@" + c.leader.username + " is the new clan leader!");
        }
        updateGui(c);
    }

    /** {@code Clan.updateRankPlayer} (Clan.java:82-116). */
    private void updateRank(ClanState.Clan c, Player p, String username, int newRank) {
        ClanState.Member m = c.member(username);
        if (m == null) {
            return;
        }
        String rankName = RANK_NAMES[newRank];
        if (m.rank == newRank) {
            return;
        }
        if (c.leader.username.equalsIgnoreCase(p.username)) {
            if (newRank != ClanState.LEADER) {
                info(c, newRank == ClanState.GENERAL ? "Congratulations! " + m.username + " has been promoted to " + rankName + " rank."
                        : m.username + " has been put back to " + rankName + " rank.");
            }
            c = book.submit(new ClanOp.Rank(c.id, p.username, username, newRank)).clan();
            if (newRank == ClanState.LEADER) {
                info(c, "@red@Your clan leader has passed the leadership!");
                info(c, "@yel@" + c.leader.username + " is the new clan leader!");
                sendSetting(c, p);
            }
            updateGui(c);
            Player member = references.get(c.member(username).username.toLowerCase(Locale.ROOT));
            if (member != null && !member.unregistering) {
                sendSetting(c, member);
            }
        }
    }

    /** {@code Clan.messageChat} (Clan.java:151-158): to every member here, from {@code from}, under {@code icon}. */
    private void messageChat(ClanState.Clan c, String from, int icon, String text) {
        for (ClanState.Member m : c.members) {
            Player to = references.get(m.username.toLowerCase(Locale.ROOT));
            if (to != null) {
                to.send(new Outbound.ServerMessageFrom(icon, CLAN_CHAT, "@whi@[@cla@" + c.name + "@whi@] " + text, from));
                if (world.feed != null) {
                    world.feed.heardClan(to, from, c.name, text);
                }
            }
        }
    }

    /** {@code Clan.messageChat(player, string)} for content's {@code ::c}: here, and on every other clan world. */
    public void messageChat(Player p, String text) {
        ClanState.Clan c = clanOf(p);
        messageChat(c, p.username, fastrsc.server.view.ViewUpdater.icon(world, p), text);
        if (world.feed != null) {
            world.feed.clanChat(p, c.name, text);
        }
        book.submit(new ClanOp.Chat(c.id, p.username, p.groupId, p.preferredIcon, text));
    }

    /** {@code Clan.messageClanInfo} (Clan.java:160-167). */
    private void info(ClanState.Clan c, String text) {
        for (ClanState.Member m : c.members) {
            Player to = references.get(m.username.toLowerCase(Locale.ROOT));
            if (to != null) {
                to.send(new Outbound.ServerMessage(0, CLAN_CHAT, "@whi@[@cla@" + c.name + "@whi@] " + text));
            }
        }
    }

    /** {@code Clan.updateClanGUI} (Clan.java:118-124): the list to every member online here. */
    private void updateGui(ClanState.Clan c) {
        for (ClanState.Member m : c.members) {
            Player to = online(m);
            if (to != null) {
                sendClan(c, to);
            }
        }
    }

    /** {@code Clan.updateClanSettings} (Clan.java:126-132). */
    private void updateSettings(ClanState.Clan c) {
        for (ClanState.Member m : c.members) {
            Player to = online(m);
            if (to != null) {
                sendSetting(c, to);
            }
        }
    }

    /** The member's player here, when it is online here: referenced and not unregistering (ClanPlayer.java:39-41). */
    private Player online(ClanState.Member m) {
        Player p = references.get(m.username.toLowerCase(Locale.ROOT));
        return p != null && !p.unregistering ? p : null;
    }

    private boolean isOnline(ClanState.Member m) {
        return online(m) != null || book.onlineElsewhere(m.username);
    }

    // ---- the packets ----

    /** {@code ActionSender.sendClan} (ActionSender.java:2299-2320) for a member of {@code c}, its {@code getClan()}. */
    private void sendClan(ClanState.Clan c, Player p) {
        p.send(clanPacket(c, p));
    }

    private Outbound clanPacket(ClanState.Clan c, Player p) {
        List<Outbound.ClanRow> rows = new ArrayList<>(c.members.size());
        for (ClanState.Member m : c.members) {
            rows.add(new Outbound.ClanRow(m.username, m.rank, isOnline(m)));
        }
        Outbound out = new Outbound.ClanInfo(c.name, c.tag, c.leader.username, c.leader.username.equalsIgnoreCase(p.username), rows);
        shownClan.put(p, out);
        return out;
    }

    private void sendLeave(Player p) {
        Outbound out = new Outbound.ClanLeave();
        shownClan.put(p, out);
        shownSettings.remove(p);
        p.send(out);
    }

    /** {@code ActionSender.sendClanSetting} (ActionSender.java:2437-2446) for a member of {@code c}, its {@code getClan()}. */
    private void sendSetting(ClanState.Clan c, Player p) {
        p.send(settingPacket(c, p));
    }

    private Outbound settingPacket(ClanState.Clan c, Player p) {
        Outbound out = new Outbound.ClanSettings(c.settings[0], c.settings[1], c.settings[2], c.allowed(0, p.username),
                c.allowed(1, p.username));
        shownSettings.put(p, out);
        return out;
    }

    /** {@code ActionSender.sendClans} (ActionSender.java:2363-2385): every clan, by points then name. */
    private void sendClans(Player p) {
        List<ClanState.Clan> sorted = new ArrayList<>(state().clans());
        sorted.sort((a, b) -> a.points == b.points ? a.name.compareTo(b.name) : a.points > b.points ? -1 : 1);
        List<Outbound.ClanListed> listed = new ArrayList<>(sorted.size());
        for (ClanState.Clan c : sorted) {
            listed.add(new Outbound.ClanListed(c.id, c.name, c.tag, c.members.size(), c.settings[2], c.points));
        }
        p.send(new Outbound.ClanList(listed));
    }

    private static void box(Player p, boolean big, String message) {
        p.send(new Outbound.Box(big, message));
    }

    // ---- ClanInvite ----

    /** {@code ClanInvite.createClanInvite} (ClanInvite.java:18-70) by this world's player. */
    public void createInvite(Player inviter, Player invited) {
        createInvite(new Inviter(inviter.username, inviter, inviter.groupId), invited);
    }

    private ClanState.Clan clanOf(Inviter i) {
        return i.here() != null ? clanOf(i.here()) : state().clanOf(i.username());
    }

    private void createInvite(Inviter inviter, Player invited) {
        ClanState.Clan c = clanOf(inviter);
        if (c == null) {
            return;
        }
        if (invites.containsKey(invited)) {
            toInviter(inviter, ClanBook.Note.MESSAGE, invited.username + " has already and active clan invitation, please try again later.");
            return;
        }
        if (clanOf(invited) != null) {
            toInviter(inviter, ClanBook.Note.MESSAGE, invited.username + " is already in a clan");
            return;
        }
        if (invited.cache.containsKey("p_block_invites")) {
            if (invited.cacheBool("p_block_invites", false)) {
                toInviter(inviter, ClanBook.Note.MESSAGE, "This player has clan invitations blocked");
                Items.message(invited, inviter.username() + " tried to send you an invite, you have clans invite setting blocked");
                return;
            }
        } else if (enabled()) {
            // getClanInviteSetting is true with no key on a clan world (Player.java:3462-3471): blocked.
            toInviter(inviter, ClanBook.Note.BIG_BOX, "@lre@Clan: % %" + invited.username + " has clan invitations blocked %");
            return;
        }
        if (c.members.size() >= ClanState.MAX_SIZE) {
            toInviter(inviter, ClanBook.Note.MESSAGE, "Your clan has reached the maximum clan members limit");
            return;
        }
        if (Logins.usernameToHash(inviter.username()) == invited.usernameHash) {
            toInviter(inviter, ClanBook.Note.MESSAGE, "You can't send an invite to yourself..");
            return;
        }
        Invite invite = new Invite(inviter, invited);
        startTimeout(invite);
        toInviter(inviter, ClanBook.Note.MESSAGE, "You have invited " + invited.username + " to your clan");
        invites.put(invited, invite);
        Items.message(invited, inviter.username() + " has invited you to join clan: [@cla@" + c.name + "@whi@]");
        if (fastrsc.server.npc.NpcAi.inWilderness(invited.x, invited.y)) {
            Items.message(invited, "Type ::clanaccept to accept your invitation");
        } else {
            invited.send(new Outbound.ClanInvitation(inviter.username(), c.name));
        }
    }

    /** {@code startTimeoutCounter} (ClanInvite.java:86-97): a SingleEvent of 60 s with no owner. */
    private void startTimeout(Invite invite) {
        long ticks = (long) Math.ceil((double) world.scaledGameMs(60000) / (double) world.gameTick);
        invite.timeout = new fastrsc.server.event.WorldEvent("Clan Invite", ticks, () -> {
            toInviter(invite, ClanBook.Note.MESSAGE, invite.invited.username + " did not respond to your invitation");
            invites.remove(invite.invited);
            Items.message(invite.invited, "You did not respond to your Clan invite in time");
            toInviter(invite, ClanBook.Note.MESSAGE, invite.invited.username + "'s Clan invitation is no longer active");
        });
        world.events.add(invite.timeout);
    }

    /**
     * {@code ClanInvite.accept} (ClanInvite.java:99-108): one already in a clan keeps the invitation. An inviter that has
     * logged out still holds its clan (ClanManager.java:95-104 unattaches only its {@code playerReference}).
     */
    public void accept(Player p) {
        Invite invite = invites.get(p);
        ClanState.Clan c = invite.inviterGone ? clanAtLogout(invite) : clanOf(invite.inviter);
        if (c != null) {
            if (clanOf(p) != null) {
                return;
            }
            addPlayer(c, p);
        }
        invites.remove(p);
        invite.timeout.stop();
    }

    /**
     * The clan a logged-out inviter held at its logout, while it stands; a clan this world made and the deployment has
     * numbered since is found by the inviter's membership. One gone since, its last member left, is joined by nobody, a
     * deliberate deviation (design §2, U186): upstream's accept adds the invited to the deleted {@code Clan} the
     * inviter's logged-out {@code Player} still points to (ClanInvite.java:99-108, Clan.java:27-51, :76-77), a clan no
     * other player sees, no list holds and no row keeps; and never the clan the inviter is in now.
     */
    private ClanState.Clan clanAtLogout(Invite invite) {
        Integer id = invite.inviterClan;
        if (id == null) {
            return null;
        }
        ClanState.Clan c = state().clan(id);
        return c != null || id > 0 ? c : state().clanOf(invite.inviter.username());
    }

    /** {@code ClanInvite.createClanJoinRequest} (ClanInvite.java:71-84), content's {@code ::joinclan}. */
    public void joinRequest(ClanState.Clan c, Player requestor) {
        if (clanOf(requestor) != null) {
            return;
        }
        if (c.members.size() >= ClanState.MAX_SIZE) {
            Items.message(requestor, "This clan has reached the maximum clan members limit");
            return;
        }
        Items.message(requestor, "You have joined " + c.name);
        addPlayer(c, requestor);
    }

    /**
     * A line about an invitation for its inviter. One that has logged out on another world is told nothing, as upstream's
     * line goes to its logged-out {@code Player} (ClanInvite.java:90-93, :112), which is not the one that may log in again.
     */
    private void toInviter(Invite invite, int kind, String text) {
        if (!invite.inviterGone || invite.inviter.here() != null) {
            toInviter(invite.inviter, kind, text);
        }
    }

    /** A line for the inviter: here as upstream's, or carried to its world. */
    private void toInviter(Inviter i, int kind, String text) {
        if (i.here() != null) {
            note(i.here(), new ClanBook.Note(kind, text));
        } else {
            book.note(i.username(), new ClanBook.Note(kind, text));
        }
    }

    private static void note(Player p, ClanBook.Note line) {
        switch (line.kind()) {
            case ClanBook.Note.BOX -> box(p, false, line.text());
            case ClanBook.Note.BIG_BOX -> box(p, true, line.text());
            default -> Items.message(p, line.text());
        }
    }

    // ---- ClanManager's attach and unattach ----

    /** Where upstream calls {@code Player.setClan}, its caller flags the appearance changed too (Player.java:3639-3642). */
    private void attachTo(Player p, ClanState.Clan c) {
        references.put(p.username.toLowerCase(Locale.ROOT), p);
        pointers.put(p, c.id);
    }

    /** {@code checkAndAttachToClan} at {@code World.registerPlayer} (ClanManager.java:82-93, World.java:683). */
    void attach(Player p) {
        if (!enabled()) {
            return;
        }
        ClanState.Clan c = state().clanOf(p.username);
        if (c != null) {
            attachTo(p, c);
            p.appearanceChanged = true;
            updateGui(c);
            updateSettings(c);
        }
    }

    /** {@code checkAndUnattachFromClan} after the logout's save (ClanManager.java:95-104, PlayerSaveRequest.java:81). */
    void unattach(Player p) {
        for (Invite invite : invites.values()) {
            if (invite.inviter.here() == p && !invite.inviterGone) {
                invite.inviterGone = true;
                invite.inviterClan = pointers.get(p);
            }
        }
        pointers.remove(p);
        shownClan.remove(p);
        shownSettings.remove(p);
        if (!enabled()) {
            return;
        }
        ClanState.Clan c = state().clanOf(p.username);
        if (c != null) {
            references.remove(p.username.toLowerCase(Locale.ROOT), p);
            updateGui(c);
        }
    }

    // ---- ClanBook.Listener: what another world did ----

    @Override
    public void arrived(ClanState.Effect e) {
        ClanState.Clan c = e.clan();
        switch (e.op()) {
            case ClanOp.Create cr -> {}
            case ClanOp.Join j -> {
                messageChat(c, j.username(), elsewhereIcon(j.username(), j.group(), j.preferredIcon()),
                        j.username() + " has joined the clan!");
                updateGui(c);
            }
            case ClanOp.Leave l -> removed(e);
            case ClanOp.Rank r -> {
                if (r.rank() == ClanState.LEADER) {
                    info(c, "@red@Your clan leader has passed the leadership!");
                    info(c, "@yel@" + c.leader.username + " is the new clan leader!");
                } else {
                    ClanState.Member m = c.member(r.username());
                    info(c, r.rank() == ClanState.GENERAL ? "Congratulations! " + m.username + " has been promoted to "
                            + RANK_NAMES[r.rank()] + " rank." : m.username + " has been put back to " + RANK_NAMES[r.rank()] + " rank.");
                }
                updateGui(c);
                Player member = online(c.member(r.username()));
                if (member != null) {
                    sendSetting(c, member);
                }
            }
            case ClanOp.Settings s -> updateSettings(c);
            case ClanOp.Chat ch -> messageChat(c, ch.from(), elsewhereIcon(ch.from(), ch.fromGroup(), ch.fromPreferredIcon()),
                    ch.text());
        }
    }

    /**
     * What this world's players were shown is put right against the clans as they now stand: a pointer, a list or
     * settings that differ sent again, a clan no longer held left. An op the deployment refused (another world's came
     * first) gets the refusal upstream's own check would have given, where upstream has one: a create's box
     * (InterfaceOptionHandler.java:385-403), a rank or settings change's line (:455-462, :476-479). The others upstream
     * passes over without a word (Clan.java:28, :55-57, :84-91).
     */
    @Override
    public void reconciled(List<ClanBook.Refused> refused) {
        for (ClanBook.Refused r : refused) {
            String reason = r.reason();
            if (reason == null) {
                continue;
            }
            switch (r.op()) {
                case ClanOp.Create cr when reason.equals(ClanState.NAME_TAKEN) || reason.equals(ClanState.IN_A_CLAN) -> {
                    Player maker = local(Logins.usernameToHash(cr.leader()));
                    if (maker != null) {
                        box(maker, false, reason);
                    }
                }
                case ClanOp.Rank rk when reason.equals(ClanState.NOT_THE_LEADER) || reason.equals(ClanState.ALREADY_THE_LEADER) -> {
                    Player actor = local(Logins.usernameToHash(rk.actor()));
                    if (actor != null) {
                        Items.message(actor, reason);
                    }
                }
                case ClanOp.Settings s when reason.equals(ClanState.NOT_THE_LEADER) -> {
                    Player actor = local(Logins.usernameToHash(s.actor()));
                    if (actor != null) {
                        Items.message(actor, reason);
                    }
                }
                default -> {}
            }
        }
        // Only a player that is, or was shown to be, a member here can have been shown otherwise.
        java.util.Set<Player> members = java.util.Collections.newSetFromMap(new IdentityHashMap<>());
        members.addAll(pointers.keySet());
        members.addAll(references.values());
        for (Player p : worldList.get()) {
            if (!members.contains(p)) {
                continue;
            }
            ClanState.Clan c = state().clanOf(p.username);
            if (c == null) {
                references.remove(p.username.toLowerCase(Locale.ROOT), p);
                if (pointers.remove(p) != null && !p.unregistering) {
                    sendLeave(p);
                    p.appearanceChanged = true;
                }
                continue;
            }
            attachTo(p, c);
            if (p.unregistering) {
                continue;
            }
            Outbound was = shownClan.get(p);
            Outbound list = clanPacket(c, p);
            if (!list.equals(was)) {
                p.send(list);
            }
            Outbound settingsWere = shownSettings.get(p);
            Outbound settings = settingPacket(c, p);
            if (!settings.equals(settingsWere)) {
                p.send(settings);
            }
        }
    }

    /**
     * {@code updateClanGUI} for a member that came online or went offline on another world, and its settings at a login.
     * An inviter of another world that logs out keeps its clan for its invitations here, as {@link #unattach} keeps one
     * of this world's.
     */
    @Override
    public void elsewhere(String username, boolean online) {
        if (!online) {
            long hash = Logins.usernameToHash(username);
            for (Invite invite : invites.values()) {
                if (invite.inviter.here() == null && !invite.inviterGone && Logins.usernameToHash(invite.inviter.username()) == hash) {
                    invite.inviterGone = true;
                    ClanState.Clan held = state().clanOf(username);
                    invite.inviterClan = held == null ? null : held.id;
                }
            }
        }
        ClanState.Clan c = state().clanOf(username);
        if (c != null) {
            updateGui(c);
            if (online) {
                updateSettings(c);
            }
        }
    }

    @Override
    public void invited(String inviter, int inviterGroup, String invited) {
        Player p = local(Logins.usernameToHash(invited));
        if (p != null) {
            createInvite(new Inviter(inviter, null, inviterGroup), p);
        }
    }

    @Override
    public void noted(String to, ClanBook.Note line) {
        Player p = local(Logins.usernameToHash(to));
        if (p != null) {
            note(p, line);
        }
    }

    // ----

    /** {@code World.getPlayer(hash)}: this world's player in the world list. */
    private Player local(long hash) {
        for (Player p : worldList.get()) {
            if (p.usernameHash == hash) {
                return p;
            }
        }
        return null;
    }

    /**
     * The icon of a member on another world, as {@code getIcon} gives it here (Player.java:3519-3554): from its group and
     * the icon it chose ({@code ::set_icon}), which the op carries, under this world's rank display, as for its own
     * players.
     */
    private int elsewhereIcon(String username, int group, int preferredIcon) {
        Player p = new Player(username, Logins.usernameToHash(username), fastrsc.server.login.SkillTable.of(world.config).count(), 0);
        p.groupId = group;
        p.preferredIcon = preferredIcon;
        return fastrsc.server.view.ViewUpdater.icon(world, p);
    }
}

package fastrsc.server.player;

import fastrsc.server.login.Logins;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import java.util.List;
import java.util.Map;
import java.util.function.Supplier;

/**
 * Friends, ignores and private messages for the custom client: {@code FriendHandler} (FriendHandler.java:29-219),
 * {@code Social} (Social.java), the private message in {@code processMessageQueue} (GameStateUpdater.java:1328-1366),
 * {@code sendFriendList}, {@code sendFriendUpdate} and {@code sendIgnoreList} (ActionSender.java:510-637, :937-953), and
 * the friend updates of a login, a logout and a privacy change. What reaches a player other than the one acting goes
 * through the {@link Backbone}; this class applies what the backbone hands back to this world's players.
 */
public final class Friends implements Notice.Receiver {

    private static final int MAX_FRIENDS = 100;
    private static final int MEMBERS_MAX_FRIENDS = 200;
    /** The global friend's hash (Social.java:152). */
    private static final long GLOBAL = Long.MIN_VALUE;
    /** {@code MessageType.QUEST}. */
    private static final int QUEST = 3;
    /** {@code MessageType.PRIVATE_SEND}. */
    private static final int PRIVATE_SEND = 2;

    private final GameWorld world;
    private final WorldEntry entry;
    private Supplier<List<Player>> worldList;
    private final fastrsc.server.social.FriendIndex<Player> index = new fastrsc.server.social.FriendIndex<>();
    /** Whether each notice's listers are checked against the walk of the world list they stand for: test capability. */
    private boolean checkIndex;
    private Backbone backbone;
    /** Where another world's global chat lines are queued. */
    GlobalChat globalChat;
    /** The clans, told of each login and logout here. */
    Clans clans;

    public Friends(GameWorld world, WorldEntry entry) {
        this.world = world;
        this.entry = entry;
    }

    /**
     * The deployment's socials this world reads and reaches through, and this world's players in world-list order; with
     * {@code checkIndex}, every notice's players are checked against that list.
     */
    public void wire(Backbone b, Supplier<List<Player>> worldList, boolean checkIndex) {
        this.backbone = b;
        this.worldList = worldList;
        this.checkIndex = checkIndex;
        if (clans != null) {
            clans.wire(b, worldList);
        }
    }

    /** {@code p} joined the world list, numbered for the changes it makes to its socials. */
    public void entered(Player p) {
        p.socialsSession = ++world.socialSessions;
        index.entered(p, p.index, p.friends.keySet());
        restoreDelayedIgnores(p);
    }

    /** {@code p} left the world list. */
    public void left(Player p) {
        index.left(p, p.index, p.friends.keySet());
    }

    /** Whether the friend index holds {@code p} at its index, and how many it holds: for the membership check. */
    public boolean indexed(Player p) {
        return index.holdsAt(p, p.index);
    }

    public int indexedCount() {
        return index.count();
    }

    /** The deployment's socials this world reads and reaches through. */
    Backbone backbone() {
        return backbone;
    }

    /** This world's player as other players' socials read it: a view of the player, made once. */
    public Peer peer(Player p) {
        if (p.peer == null) {
            p.peer = makePeer(p);
        }
        return p.peer;
    }

    private Peer makePeer(Player p) {
        return new Peer() {
            @Override
            public long usernameHash() {
                return p.usernameHash;
            }

            @Override
            public String username() {
                return p.username;
            }

            @Override
            public String formerName() {
                return p.formerName;
            }

            @Override
            public int blockPrivate() {
                return p.privacySetting(1);
            }

            @Override
            public boolean friendsWith(long usernameHash) {
                return p.friends.containsKey(usernameHash);
            }

            @Override
            public boolean ignoring(long usernameHash) {
                return p.ignores.contains(usernameHash);
            }

            @Override
            public boolean isMod() {
                return p.isMod();
            }

            @Override
            public boolean hasElevatedPrivileges() {
                return p.hasElevatedPrivileges();
            }

            @Override
            public int icon() {
                return fastrsc.server.view.ViewUpdater.icon(world, p);
            }

            @Override
            public int index() {
                return p.index;
            }

            @Override
            public long[] friendHashes() {
                long[] out = new long[p.friends.size()];
                int i = 0;
                for (long h : p.friends.keySet()) {
                    out[i++] = h;
                }
                return out;
            }

            @Override
            public long[] ignoreHashes() {
                long[] out = new long[p.ignores.size()];
                int i = 0;
                for (long h : p.ignores) {
                    out[i++] = h;
                }
                return out;
            }
        };
    }

    // ---- the packets ----

    /** The friend and ignore packets: 195 add, 167 remove, 132 add ignore, 241 remove ignore, 194 delayed ignore. */
    void handle(Player p, fastrsc.server.protocol.Inbound.Op op, String name) {
        long hash = Logins.usernameToHash(name);
        boolean global = name.equalsIgnoreCase("Global$")
                || (name.equalsIgnoreCase("Global") && !world.config.client().charNameCanEqualGlobal());
        // FriendHandler looks the other player up before it acts (FriendHandler.java:40).
        Peer affected = backbone.online(hash);
        switch (op) {
            case SOCIAL_ADD_FRIEND -> addFriend(p, name, hash, global, affected);
            case SOCIAL_REMOVE_FRIEND -> removeFriend(p, hash, global, affected);
            case SOCIAL_ADD_IGNORE -> addIgnore(p, name, hash);
            case SOCIAL_REMOVE_IGNORE -> {
                removeIgnore(p, hash);
                twins(p, new Notice.SocialChange.IgnoreRemoved(hash));
            }
            case SOCIAL_ADD_DELAYED_IGNORE -> addDelayedIgnore(p, hash);
            default -> throw new IllegalArgumentException("not a friend packet: " + op);
        }
    }

    /** {@code actualFriendListLimit} (FriendHandler.java:23-27): the client's limit, within the world's. */
    private int maxFriends(Player p) {
        return Math.min(p.profile.maxFriends(), world.config.game().memberWorld() ? MEMBERS_MAX_FRIENDS : MAX_FRIENDS);
    }

    /** {@code Social.friendCount}: the global friend counts unless it is blocked (Social.java:94-96). */
    private int friendCount(Player p) {
        return entry.blockGlobalFriend(p) ? p.friends.size() - 1 : p.friends.size();
    }

    private void addFriend(Player p, String name, long hash, boolean global, Peer affected) {
        if (name.isEmpty()) {
            return;
        }
        if (friendCount(p) >= maxFriends(p)) {
            Items.message(p, "Friend list is full");
            sendFriendList(p);
            return;
        }
        var custom = world.config.custom();
        if (global && (custom.wantGlobalChat() || custom.wantGlobalFriend())) {
            int req = world.config.game().globalMessageReadingTotalLevelReq();
            if (p.totalLevel() < req && !p.isPlayerMod()) {
                Items.message(p, "You need at least " + req + " total level to read Global chat. Your total level is " + p.totalLevel() + ".");
            } else {
                addGlobalFriend(p, false);
            }
            return;
        }
        Backbone.Account account = null;
        if (hash > 0L) {
            account = backbone.account(name);
            if (account == null) {
                Items.message(p, "Unable to add friend - unknown player.");
                sendFriendList(p);
                return;
            }
        }
        if (account == null) {
            return;
        }
        listFriend(p, hash, account.username(), account.formerName());
        sendFriendUpdate(p, hash, account.username(), account.formerName());
        if (affected != null) {
            boolean blockAll = affected.blockPrivate() == 2;
            boolean blockNone = affected.blockPrivate() == 0;
            if (!blockAll && affected.friendsWith(p.usernameHash)) {
                backbone.send(hash, new Notice.FriendUpdate(p.usernameHash, p.username, p.formerName));
                sendFriendUpdate(p, hash, account.username(), account.formerName());
            } else if (blockNone && !affected.friendsWith(p.usernameHash)) {
                sendFriendUpdate(p, hash, account.username(), account.formerName());
            }
        }
        twins(p, new Notice.SocialChange.FriendAdded(hash, account.username(), account.formerName()));
    }

    private void listFriend(Player p, long hash, String name, String formerName) {
        if (p.friends.put(hash, name) == null) {
            index.added(p, p.index, hash);
            admit(p, hash);
        }
        world.socialsChanged.accept(p.usernameHash);
        p.friendFormerNames.put(hash, formerName);
    }

    private void removeFriend(Player p, long hash, boolean global, Peer affected) {
        if (global) {
            removeGlobalFriend(p);
            return;
        }
        unlistFriend(p, hash);
        dropped(p, hash);
        // The player's own block-all decides, and the other side's names for it (FriendHandler.java:104-112).
        if (affected != null && p.privacySetting(1) != 2 && affected.friendsWith(p.usernameHash)) {
            backbone.send(hash, new Notice.FriendUpdate(p.usernameHash, null, null));
        }
        twins(p, new Notice.SocialChange.FriendRemoved(hash));
    }

    private void unlistFriend(Player p, long hash) {
        if (p.friends.remove(hash) != null) {
            index.removed(p, p.index, hash);
        }
        world.socialsChanged.accept(p.usernameHash);
        p.friendFormerNames.remove(hash);
    }

    private void removeIgnore(Player p, long hash) {
        p.ignores.remove(hash);
        world.socialsChanged.accept(p.usernameHash);
        if (!p.ignores.contains(hash)) {
            dropDelayedIgnore(p, hash);
        }
    }

    private void addIgnore(Player p, String name, long hash) {
        if (name.isEmpty()) {
            return;
        }
        if (p.ignores.size() >= p.profile.maxIgnore()) {
            Items.message(p, "Ignore list full");
            sendIgnoreList(p);
            return;
        }
        Backbone.Account enemy = null;
        if (hash > 0L) {
            enemy = backbone.account(name);
            if (enemy == null) {
                Items.message(p, "Unable to add name - unknown player.");
                sendIgnoreList(p);
                return;
            }
            if (enemy.groupId() >= 0 && enemy.groupId() <= 3) {
                Items.message(p, "Staff may not be added to ignore list");
                sendIgnoreList(p);
                return;
            }
        }
        if (enemy == null) {
            return;
        }
        // Social.addIgnore appends, so a name ignored twice is listed twice (Social.java:39-42).
        long formerHash = Logins.usernameToHash(enemy.formerName());
        p.ignores.add(hash);
        world.socialsChanged.accept(p.usernameHash);
        p.ignoreFormerHashes.put(hash, formerHash);
        sendIgnoreList(p);
        twins(p, new Notice.SocialChange.IgnoreAdded(hash, formerHash));
    }

    /** The attribute holding the player's waiting delayed ignores, by the ignored name's hash. */
    private static final String DELAYED_IGNORES = "delayed_ignores";
    /** The cache key that keeps them across sessions. */
    private static final String DELAYED_IGNORES_KEPT = fastrsc.server.persist.Socials.DELAYED_IGNORES_KEPT;
    private static final long DELAYED_IGNORE_MS = 150000;

    /** A waiting delayed ignore: its event, how many adds of the name it takes off, and when, in wall time. */
    private static final class DelayedIgnore {
        fastrsc.server.event.GameEvent event;
        int adds;
        long expires;
    }

    @SuppressWarnings("unchecked")
    private static java.util.Map<Long, DelayedIgnore> waiting(Player p) {
        return (java.util.Map<Long, DelayedIgnore>) p.attributes.computeIfAbsent(DELAYED_IGNORES,
                k -> new java.util.TreeMap<Long, DelayedIgnore>());
    }

    /**
     * The waiting delayed ignores into {@code cache}, the row's of the player's last save, at its logout or at a stop, when
     * one waits: a logout or a stop before one runs stores the name ignored, and upstream's store keeps it for good, its
     * event no longer reaching the account (GameDatabase.java:967-977, U251). The next login takes it off once it is due
     * ({@link #restoreDelayedIgnores}). Online they are kept in memory alone, the player's cache changed on no tick
     * upstream's is. A deliberate deviation (design §2, D-delayed-ignore-expires).
     */
    public static void keepDelayedIgnores(Player p, java.util.Map<String, Object> cache) {
        if (!(p.attributes.get(DELAYED_IGNORES) instanceof java.util.Map<?, ?> waiting) || waiting.isEmpty()) {
            return;
        }
        StringBuilder b = new StringBuilder();
        for (var e : waiting.entrySet()) {
            DelayedIgnore d = (DelayedIgnore) e.getValue();
            b.append(b.isEmpty() ? "" : ";").append(e.getKey()).append(':').append(d.expires).append(':').append(d.adds);
        }
        cache.put(DELAYED_IGNORES_KEPT, b.toString());
    }

    /**
     * At admission, before the ignore list is sent: the cache's kept delayed ignores leave it, each one due coming off, one
     * listing for each add it stood for, and one still waiting waiting again, in memory, for what is left of its 150 s
     * (D-delayed-ignore-expires).
     */
    private void restoreDelayedIgnores(Player p) {
        if (!(p.cache.remove(DELAYED_IGNORES_KEPT) instanceof String kept)) {
            return;
        }
        long now = world.wallTime();
        for (String entry : kept.split(";")) {
            String[] f = entry.split(":");
            long hash;
            long expires;
            int adds;
            try {
                hash = Long.parseLong(f[0]);
                expires = Long.parseLong(f[1]);
                adds = Integer.parseInt(f[2]);
            } catch (NumberFormatException | ArrayIndexOutOfBoundsException e) {
                // A value set by hand (::setcache) that is not one of these: nothing waits for it.
                continue;
            }
            if (expires <= now) {
                for (int i = 0; i < adds; i++) {
                    p.ignores.remove(hash);
                }
                world.socialsChanged.accept(p.usernameHash);
            } else if (p.ignores.contains(hash)) {
                DelayedIgnore d = new DelayedIgnore();
                d.adds = adds;
                d.expires = expires;
                waiting(p).put(hash, d);
                arm(p, hash, d, (long) Math.ceil((double) (expires - now) / world.gameTick));
            }
        }
    }

    /**
     * A name no longer listed: its waiting delayed ignore stops, with nothing to take off.
     * A deliberate deviation (design §2, D-delayed-ignore-once).
     */
    private static void dropDelayedIgnore(Player p, long hash) {
        DelayedIgnore d = waiting(p).remove(hash);
        if (d != null) {
            d.event.stop();
        }
    }

    /**
     * 194: ignored at once, and a "Delayed ignore" with no owner 150 s later that takes the name off and sends the list
     * again. It runs once and stops, a second 194 of the name while one waits replaces it, the new one taking off every
     * add of the name it stands for, and a 241 that leaves the name unlisted stops it: one waiting per name listed, at
     * most the ignore list's size. A deliberate deviation (design §2, D-delayed-ignore-once). Once its player has logged
     * out it stops without a run, a deliberate deviation (design §2, U251): its run would reach only that session's
     * dropped lists.
     */
    private void addDelayedIgnore(Player p, long hash) {
        if (p.ignores.size() >= p.profile.maxIgnore()) {
            Items.message(p, "Ignore list full");
            return;
        }
        long expires = world.wallTime() + DELAYED_IGNORE_MS;
        delayIgnore(p, hash, expires, (long) Math.ceil((double) DELAYED_IGNORE_MS / world.gameTick));
        twins(p, new Notice.SocialChange.DelayedIgnoreAdded(hash, expires));
    }

    private void delayIgnore(Player p, long hash, long expires, long ticks) {
        p.ignores.add(hash);
        world.socialsChanged.accept(p.usernameHash);
        p.ignoreFormerHashes.put(hash, 0L);
        sendIgnoreList(p);
        DelayedIgnore d = waiting(p).computeIfAbsent(hash, k -> new DelayedIgnore());
        if (d.event != null) {
            d.event.stop();
        }
        d.adds++;
        d.expires = expires;
        arm(p, hash, d, ticks);
    }

    private void arm(Player p, long hash, DelayedIgnore d, long ticks) {
        d.event = new fastrsc.server.event.GameEvent(null, "Delayed ignore", fastrsc.server.event.GameEvent.Dedup.ALLOW_MULTIPLE, ticks) {
            @Override
            protected void run() {
                stop();
                if (p.removed) {
                    return;
                }
                waiting(p).remove(hash, d);
                for (int i = 0; i < d.adds; i++) {
                    p.ignores.remove(hash);
                }
                world.socialsChanged.accept(p.usernameHash);
                // Each session of the name takes its own listing off at the same wall time.
                sendIgnoreList(p);
            }
        };
        world.events.add(d.event);
    }

    /**
     * {@code Player.addPrivateMessage}: a private message for the player's message queue, at most two waiting
     * (Player.java:2364-2368), and none past baby mode (FriendHandler.java:193-199).
     */
    void queuePrivateMessage(Player p, String message, long friend) {
        if (p.totalLevel() < world.babyModeLevelThreshold.getAsInt()) {
            Items.message(p, "Sorry, but someone we banned for breaking our rules is actively throwing a tantrum right now.");
            Items.message(p, "New accounts are not allowed to speak until they've reached "
                    + world.babyModeLevelThreshold.getAsInt() + " total level during this time.");
            return;
        }
        if (p.privateMessages.size() < 2) {
            p.privateMessages.add(new Player.PrivateMessage(message, friend));
        }
        world.snapshots.add(p.username, "(Private) " + message, world.wallTime());
    }

    /** Whether the player with this hash is online and elevated: a muted player may still message staff (FriendHandler.java:163-164). */
    boolean elevatedOnline(long hash) {
        Peer friend = backbone.online(hash);
        return friend != null && friend.hasElevatedPrivileges();
    }

    /** {@code processMessageQueue}'s private message: one a tick, delivered or refused (GameStateUpdater.java:1331-1366). */
    public void processMessageQueue(Player p) {
        if (p.attributes.remove(BLOCK_PENDING) != null && !(p.attributes.get(BLOCK_TOLD) instanceof Integer told && told == p.privacy[1])) {
            tellPrivateBlock(p, p.index, world.tick());
        }
        Player.PrivateMessage pm = p.privateMessages.poll();
        if (pm == null) {
            return;
        }
        Peer affected = backbone.online(pm.friend());
        if (affected != null) {
            // Sent to the name: each of its sessions, one a realm, tests the message as its own and has it once; the
            // sender is told it went once. A deliberate deviation (design §2, D-pm-every-realm).
            List<Peer> reached = new java.util.ArrayList<>(2);
            Delivery outcome = delivery(p, affected);
            for (Peer session : backbone.sessions(pm.friend())) {
                Delivery d = delivery(p, session);
                if (d == Delivery.DELIVERED) {
                    reached.add(session);
                    outcome = d;
                }
            }
            switch (outcome) {
                case NOT_A_FRIEND -> Items.message(p, "Unable to send message - player not on your friendlist.");
                case DELIVERED -> {
                    p.send(new Outbound.PrivateMessageSent(Logins.hashToUsername(affected.usernameHash()), pm.message()));
                    Notice.PrivateMessage message = new Notice.PrivateMessage(p.usernameHash, p.username,
                            fastrsc.server.view.ViewUpdater.icon(world, p), pm.message(), fastrsc.server.view.ViewUpdater.iconAuthentic(p),
                            world.config.game().worldNumber());
                    for (Peer session : reached) {
                        backbone.sendTo(session, message);
                    }
                    if (world.feed != null && world.onlinePlayer.apply(pm.friend()) instanceof Player here) {
                        world.feed.heardPrivate(here, p.username, Logins.hashToUsername(pm.friend()), pm.message());
                    }
                }
                // A client of 204 or below is told the friend is offline or private; a custom client is not (:1345-1346).
                case BLOCKED -> {
                    if (p.profile.legacyPrivateMessageFeedback()) {
                        offlineOrPrivate(p, pm.friend());
                    }
                }
            }
            world.gameLog(fastrsc.server.persist.GameLogRow.Table.PRIVATE_MESSAGE_LOGS, p, world.onlinePlayer.apply(pm.friend()), p.username, pm.message(),
                    Logins.hashToUsername(pm.friend()));
        } else if (pm.friend() >= 0L && backbone.account(Logins.hashToUsername(pm.friend())) != null) {
            // An account offline: a client of 204 or below is told so, another that the player is unavailable (:1359-1363).
            if (p.profile.legacyPrivateMessageFeedback()) {
                offlineOrPrivate(p, pm.friend());
            } else {
                Items.message(p, "Unable to send message - player unavailable.");
            }
        }
    }

    /** {@code playerServerMessage(PRIVATE_SEND, …)} (GameStateUpdater.java:1346, :1360): the friend offline or private. */
    private static void offlineOrPrivate(Player p, long friend) {
        p.send(new Outbound.ServerMessage(0, PRIVATE_SEND, "@cya@" + Logins.hashToUsername(friend) + " is offline or has privacy mode enabled"));
    }

    /**
     * {@code sendPrivateMessageReceived(player, sender, message, true)} (ActionSender.java:1291-1320), counted like any
     * private message.
     */
    void globalAsPrivate(Player p, Player sender, String message) {
        if (entry.blockGlobalFriend(p)) {
            return;
        }
        int sent = backbone.nextPrivateMessage();
        int world = this.world.config.game().worldNumber();
        p.send(new Outbound.GlobalPrivateMessage(sender.username, fastrsc.server.view.ViewUpdater.icon(this.world, sender),
                fastrsc.server.view.ViewUpdater.iconAuthentic(sender), message, world, sent));
    }

    enum Delivery { NOT_A_FRIEND, DELIVERED, BLOCKED }

    /**
     * Whether a private message from {@code p} reaches {@code to} (GameStateUpdater.java:1339-1343): the sender must have
     * it as a friend unless a player mod; it then arrives when the recipient blocks none, or has the sender as a friend and
     * blocks only non-friends, and does not ignore it; a mod's always arrives.
     */
    static Delivery delivery(Player p, Peer to) {
        boolean blockAll = to.blockPrivate() == 2;
        boolean blockNone = to.blockPrivate() == 0;
        if (!p.friends.containsKey(to.usernameHash()) && !p.isPlayerMod()) {
            return Delivery.NOT_A_FRIEND;
        }
        if (((to.friendsWith(p.usernameHash) && !blockAll) || blockNone) && !to.ignoring(p.usernameHash) || p.isMod()) {
            return Delivery.DELIVERED;
        }
        return Delivery.BLOCKED;
    }

    // ---- the global friend (Social.java:141-204) ----

    /** {@code Social.addGlobalFriend}, which content's {@code Social} calls too (Social.java:141-157). */
    public void addGlobalFriend(Player p, boolean green) {
        if (!world.config.custom().wantGlobalFriend()) {
            return;
        }
        p.cache.put("setting_block_global_friend", false);
        var game = world.config.game();
        if (game.globalMessageReadingTotalLevelReq() == world.globalMessageTotalLevelReq.getAsInt()) {
            quest(p, (green ? "@gre@" : "@whi@") + "You are now able to see & participate in Global chat features!");
        } else {
            quest(p, (green ? "@gre@" : "@whi@") + "You are now able to read \"Global chat\".");
            quest(p, "@whi@When you reach a total level of " + world.globalMessageTotalLevelReq.getAsInt()
                    + ", you will be able to send messages to global chat as well.");
        }
        quest(p, "@whi@Type @gre@::globalchat@whi@ or @gre@::gc@whi@ for more information.");
        admit(p, GLOBAL);
        sendFriendUpdate(p, GLOBAL, "Global$", "");
    }

    /** {@code Social.removeGlobalFriend}. */
    private void removeGlobalFriend(Player p) {
        if (!world.config.custom().wantGlobalFriend()) {
            return;
        }
        p.cache.put("setting_block_global_friend", true);
        quest(p, "@whi@You will no longer see any Global chat.");
        quest(p, "@whi@Add @gre@Global$@whi@ as a friend if this was a mistake.");
        admit(p, GLOBAL);
        sendFriendUpdate(p, GLOBAL, "Global$", "");
    }

    /**
     * {@code Social.messagePlayerTheyJustBecameEligibleForGlobalChat} (Social.java:190-204), after a level that lifts the
     * total past the reading requirement of a player neither muted nor muted from global chat (Skills.java:278-285).
     */
    public void becameEligibleForGlobalChat(Player p) {
        if (Mutes.isMuted(world, p) || Mutes.isGlobalMuted(world, p)) {
            return;
        }
        if (!world.config.custom().wantGlobalFriend()) {
            Items.message(p, "@gre@You have now met the total level requirement to participate in Global chat!");
            Items.message(p, "@whi@Use the @gre@::g@whi@ command to send a message to everyone on the server.");
            return;
        }
        if (world.config.game().globalMessageReadingTotalLevelReq() > 0) {
            addGlobalFriend(p, true);
        } else {
            Items.message(p, "@gre@You have now met the total level requirement to participate in Global chat!");
        }
    }

    private static void quest(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, QUEST, text));
    }

    // ---- the lists ----

    /**
     * {@code sendFriendList} (ActionSender.java:510-573): each friend as its update has it, in hash order, the global friend
     * left out while blocked; one packet up to 204, an update per friend past it, which is the generator's.
     */
    public void sendFriendList(Player p) {
        java.util.Set<Long> shown = shownFriends(p);
        if (p.profile.friendListWhole()) {
            shown.retainAll(p.friends.keySet());
        }
        fill(p, shown);
        p.send(friendList(p));
    }

    /** The lists sent as a client logs in, which holds none before them. */
    public void sendLoginLists(Player p) {
        p.shownFriends = null;
        p.shownIgnores = null;
        sendFriendList(p);
        sendIgnoreList(p);
    }

    /** The friends the client holds, as {@link #sendFriendList} sends them. */
    public Outbound.FriendList friendList(Player p) {
        java.util.Set<Long> held = held(p);
        List<Outbound.FriendUpdate> list = new java.util.ArrayList<>(Math.min(p.friends.size(), held.size()));
        for (Map.Entry<Long, String> e : List.copyOf(p.friends.entrySet())) {
            if (!held.contains(e.getKey())) {
                continue;
            }
            Outbound.FriendUpdate u = friendUpdate(p, e.getKey(), e.getValue(), p.friendFormerNames.getOrDefault(e.getKey(), ""));
            if (u != null) {
                list.add(u);
            }
        }
        return new Outbound.FriendList(list);
    }

    /** {@code sendIgnoreList}: each name and former name from its hash, a former name equal to the name left out. */
    public void sendIgnoreList(Player p) {
        p.shownIgnores = firstIgnores(p);
        p.send(ignoreList(p));
    }

    /** The ignores the client is sent: as many of the first as it holds. */
    public Outbound.IgnoreList ignoreList(Player p) {
        int shown = Math.min(p.ignores.size(), p.profile.maxIgnore());
        List<String> names = new java.util.ArrayList<>(shown);
        List<String> formers = new java.util.ArrayList<>(shown);
        for (int i = 0; i < shown; i++) {
            long hash = p.ignores.get(i);
            String name = Logins.hashToUsername(hash);
            String former = Logins.hashToUsername(p.ignoreFormerHashes.get(hash));
            names.add(name);
            formers.add(former.equalsIgnoreCase(name) ? "" : former);
        }
        return new Outbound.IgnoreList(names, formers);
    }

    /**
     * {@code sendFriendUpdate(player, usernameHash, username, formerName)} (ActionSender.java:597-637): the global friend as
     * online here unless blocked; another as {@code getPlayerOnlineStatus} has it, with this world's name when it shows.
     * A friend online on another world of the deployment, which upstream never reaches (ActionSender.java:620), shows
     * online there (4) with that world's name (design §8); an authentic client would be sent its number,
     * {@code Peer.world().number()}, where upstream sends 99 for this world (ActionSender.java:602-618). On one world
     * that is 0 or 6 with this world's name, where Jagex sent 4, 5 or 6 with "Classic N" (catalogue P8 in
     * docs/authentic-replays.md §8).
     */
    void sendFriendUpdate(Player p, long hash, String username, String formerName) {
        if (!shownFriends(p).contains(hash)) {
            return;
        }
        Outbound.FriendUpdate u = friendUpdate(p, hash, username, formerName);
        if (u != null) {
            p.send(u);
        }
    }

    /**
     * {@code UsernameChange.doChangeUsername}'s socials (UsernameChange.java:46-73): each player online here with the old name
     * as a friend has it moved to the new one, a released name's former name shown with "$", and is sent the change
     * (ActionSender.java:908-914); each ignoring it has its ignore moved to the end under the new name, the old kept as its
     * former, and is sent the change (:920-932). A client before 233 is told in a line too.
     */
    public void renamed(String formerName, String newName, boolean released) {
        long oldHash = Logins.usernameToHash(formerName);
        long newHash = Logins.usernameToHash(newName);
        for (Player other : worldList.get()) {
            if (other.ordered != null) {
                other.ordered.socials.renamed(formerName, newName, oldHash, newHash, released);
            }
            if (other.friends.containsKey(oldHash)) {
                boolean held = shownFriends(other).contains(oldHash);
                other.friends.remove(oldHash);
                index.removed(other, other.index, oldHash);
                other.friendFormerNames.remove(oldHash);
                if (other.friends.put(newHash, newName) == null) {
                    index.added(other, other.index, newHash);
                }
                world.socialsChanged.accept(other.usernameHash);
                other.friendFormerNames.put(newHash, released ? "$" + formerName : formerName);
                Outbound.FriendUpdate u = friendUpdate(other, newHash, newName, formerName);
                // sendFriendUpdate's name-change form (ActionSender.java:600-635): the former name tested with its case, the
                // status's lowest bit set.
                if (held && renameHeld(other, oldHash, newHash)) {
                    other.send(new Outbound.FriendUpdate(u.name(), formerName.equals(newName) ? "" : formerName, u.onlineStatus() | 1,
                            u.worldName(), u.worldNumber()));
                } else if (held) {
                    sendFriendList(other);
                }
                if (other.clientVersion < 233) {
                    Items.message(other, "@whi@Your friend @red@\"" + formerName + "\"@whi@ was renamed to @cya@\"" + newName + "\"");
                }
            }
            if (other.ignores.contains(oldHash)) {
                boolean held = shownIgnores(other).contains(oldHash);
                other.ignores.remove(Long.valueOf(oldHash));
                other.ignores.add(newHash);
                world.socialsChanged.accept(other.usernameHash);
                other.ignoreFormerHashes.put(newHash, oldHash);
                String name = Logins.hashToUsername(newHash);
                String former = Logins.hashToUsername(oldHash);
                if (held) {
                    if (other.profile.friendRenames() && other.shownIgnores.add(newHash)) {
                        other.shownIgnores.remove(oldHash);
                    }
                    other.send(new Outbound.IgnoreRenamed(name, former, true));
                }
                if (other.clientVersion < 233) {
                    Items.message(other, "@red@\"" + former + "\"@whi@ on your ignore list was renamed to @red@\"" + name + "\"");
                }
            }
        }
        if (checkIndex) {
            checkListers(oldHash, index.of(oldHash));
            checkListers(newHash, index.of(newHash));
        }
    }

    /** The update {@link #sendFriendUpdate} sends; null for the global friend while it is blocked. */
    private Outbound.FriendUpdate friendUpdate(Player p, long hash, String username, String formerName) {
        int status = 0;
        String worldName = "";
        int worldNumber = 0;
        if (hash == GLOBAL && world.config.custom().wantGlobalFriend()) {
            if (entry.blockGlobalFriend(p)) {
                return null;
            }
            status = 6;
            username = "Global$";
        } else {
            Peer other = backbone.online(hash);
            if (other != null) {
                status = onlineStatus(p, other);
            }
            if (status != 0 && other.world() != null) {
                status = 4;
                worldName = other.world().name();
                worldNumber = other.world().number();
            }
        }
        if ((status & 4) != 0 && worldName.isEmpty()) {
            worldName = world.config.game().serverName();
        }
        String former = formerName.equalsIgnoreCase(username) ? "" : formerName;
        return new Outbound.FriendUpdate(username, former, status, worldName, worldNumber);
    }

    /** {@code getPlayerOnlineStatus} (ActionSender.java:575-590): online and on this world, 4 and 2, or 0. */
    static int onlineStatus(Player viewer, Peer other) {
        boolean blockAll = other.blockPrivate() == 2;
        boolean blockNone = other.blockPrivate() == 0;
        return blockNone || (other.friendsWith(viewer.usernameHash) && !blockAll) || viewer.isMod() ? 6 : 0;
    }

    // ---- what a login, a logout and a privacy change tell others ----

    /** {@code World.registerPlayer}: every player alerted of the login, the new one among them (World.java:680-682). */
    public void loggedIn(Player p) {
        backbone.publish(new Notice.LoggedIn(p.usernameHash));
        if (clans != null) {
            clans.attach(p);
        }
    }

    /** {@code PlayerSaveRequest.updateFriendsLists}, once the player is out of the world list (PlayerSaveRequest.java:75-79). */
    public void loggedOut(Player p) {
        backbone.publish(new Notice.LoggedOut(p.usernameHash, p.username, p.formerName));
        if (clans != null) {
            clans.unattach(p);
        }
    }

    /** The attributes holding the tick of the player's last private-block notice and its value, and a change since. */
    private static final String BLOCK_TOLD_TICK = "private_block_told_tick";
    private static final String BLOCK_TOLD = "private_block_told";
    private static final String BLOCK_PENDING = "private_block_pending";

    /**
     * A private-block change's friend updates; {@code index} the player's as it stands. The first change in a tick is told
     * at once; one more in the same tick waits for the player's message pass, which tells the setting it then has if it is
     * not the one told. A deliberate deviation (design §2, D-privacy-notices).
     */
    public void privateBlockChanged(Player p, int index) {
        long tick = world.tick();
        if (p.attributes.get(BLOCK_TOLD_TICK) instanceof Long told && told == tick) {
            p.attributes.put(BLOCK_PENDING, true);
            return;
        }
        tellPrivateBlock(p, index, tick);
    }

    private void tellPrivateBlock(Player p, int index, long tick) {
        p.attributes.put(BLOCK_TOLD_TICK, tick);
        p.attributes.put(BLOCK_TOLD, p.privacy[1]);
        backbone.publish(new Notice.PrivateBlockChanged(p.usernameHash, p.username, p.formerName, index));
    }

    // ---- Notice.Receiver ----

    @Override
    public void everyone(Notice n) {
        if (n instanceof Notice.GlobalMessage g) {
            globalChat.arrived(g);
            return;
        }
        long about;
        switch (n) {
            case Notice.LoggedIn li -> about = li.usernameHash();
            case Notice.LoggedOut lo -> about = lo.usernameHash();
            case Notice.PrivateBlockChanged pc -> about = pc.usernameHash();
            default -> {
                for (Player other : worldList.get()) {
                    apply(other, n, null);
                }
                return;
            }
        }
        // Applying a notice only queues packets, so who is online stands while it runs: the subject is looked up once.
        Peer subject = null;
        if (n instanceof Notice.LoggedIn) {
            subject = backbone.online(about);
            // alerted() reads the subject before the player it alerts, so the walk's first player throws on none.
            if (subject == null && index.count() > 0) {
                throw new NullPointerException("the login's subject " + about + " is online nowhere");
            }
        }
        // Each case tests the player's friends first, so only the players who list the subject can be reached; each
        // gets its own packet, so visiting them in world-list order sends what the walk of the whole list sent.
        fastrsc.server.social.FriendIndex.Listers<Player> listers = index.of(about);
        if (checkIndex) {
            checkListers(about, listers);
        }
        for (int i = 0; i < listers.size(); i++) {
            apply(listers.get(i), n, subject);
        }
    }

    /** The listers are the world list's players with {@code about} as a friend, in its order. */
    private void checkListers(long about, fastrsc.server.social.FriendIndex.Listers<Player> listers) {
        int i = 0;
        for (Player other : worldList.get()) {
            if (other.friends.containsKey(about)) {
                if (i >= listers.size() || listers.get(i) != other) {
                    throw new IllegalStateException("the friend index of " + about + " lacks " + other.username + " at " + i);
                }
                i++;
            }
        }
        if (i != listers.size()) {
            throw new IllegalStateException("the friend index of " + about + " holds " + listers.size() + " players, the list " + i);
        }
    }

    /** A notice for the player with the hash, if it is online here. */
    @Override
    public void one(long to, Notice n) {
        Player other = world.onlinePlayer.apply(to);
        if (other != null) {
            apply(other, n, n instanceof Notice.LoggedIn li ? backbone.online(li.usernameHash()) : null);
        }
    }

    /** {@code subject}: for a login, its player as {@link Backbone#online} reads it. */
    private void apply(Player other, Notice n, Peer subject) {
        switch (n) {
            case Notice.LoggedIn li -> alertOfLogin(other, subject);
            case Notice.LoggedOut lo -> {
                if (other.friends.containsKey(lo.usernameHash())) {
                    sendFriendUpdate(other, lo.usernameHash(), lo.username(), lo.formerName());
                }
            }
            case Notice.PrivateBlockChanged pc -> {
                if (other.friends.containsKey(pc.usernameHash()) && other.index != pc.index()) {
                    sendFriendUpdate(other, pc.usernameHash(), pc.username(), pc.formerName());
                }
            }
            case Notice.FriendUpdate fu -> {
                // A remove names the friend as the other side's own list does (FriendHandler.java:108-110).
                String name = fu.name() != null ? fu.name() : other.friends.get(fu.about());
                String former = fu.name() != null ? fu.formerName() : other.friendFormerNames.get(fu.about());
                sendFriendUpdate(other, fu.about(), name, former);
            }
            case Notice.PrivateMessage pm -> {
                int sent = backbone.nextPrivateMessage();
                other.send(new Outbound.PrivateMessage(pm.fromName(), pm.fromName(), pm.fromIcon(), pm.fromIconAuthentic(), pm.message(),
                        pm.fromWorld(), sent));
            }
            case Notice.GlobalMessage g -> throw new IllegalStateException("a global chat line is queued once, not per player");
            case Notice.Socials t -> twinChanged(other, t.change());
        }
    }

    // ---- the name's sessions in the other realms (D-socials-every-realm) ----

    /**
     * A login of the name is about to read its socials, on a world whose bus keeps them: each change to them this world
     * applies from now is kept for its join ({@link #joined}). A deliberate deviation (design §2, D-socials-every-realm).
     */
    public static void keep(GameWorld world, Backbone backbone, long hash) {
        if (backbone == null || backbone.readThrough().isEmpty()) {
            return;
        }
        world.keeping.putIfAbsent(hash, new fastrsc.server.social.Keeping(world.wallTime()));
    }

    /** The login of the name let go before its join. */
    public static void notJoining(GameWorld world, long hash) {
        if (!world.keeping.isEmpty()) {
            world.keeping.remove(hash);
        }
    }

    /** The logins kept past {@link fastrsc.server.social.Keeping#KEEPING_MS}: not coming. */
    public static void sweepKeeping(GameWorld world) {
        if (world.keeping.isEmpty()) {
            return;
        }
        long now = world.wallTime();
        world.keeping.values().removeIf(k -> now - k.sinceMs >= fastrsc.server.social.Keeping.KEEPING_MS);
    }

    /**
     * {@code p} has joined: the changes to its socials kept since its claim read them that they do not hold, made now, in
     * the bus's order. A deliberate deviation (design §2, D-socials-every-realm).
     */
    public void joined(Player p) {
        if (world.keeping.isEmpty()) {
            return;
        }
        fastrsc.server.social.Keeping k = world.keeping.remove(p.usernameHash);
        if (k != null) {
            for (fastrsc.server.social.Keeping.Kept c : k.changes) {
                changedElsewhere(p, c.at(), c.change());
            }
        }
    }

    /**
     * A change to the name's socials at {@code at} on the bus, which {@code session} of this world's made, null for another
     * world's: kept for a login of the name here, and made by its player here where its own session did not make it
     * already. A deliberate deviation (design §2, D-socials-every-realm).
     */
    @Override
    public void social(long hash, long at, Long session, Notice.SocialChange change) {
        fastrsc.server.social.Keeping k = world.keeping.get(hash);
        if (k != null) {
            k.changes.add(new fastrsc.server.social.Keeping.Kept(at, change));
        }
        Player p = world.onlinePlayer.apply(hash);
        if (p == null) {
            return;
        }
        if (session == null || session != p.socialsSession) {
            changedElsewhere(p, at, change);
            return;
        }
        fastrsc.server.social.Ordered o = p.ordered;
        if (o != null && at > o.at) {
            o.socials.apply(change, world.wallTime());
            o.at = at;
        }
    }

    /** Another session's change at {@code at}, made by {@code p} unless its socials hold it already. */
    private void changedElsewhere(Player p, long at, Notice.SocialChange change) {
        fastrsc.server.social.Ordered o = p.ordered;
        if (o != null) {
            if (at <= o.at) {
                return;
            }
            o.socials.apply(change, world.wallTime());
            o.at = at;
        }
        twinChanged(p, change);
    }

    /**
     * The bus lost changes this world had yet to read: no player here stores its socials again, the bus keeping every
     * change for its next login. A deliberate deviation (design §2, D-socials-every-realm).
     */
    @Override
    public void socialsLost() {
        world.log("the bus lost changes to the socials of this world's players: none of them stores its socials again");
        world.keeping.clear();
        for (Player p : worldList.get()) {
            p.ordered = null;
        }
    }

    /**
     * A change {@code p} made to its socials, to every world, the name's sessions in the other realms making it; its own
     * socials as the bus orders them make it once it comes back. It is saved with the player.
     */
    private void twins(Player p, Notice.SocialChange change) {
        if (!backbone.twins(p.usernameHash, p.socialsSession, change) && p.ordered != null) {
            p.ordered.socials.apply(change, world.wallTime());
        }
    }

    /** {@code p}'s privacy setting {@code setting} changed, which every session of the name has. */
    public void privacyChanged(Player p, int setting, int value) {
        twins(p, new Notice.SocialChange.PrivacyChanged(setting, value));
    }

    /**
     * A change the name's session in another realm made, made here too, without its limits or lines: what the player's
     * own packet would have done to its lists, its client sent them, and each other player told as that session's world
     * tells those that see it there. A deliberate deviation (design §2, D-socials-every-realm).
     */
    private void twinChanged(Player p, Notice.SocialChange change) {
        switch (change) {
            case Notice.SocialChange.FriendAdded f -> {
                listFriend(p, f.hash(), f.name(), f.formerName());
                sendFriendUpdate(p, f.hash(), f.name(), f.formerName());
                Peer affected = backbone.online(f.hash());
                if (affected != null && affected.blockPrivate() != 2 && affected.friendsWith(p.usernameHash)) {
                    backbone.send(f.hash(), new Notice.FriendUpdate(p.usernameHash, p.username, p.formerName));
                }
            }
            case Notice.SocialChange.FriendRemoved f -> {
                Peer affected = backbone.online(f.hash());
                unlistFriend(p, f.hash());
                // A client before 205 takes the whole list in place of its own; a later one has no packet that unlists.
                sendFriendList(p);
                if (affected != null && p.privacySetting(1) != 2 && affected.friendsWith(p.usernameHash)) {
                    backbone.send(f.hash(), new Notice.FriendUpdate(p.usernameHash, null, null));
                }
            }
            case Notice.SocialChange.IgnoreAdded g -> {
                p.ignores.add(g.hash());
                world.socialsChanged.accept(p.usernameHash);
                p.ignoreFormerHashes.put(g.hash(), g.formerHash());
                sendIgnoreList(p);
            }
            case Notice.SocialChange.DelayedIgnoreAdded g ->
                    delayIgnore(p, g.hash(), g.expires(), Math.max(1, (long) Math.ceil((double) (g.expires() - world.wallTime()) / world.gameTick)));
            case Notice.SocialChange.IgnoreRemoved g -> {
                removeIgnore(p, g.hash());
                sendIgnoreList(p);
            }
            case Notice.SocialChange.PrivacyChanged c -> entry.twinPrivacy(p, c.setting(), c.value());
        }
    }

    /** {@code Social.alertOfLogin} (Social.java:121-133), for {@code other} as the one alerted. */
    private void alertOfLogin(Player other, Peer p) {
        if (alerted(other, p)) {
            sendFriendUpdate(other, p.usernameHash(), p.username(), p.formerName());
        }
    }

    /** Whether {@code other} hears of {@code p}'s login: a friend of it that {@code p} does not hide from (Social.java:126-128). */
    static boolean alerted(Player other, Peer p) {
        boolean blockAll = p.blockPrivate() == 2;
        boolean blockNone = p.blockPrivate() == 0;
        return other.friends.containsKey(p.usernameHash()) && (blockNone || p.friendsWith(other.usernameHash) && !blockAll);
    }

    // ---- what the client holds ----

    /**
     * The friends {@code p}'s client holds, by hash, never more than its profile's {@code maxFriends}. Its login's list is
     * the first in the stored order that fit; a later list keeps those it holds, only those still stored where it takes
     * the list in place of its own, and fills the room with the first it lacks. A friend stored past them stays stored and
     * comes back on a client that holds it; no update about it is sent, which the client would add to its list.
     * A deliberate deviation (design §2, U259).
     */
    private static java.util.TreeSet<Long> shownFriends(Player p) {
        if (p.shownFriends == null) {
            p.shownFriends = held(p);
        }
        return p.shownFriends;
    }

    /** {@link #shownFriends}, or before the client's first list, the friends it would be sent. */
    private static java.util.TreeSet<Long> held(Player p) {
        if (p.shownFriends != null) {
            return p.shownFriends;
        }
        java.util.TreeSet<Long> first = new java.util.TreeSet<>();
        fill(p, first);
        return first;
    }

    /** The stored friends {@code shown} lacks, in the stored order, added while it has room: those added. */
    private static List<Long> fill(Player p, java.util.Set<Long> shown) {
        List<Long> added = new java.util.ArrayList<>();
        for (long hash : p.friends.keySet()) {
            if (shown.size() >= p.profile.maxFriends()) {
                break;
            }
            if (shown.add(hash)) {
                added.add(hash);
            }
        }
        return added;
    }

    /** A friend newly stored, held when the client's list has room. */
    private static void admit(Player p, long hash) {
        java.util.Set<Long> shown = shownFriends(p);
        if (shown.size() < p.profile.maxFriends()) {
            shown.add(hash);
        }
    }

    /**
     * The client dropped {@code hash} from its list itself, as every client does before it asks for the remove. Its room
     * goes to the first stored friend it lacks: by the whole list where it takes one in place of its own, else by that
     * friend's update, which it adds at its list's end.
     */
    private void dropped(Player p, long hash) {
        java.util.Set<Long> shown = shownFriends(p);
        if (!shown.remove(hash)) {
            return;
        }
        if (p.profile.friendListWhole()) {
            for (long stored : p.friends.keySet()) {
                if (!shown.contains(stored)) {
                    sendFriendList(p);
                    return;
                }
            }
            return;
        }
        for (long added : fill(p, shown)) {
            sendFriendUpdate(p, added, p.friends.get(added), p.friendFormerNames.getOrDefault(added, ""));
        }
    }

    /**
     * A held friend renamed, the client then holding the new name: whether its rename is sent. A client that applies a
     * rename itself holds it in the old one's place; another adds it and keeps the old one until its next whole list, so
     * with no room left it is sent the whole list, the new name in the old one's place, instead of the rename.
     */
    private static boolean renameHeld(Player p, long oldHash, long newHash) {
        java.util.Set<Long> shown = shownFriends(p);
        if (p.profile.friendRenames()) {
            if (shown.add(newHash)) {
                shown.remove(oldHash);
            }
            return true;
        }
        if (shown.contains(newHash) || shown.size() < p.profile.maxFriends()) {
            shown.add(newHash);
            return true;
        }
        shown.remove(oldHash);
        shown.add(newHash);
        return false;
    }

    /**
     * The ignores the client holds, by hash: those of its last list, as many of the first as its profile's
     * {@code maxIgnore}, with the renames it applied; before its first list, those it would be sent. An ignore stored
     * past them stays stored and ignored, and its rename is not sent.
     */
    private static java.util.TreeSet<Long> shownIgnores(Player p) {
        if (p.shownIgnores == null) {
            p.shownIgnores = firstIgnores(p);
        }
        return p.shownIgnores;
    }

    private static java.util.TreeSet<Long> firstIgnores(Player p) {
        java.util.TreeSet<Long> first = new java.util.TreeSet<>();
        int shown = Math.min(p.ignores.size(), p.profile.maxIgnore());
        for (int i = 0; i < shown; i++) {
            first.add(p.ignores.get(i));
        }
        return first;
    }
}

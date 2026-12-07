package fastrsc.server.player;

import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.social.Notice;
import java.util.ArrayDeque;
import java.util.List;

/**
 * Global chat on a world with the global friend: a private message to {@code Global$}
 * ({@code FriendHandler}'s {@code SOCIAL_SEND_PRIVATE_MESSAGE}, reference FriendHandler.java:161-206),
 * queued and delivered in the global-message phase ({@code World.processGlobalMessageQueue}, reference
 * World.java:1081-1112) as a QUEST line to everyone who reads global chat, or a private message from
 * {@code Global$<sender>} to one with {@code private_message_global}. A recipient who blocks all private messages
 * does not get it. A private message to a player goes to {@link Friends}.
 *
 * <p>Global chat is the whole deployment's (design §8): a line queued here goes to every other world through the
 * backbone, and one from another world is queued at this world's tick boundary, ahead of what this tick's packets queue,
 * then shown in the global-message phase as a line of this world's would be. A world without the global friend neither
 * sends nor shows one.
 */
public final class GlobalChat {

    /** {@code ServerConfiguration.MESSAGE_PREFIX} (ServerConfiguration.java:34). */
    private static final String MESSAGE_PREFIX = "@gre@System message:@whi@ ";

    /**
     * A queued line: its sender, this world's player, or for another world's line one standing in for it, and whether
     * that world is of another realm.
     */
    record GlobalMessage(Player sender, String message, boolean elsewhere, boolean otherRealm) {}

    private final GameWorld world;
    private final WorldEntry entry;
    private final Chat chat;
    private final ArrayDeque<GlobalMessage> queue = new ArrayDeque<>();

    private final Friends friends;

    GlobalChat(GameWorld world, WorldEntry entry, Chat chat, Friends friends) {
        this.world = world;
        this.entry = entry;
        this.chat = chat;
        this.friends = friends;
    }

    /** {@code FriendHandler.process}'s private message to {@code friendName}, its line deciphered by the parser. */
    void privateMessage(Player p, String friendName, String encoded) {
        if (p.inBounds(190, 720, 240, 770) && !p.isMod()) {
            Items.message(p, "@cya@Once you finish the tutorial, this lets you send messages to your friends");
            return;
        }
        if (Mutes.isMuted(world, p) && !friends.elevatedOnline(fastrsc.server.login.Logins.usernameToHash(friendName))) {
            if (!Mutes.isShadowMuted(p)) {
                long expires = Mutes.muteExpires(p);
                Items.message(p, "You have been " + (expires == -1 ? "permanently" : "temporarily") + " muted.");
                if (expires != -1) {
                    Items.message(p, "This mute will expire in " + (int) ((expires - world.wallTime()) / 60000) + " minutes.");
                    Items.message(p, "To prevent further mutes please read the rules");
                }
            }
            return;
        }
        boolean global = (friendName.toLowerCase().startsWith("global$") || friendName.equalsIgnoreCase("global"))
                && world.config.custom().wantGlobalFriend();
        // FriendHandler.java:178-184, a speaker of tongues' draws on its tongues stream (reference FriendHandler.java:187).
        String filtered = chat.filter(p, encoded, global ? "global chat" : friendName + "'s private messages");
        String message = p.speakTongues ? Chat.speakTongues(filtered, world.streams.stream(Chat.TONGUES, p.usernameHash))
                : Chat.upperCaseAllFirst(Chat.stripBadCharacters(filtered));
        if (!global) {
            friends.queuePrivateMessage(p, message, fastrsc.server.login.Logins.usernameToHash(friendName));
            return;
        }
        if (eligible(p)) {
            add(p, message);
            world.snapshots.add(p.username, "(Global) " + message, world.wallTime());
        }
    }

    /**
     * {@code World.addGlobalMessage(new GlobalMessage(p, message))}: queued for this world's phase, and sent to every
     * other world's. Content's {@code ::g} queues through here too (RegularPlayer.java:668-673).
     */
    public void add(Player p, String line) {
        // Content's ::g text too: a client types no longer line (D-chat-line-length).
        String message = Chat.clientLine(line);
        queue.add(new GlobalMessage(p, message, false, false));
        friends.backbone().elsewhere(new Notice.GlobalMessage(Notice.Channel.GLOBAL, p.usernameHash, p.username, p.groupId,
                p.preferredIcon, message, false));
    }

    /**
     * Another world's line, at this world's tick boundary: its sender stands in as a player of its name, hash, group and
     * chosen icon, which is all the phase reads of a sender.
     */
    void arrived(Notice.GlobalMessage m) {
        if (!world.config.custom().wantGlobalFriend()) {
            return;
        }
        Player sender = new Player(m.fromName(), m.from(), fastrsc.server.login.SkillTable.of(world.config).count(), 0);
        sender.groupId = m.fromGroup();
        sender.preferredIcon = m.fromPreferredIcon();
        queue.add(new GlobalMessage(sender, Chat.clientLine(m.message()), true, m.otherRealm()));
    }

    /** {@code Player.isElligibleToGlobalChat} (reference Player.java:4485-4541), content's {@code ::g}'s too. */
    public boolean eligible(Player p) {
        if (Mutes.isMuted(world, p)) {
            if (!Mutes.isShadowMuted(p)) {
                long delay = Mutes.muteExpires(p);
                Items.message(p, MESSAGE_PREFIX + "You are " + (delay == -1 ? "permanently muted"
                        : "temporarily muted for " + (int) ((delay - world.wallTime()) / 60000) + " minutes") + ".");
            }
            return false;
        }
        if (Mutes.isGlobalMuted(world, p)) {
            long g = p.flags.globalMute();
            if (!Mutes.isShadowMuted(p)) {
                Items.message(p, MESSAGE_PREFIX + "You are " + (g == -1 ? "permanently muted"
                        : "temporarily muted for " + (int) ((g - world.wallTime()) / 1000 / 60) + " minutes") + " from global chat.");
            }
            return false;
        }
        long sayDelay = 0;
        if (p.cache.containsKey("say_delay")) {
            sayDelay = CacheRead.getLong(p, "say_delay");
        }
        long waitTime = p.isPlayerMod() ? 0 : world.globalMessageCooldown.getAsInt();
        if (world.wallTime() - sayDelay < waitTime) {
            Items.message(p, MESSAGE_PREFIX + "You can only send a message to global every " + (waitTime / 1000) + " seconds");
            return false;
        }
        int required = world.globalMessageTotalLevelReq.getAsInt();
        if (p.totalLevel() < required && !p.isPlayerMod()) {
            Items.message(p, "You can only send a message to global chat if you have at least " + required + " total level.");
            Items.message(p, "Type @gre@::globalchat@whi@ or @gre@::gc@whi@ for more information.");
            return false;
        }
        if (p.inBounds(190, 720, 240, 770) && !p.isMod()) {
            Items.message(p, "@cya@Once you finish the tutorial, this lets you send messages to everyone on the server");
            return false;
        }
        if (p.totalLevel() < world.babyModeLevelThreshold.getAsInt()) {
            Items.message(p, "Sorry, but someone we banned for breaking our rules is actively throwing a tantrum right now.");
            Items.message(p, "New accounts are not allowed to speak until they've reached " + world.babyModeLevelThreshold.getAsInt()
                    + " total level during this time.");
            return false;
        }
        if (world.config.custom().wantGlobalRulesAgreement() && !p.cache.containsKey("accepted_global_rules") && !p.isPlayerMod()) {
            Items.message(p, "@cya@You must agree to the global chat rules before using global chat");
            Items.message(p, "@cya@Use the ::globalrules command to view them.");
            return false;
        }
        p.cache.put("say_delay", world.wallTime());
        return true;
    }

    /** The lines queued for the phase, for the tests. */
    java.util.Queue<GlobalMessage> queued() {
        return queue;
    }

    /** {@code World.processGlobalMessageQueue}: each message, then every player in world-list order. */
    public void process(List<Player> players) {
        for (GlobalMessage gm; (gm = queue.poll()) != null; ) {
            Quest quest = new Quest(gm);
            for (Player p : players) {
                // A player with private_message_global reads global chat as private messages (World.java:1089-1104).
                boolean asPrivate = reader(p).asPrivate;
                if (gm.elsewhere() && !gm.otherRealm() && p.usernameHash == gm.sender().usernameHash) {
                    // The sender, hopped here since it sent the line: its own world showed it the line already. The
                    // name's session in another realm is another player, who reads the line as anyone does:
                    // a deliberate deviation (design §2, D-pm-every-realm).
                    continue;
                }
                if (p == gm.sender()) {
                    world.gameLog(fastrsc.server.persist.GameLogRow.Table.PRIVATE_MESSAGE_LOGS, p, null, p.username, gm.message(), "Global$");
                    if (asPrivate) {
                        p.send(new Outbound.PrivateMessageSent("Global$", gm.message()));
                    } else {
                        p.send(quest.packet(p), quest.kept);
                    }
                } else if (!entry.blockGlobalFriend(p)) {
                    // PRIVACY_BLOCK_PRIVATE_MESSAGES: none or non-friends reads it, all does not.
                    boolean reads = p.privacySetting(1) == 0 || p.privacySetting(1) == 1;
                    if (reads && !p.ignores.contains(gm.sender().usernameHash) || gm.sender().isMod()) {
                        if (asPrivate) {
                            friends.globalAsPrivate(p, gm.sender(), gm.message());
                        } else {
                            p.send(quest.packet(p), quest.kept);
                        }
                        if (world.feed != null) {
                            world.feed.heardGlobal(p, gm.sender().username, gm.message());
                        }
                    }
                }
            }
        }
    }

    /**
     * A reader's global chat settings as its cache held them at {@code writes}: a world's every line is read by its
     * every player, so each reads its cache once a change, not once a line.
     */
    public static final class Reader {
        private long writes = -1;
        boolean asPrivate;
        private String colour;
        /** Times the cache was read, for the tests. */
        int reads;
    }

    static Reader reader(Player p) {
        Reader r = p.globalReader;
        if (r == null) {
            r = new Reader();
            p.globalReader = r;
        }
        long w = p.cache.writes();
        if (r.writes != w) {
            r.writes = w;
            r.asPrivate = p.cache.containsKey("private_message_global");
            r.colour = null;
            r.reads++;
        }
        return r;
    }

    /** The reader's line colour; a colour of another type throws each time, as upstream's does (World.java:1118-1119). */
    static String colour(Player to) {
        Reader r = reader(to);
        if (r.colour == null) {
            r.colour = to.cache.containsKey("global_message_color") ? CacheRead.getString(to, "global_message_color") : "@cya@";
        }
        return r.colour;
    }

    /**
     * {@code World.formatGlobalQuestMessage} (reference World.java:1142-1177) of one message for each of its readers: the
     * line depends on the reader only through its colour, so the message's codes are stripped once and a line is made
     * once a colour, not once a reader.
     */
    static final class Quest {
        private static final java.util.regex.Pattern CODES = java.util.regex.Pattern.compile("~...~");
        private final GlobalMessage gm;
        private String body;
        private String lastColour;
        private String lastLine;
        /** Lines made, for the tests. */
        int made;
        private String packetLine;
        private Outbound.ServerMessage packet;
        /** Each line's payload as each client generator writes it, written once, not once a reader. */
        final fastrsc.server.protocol.Outbox.Kept kept = new fastrsc.server.protocol.Outbox.Kept();

        Quest(GlobalMessage gm) {
            this.gm = gm;
        }

        String line(Player to) {
            // A colour of another type throws out of the tick's global message pass, as upstream's does (World.java:1118-1119).
            String colour = colour(to);
            if (colour.equals(lastColour)) {
                return lastLine;
            }
            if (body == null) {
                body = CODES.matcher(gm.message()).replaceAll("");
            }
            StringBuilder s = new StringBuilder(colour).append("Global$");
            int group = gm.sender().groupId;
            String prefix = switch (group) {
                case 0, 1 -> "Admin";
                case 2, 3 -> "Mod";
                case 5, 7 -> "Event";
                case 8 -> "Pmod";
                default -> "";
            };
            if (!prefix.isEmpty()) {
                s.append("@ora@[").append(group == 8 ? "@whi@" : "@yel@").append(prefix).append("@ora@]");
            } else {
                s.append("@ora@");
            }
            s.append("[@gre@").append(gm.sender().username).append("@ora@]: ").append(colour);
            lastColour = colour;
            made++;
            lastLine = s.append(body).toString();
            return lastLine;
        }

        /** The QUEST message of {@link #line} for {@code to}. */
        Outbound.ServerMessage packet(Player to) {
            String line = line(to);
            if (line != packetLine) {
                packetLine = line;
                packet = new Outbound.ServerMessage(0, 3, line);
            }
            return packet;
        }
    }

}

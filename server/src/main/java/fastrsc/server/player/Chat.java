package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import java.util.Map;
import java.util.TreeMap;

/**
 * {@code ChatHandler} (handlers/ChatHandler.java): a player's public chat, filtered and cased, set as
 * its chat message for the view to carry in this tick's appearance updates. Mutes, tutorial island and
 * baby mode leave the line unfiltered and mark it muted, which only elevated players see. Its filter and casing are
 * content's too ({@code MessageFilter.filter}, {@code DataConversions}).
 */
public final class Chat {

    /** {@code DataConversions.characters}: a character outside it becomes a space (DataConversions.java:33-40). */
    private static final String CHARACTERS = " etaoihnsrdlumwcyfgpbvkxjqz0123456789 !?.,:;()-&*\\'@#+=£$%\"[]{}~ABCDEFGHIJKLMNOPQRSTUVWXYZ<>^_|/";

    /**
     * The longest line a client lets its player type, public or private: 80 characters in the custom client
     * (mudclient.java:2292, ORSCApplet.java:816) and the authentic ones (mudclient177 GameShell.java:543).
     */
    public static final int MAX_LINE = 80;

    private final GameWorld world;

    /**
     * A chat line, public, private or global, cut to {@link #MAX_LINE}. Upstream reads up to 32,767 characters and
     * enciphers each line into fixed buffers of 5,096 characters and 4,997 bytes for every reader (StringEncryption.java:63,
     * :144-189, CipheredMessage.java:28), which a longer one overruns: a public line throws as each viewer's update is
     * built, and a global line ends the game tick in which it is sent, on every world. A client never sends a longer one.
     * A deliberate deviation (design §2, D-chat-line-length).
     */
    public static String clientLine(String line) {
        return line.length() > MAX_LINE ? line.substring(0, MAX_LINE) : line;
    }

    Chat(GameWorld world) {
        this.world = world;
    }

    /** {@code ChatHandler.process} (ChatHandler.java:16-85). */
    void handle(Player sender, String message) {
        boolean muted = Mutes.isMuted(world, sender);
        if (muted && !Mutes.isShadowMuted(sender)) {
            long expires = Mutes.muteExpires(sender);
            Items.message(sender, "You have been " + (expires == -1 ? "permanently" : "temporarily") + " muted.");
            if (expires != -1) {
                Items.message(sender, "This mute will expire in " + (int) ((expires - world.wallTime()) / 60000) + " minutes.");
                Items.message(sender, "To prevent further mutes please read the rules");
            }
        }
        boolean elevated = sender.hasElevatedPrivileges();
        boolean tutorial = sender.inBounds(190, 720, 240, 770);
        if (!elevated && tutorial) {
            Items.message(sender, "Once you finish the tutorial, typing here sends messages to nearby players");
        }
        boolean babyMode = sender.totalLevel() < world.babyModeLevelThreshold.getAsInt();
        boolean mutedChat = (tutorial || muted || babyMode) && !elevated;
        if (!mutedChat) {
            message = filter(sender, message, "public chat");
        }
        if (babyMode) {
            Items.message(sender, "Sorry, but someone we banned for breaking our rules is actively throwing a tantrum right now.");
            Items.message(sender, "New accounts are not allowed to speak until they've reached "
                    + world.babyModeLevelThreshold.getAsInt() + " total level during this time.");
            // ChatHandler.java:43 calls the Discord service unchecked: with none, the exception logs the player out
            // upstream. Here the line goes on as it does with one, a deliberate deviation (design §2, U108).
            world.opsEvents.accept(new fastrsc.server.ops.OpsEvent.BabyModeFiltered(java.time.Instant.now(), world.config.game().serverName(),
                    sender.username, sender.x, sender.y, "public chat", message));
        }
        String cased;
        if (sender.speakTongues) {
            // ChatHandler.java:46-50, its draws on the speaker's tongues stream (reference ChatHandler.java:53).
            cased = speakTongues(message, world.streams.stream(TONGUES, sender.usernameHash));
        } else {
            try {
                cased = upperCaseAllFirst(stripBadCharacters(message));
            } catch (ArrayIndexOutOfBoundsException e) {
                // An empty line: PayloadProcessorManager.processed fails, and the player is asked to leave (Player.java:2520-2523).
                sender.unregister(Player.Force.WAIT_UNTIL_COMBAT_ENDS, fastrsc.server.persist.LoginHistory.End.ERROR, "malformed packet");
                return;
            }
        }
        // ChatHandler.java:55-73: a moderator's line is said by what it possesses, a player only for an admin and a
        // line that is no command; UpdateFlags.setChatMessage: a second line in one tick replaces the first.
        if (sender.possessing instanceof Player possessed && sender.isAdmin()) {
            if (!cased.trim().startsWith("::")) {
                possessed.chat = fastrsc.server.model.Mob.ChatLine.typed(cased, null, mutedChat);
            }
        } else if (sender.possessing instanceof fastrsc.server.model.Npc possessed) {
            possessed.chat = fastrsc.server.model.Mob.ChatLine.typed(cased, null, false);
        } else {
            sender.chat = fastrsc.server.model.Mob.ChatLine.typed(cased, null, mutedChat);
        }
        // ChatHandler.java:76-84, whoever said the line: a muted player's logged as muted; the tutorial's and baby
        // mode's not at all.
        if (mutedChat) {
            if (muted) {
                world.gameLog(fastrsc.server.persist.GameLogRow.Table.CHAT_LOGS, sender, null, sender.username, "(MUTED) " + cased);
            }
            return;
        }
        world.gameLog(fastrsc.server.persist.GameLogRow.Table.CHAT_LOGS, sender, null, sender.username, cased);
        world.snapshots.add(sender.username, cased, world.wallTime());
    }

    /** {@code MessageFilter.filter} (MessageFilter.java:128-283): the world's word lists; {@code context} names the line in an alert. */
    public String filter(Player sender, String message, String context) {
        return world.wordFilter.filter(sender, message, context);
    }

    /** The stream a speaker of tongues garbles its lines on, its own (reference Streams.TONGUES). */
    static final String TONGUES = "tongues";

    /**
     * {@code DataConversions.speakTongues} (DataConversions.java:294-337), its draws on {@code s}: past each colour
     * code's five characters, a character may become an apostrophe, a vowel becomes another of its case, and another
     * letter but A or a becomes one of its case one time in six.
     */
    public static String speakTongues(String commonTongue, fastrsc.server.rng.Stream s) {
        char[] vowels = {'a', 'e', 'i', 'o', 'u'};
        char[] vowelsUpper = {'A', 'E', 'I', 'O', 'U'};
        char[] babble = commonTongue.toCharArray();
        for (int idx = 0; idx < babble.length; idx++) {
            if (babble[idx] == '@') {
                idx += 5;
                if (idx >= babble.length) {
                    break;
                }
            }
            int high = random(s, 7, 13);
            if (random(s, 0, high) == 0) {
                babble[idx] = '\'';
            }
            switch (babble[idx]) {
                case 'A', 'E', 'I', 'O', 'U' -> babble[idx] = vowelsUpper[random(s, 0, 4)];
                case 'a', 'e', 'i', 'o', 'u' -> babble[idx] = vowels[random(s, 0, 4)];
                default -> {
                    if (babble[idx] > 'A' && babble[idx] <= 'Z') {
                        if (random(s, 0, 5) == 0) {
                            babble[idx] = (char) random(s, 'A', 'Z');
                        }
                    } else if (babble[idx] > 'a' && babble[idx] <= 'z') {
                        if (random(s, 0, 5) == 0) {
                            babble[idx] = (char) random(s, 'a', 'z');
                        }
                    }
                }
            }
        }
        return new String(babble);
    }

    /** {@code DataConversions.random(low, high)} (DataConversions.java:493-495). */
    private static int random(fastrsc.server.rng.Stream s, int low, int high) {
        return low + s.nextInt(high - low + 1);
    }

    /** {@code DataConversions.stripBadCharacters} (DataConversions.java:232-242): a space for code 0 too. */
    public static String stripBadCharacters(String value) {
        StringBuilder s = new StringBuilder(value.length());
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            s.append(CHARACTERS.indexOf(c) > 0 ? c : ' ');
        }
        return s.toString();
    }

    /**
     * {@code DataConversions.upperCaseAllFirst} (DataConversions.java:244-291): the first letter upper,
     * a letter after a full stop, '!' or '?' upper, one after a space or a mark kept upper if typed so,
     * every other lower. Throws on an empty string, as upstream does.
     */
    public static String upperCaseAllFirst(String value) {
        char[] a = value.toCharArray();
        StringBuilder s = new StringBuilder(a.length);
        int i = 0;
        while (!Character.isLetter(a[i])) {
            s.append(a[i]);
            i++;
            if (s.length() == a.length) {
                return s.toString();
            }
        }
        s.append(Character.isUpperCase(a[i]) ? a[i] : Character.toUpperCase(a[i]));
        i++;
        for (; i < a.length; i++) {
            char c = a[i - 1];
            boolean mark = Character.isWhitespace(c) || c == '\'' || c == ':' || c == '_' || c == '#' || c == '@' || c == '-' || c == '/'
                    || c == '\\' || c == '|';
            if (c == '.' || c == '!' || c == '?' || (mark && Character.isUpperCase(a[i]))) {
                s.append(Character.toUpperCase(a[i]));
            } else {
                s.append(Character.toLowerCase(a[i]));
            }
        }
        return s.toString();
    }
}

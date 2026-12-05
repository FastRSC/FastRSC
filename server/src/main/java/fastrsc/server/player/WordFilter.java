package fastrsc.server.player;

import fastrsc.server.model.player.Player;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.Consumer;

/**
 * Upstream's {@code MessageFilter} (util/MessageFilter.java): the good, bad and alert words, read from the data root's
 * {@code goodwords.txt}, {@code badwords.txt} and {@code alertwords.txt} as upstream reads them from its working
 * directory, and the filter public chat, private messages and global chat go through. Upstream's lists are static, one
 * per process; here they are the world's, so a staff command changes its own world's lists and file. In a deployment the
 * files' place is the deployment's store ({@link #loadShared}). Game thread.
 */
public final class WordFilter {

    /** The three lists, as the commands name them. */
    public enum Kind {
        BAD("badwords.txt"),
        GOOD("goodwords.txt"),
        ALERT("alertwords.txt");

        final String file;

        Kind(String file) {
            this.file = file;
        }

        /** The list's file in a data root. */
        public String file() {
            return file;
        }

        /** Its {@code filter_words.kind}: {@code bad}, {@code good}, {@code alert}. */
        public String key() {
            return name().toLowerCase(java.util.Locale.ROOT);
        }

        /** The kind a {@code filter_words} row names. */
        public static Kind ofKey(String key) {
            for (Kind k : values()) {
                if (k.key().equals(key)) {
                    return k;
                }
            }
            throw new IllegalArgumentException("no word list is named " + key);
        }
    }

    /**
     * A deployment's side of the lists, a deliberate deviation (design §2, D-filter-words-shared): upstream keeps one
     * world's in its memory and three files of its working directory (MessageFilter.java:27-126, :406-431).
     */
    public interface Shared {
        /**
         * What a sync on this world changed of the kind's list, the words taken off (each once, as many times as it was)
         * and put on, in the list's order, by the staff member {@code issuer} (null for none): written to the store, and
         * sent, with the kind's version, to every world, this one among them. This world's lists have it already.
         */
        void synced(Kind kind, List<String> removed, List<String> added, String issuer);
    }

    /** A kind's list as a deployment's store holds it, a file's lines in their order, and the kind's version it is as of. */
    public record Stored(List<String> words, long version) {}

    private final Path dataRoot;
    private final ServerConfig config;
    private final Consumer<String> log;
    private final fastrsc.server.ops.EventSink events;
    /**
     * {@code SERVER_SIDED_WORD_SPACE_FILTERING} as it stands: a field of upstream's config that
     * {@code ::togglespacefiltering} flips in play (Moderator.java:171-177) and each message reads
     * (MessageFilter.java:207, :233), so content hands over its own; the config's until then.
     */
    public java.util.function.BooleanSupplier spaceFiltering;
    private List<String> badwords = new ArrayList<>();
    private List<String> goodwords = new ArrayList<>();
    private List<String> alertwords = new ArrayList<>();
    /** The deployment the lists are shared with; null for a world on its own, which keeps the files. */
    private Shared shared;
    /** With a deployment: this world's number, whose own syncs come back to it. */
    private int world;
    /** With a deployment: each list as the store holds it, in place of the files' lines. */
    private final java.util.EnumMap<Kind, List<String>> stored = new java.util.EnumMap<>(Kind.class);
    /** With a deployment: the last version of each kind's changes this world holds, the store's order of their commits. */
    private final java.util.EnumMap<Kind, Long> versions = new java.util.EnumMap<>(Kind.class);
    /** With a deployment: each kind's changes come ahead of one before them, held until it comes. */
    private final java.util.EnumMap<Kind, java.util.TreeMap<Long, fastrsc.server.social.StaffOrder.FilterWordsChanged>> early =
            new java.util.EnumMap<>(Kind.class);
    /** With a deployment: the wall time each kind's first change held early came, while any is. */
    private final java.util.EnumMap<Kind, Long> earlySince = new java.util.EnumMap<>(Kind.class);
    private java.util.function.LongSupplier wallTime = () -> 0;
    /** How long a change held early waits for the one before it, which a bus that lost it never brings, in wall ms. */
    static final long GAP_MS = 30_000;

    public WordFilter(Path dataRoot, ServerConfig config, Consumer<String> log, fastrsc.server.ops.EventSink events) {
        this.dataRoot = dataRoot;
        this.config = config;
        this.spaceFiltering = () -> config.game().serverSidedWordSpaceFiltering();
        this.log = log;
        this.events = events;
    }

    /**
     * {@code loadGoodAndBadWordsFromDisk} (MessageFilter.java:27-102): each list made anew from its file, a line lower-cased
     * and kept from three characters, a missing or unreadable file an empty list; then each sorted longest first, so a
     * longer word matches before a word inside it. The counts: good, alert, bad.
     */
    public int[] load() {
        badwords = read(Kind.BAD);
        goodwords = read(Kind.GOOD);
        alertwords = read(Kind.ALERT);
        goodwords.sort((s1, s2) -> s2.length() - s1.length());
        badwords.sort((s1, s2) -> s2.length() - s1.length());
        alertwords.sort((s1, s2) -> s2.length() - s1.length());
        return new int[] {goodwords.size(), alertwords.size(), badwords.size()};
    }

    /**
     * {@code load} for a world of a deployment: each list as the store holds it in place of its file's lines, read as
     * the file's are; and {@code shared} told of every sync from here on. The counts as {@link #load}'s.
     */
    public int[] loadShared(java.util.Map<Kind, Stored> lists, int world, java.util.function.LongSupplier wallTime, Shared shared) {
        this.shared = shared;
        this.world = world;
        this.wallTime = wallTime;
        for (Kind k : Kind.values()) {
            Stored s = lists.get(k);
            stored.put(k, new ArrayList<>(s.words()));
            versions.put(k, s.version());
            early.put(k, new java.util.TreeMap<>());
        }
        return load();
    }

    private List<String> read(Kind kind) {
        List<String> lines;
        if (shared != null) {
            lines = stored.get(kind);
        } else {
            try {
                lines = Files.readAllLines(dataRoot.resolve(kind.file));
            } catch (IOException e) {
                log.accept("Could not find " + kind.file + " near server config file.");
                return new ArrayList<>();
            }
        }
        List<String> words = new ArrayList<>();
        for (String line : lines) {
            line = line.toLowerCase();
            if (line.length() >= 3) {
                words.add(line);
            } else {
                log.accept("Skipped word \"" + line + "\" for being too short.");
            }
        }
        log.accept("Successfully loaded " + words.size() + " " + kind.file.substring(0, kind.file.length() - 4) + ".");
        return words;
    }

    private List<String> list(Kind kind) {
        return switch (kind) {
            case BAD -> badwords;
            case GOOD -> goodwords;
            case ALERT -> alertwords;
        };
    }

    /** Each word's {@link #de1337}, which the bad words' leet pass asks for of every word at every line. */
    private final Map<String, String> leetWords = new HashMap<>();

    /** Each word's {@link #alphaNumeric}, asked for of every bad word, and of its leet spelling, at every line. */
    private final Map<String, String> plainWords = new HashMap<>();

    /** {@code addBadWord} and the rest (MessageFilter.java:104-126): lower-cased onto the end, unsorted. */
    public boolean add(Kind kind, String word) {
        return list(kind).add(word.toLowerCase());
    }

    /** {@code removeBadWord} and the rest: the first equal to it lower-cased. */
    public boolean remove(Kind kind, String word) {
        return list(kind).remove(word.toLowerCase());
    }

    /** {@code badwordsContains} and the rest (MessageFilter.java:396-404): as given, not lower-cased. */
    public boolean contains(Kind kind, String word) {
        return list(kind).contains(word);
    }

    /**
     * {@code syncBadwordsToDisk} and the rest (MessageFilter.java:406-431): the list as it stands, a line a word, by the
     * staff member {@code issuer}. In a deployment the store's list is made the list as it stands,
     * a deliberate deviation (design §2, D-filter-words-shared):
     * this world's copy at once, as upstream's file is written at once, and the store by what changed, the words taken
     * off and those put on, so a change another world made meanwhile stays.
     */
    public void sync(Kind kind, String issuer) {
        if (shared == null) {
            try {
                Files.write(dataRoot.resolve(kind.file), list(kind), Charset.defaultCharset());
            } catch (IOException e) {
                log.accept("Unable to save " + kind.file + "!");
            }
            return;
        }
        List<String> was = stored.get(kind);
        List<String> now = new ArrayList<>(list(kind));
        Map<String, Integer> left = new HashMap<>();
        for (String w : was) {
            left.merge(w, 1, Integer::sum);
        }
        List<String> added = new ArrayList<>();
        for (String w : now) {
            if (left.getOrDefault(w, 0) > 0) {
                left.merge(w, -1, Integer::sum);
            } else {
                added.add(w);
            }
        }
        List<String> removed = new ArrayList<>();
        for (String w : was) {
            if (left.getOrDefault(w, 0) > 0) {
                left.merge(w, -1, Integer::sum);
                removed.add(w);
            }
        }
        stored.put(kind, now);
        if (!removed.isEmpty() || !added.isEmpty()) {
            shared.synced(kind, List.copyOf(removed), List.copyOf(added), issuer);
        }
    }

    /**
     * A list's change another world, or the admin module, made, at this world's tick boundary: the words taken off this
     * world's lists and its copy of the store's, each the first equal to it, and those put on at their ends, as the
     * issuing world's sync left its own. A world's own change comes back to it too, which it holds already, as does an
     * order the store's version says this world holds. Every change of a kind takes the kind's next version, so the
     * versions have no gaps: a change is what follows the one before it, so one that comes ahead of an earlier one (a bus
     * outside the database posts each after its commit) is held until the earlier comes ({@link #boundary}).
     */
    public void changedElsewhere(fastrsc.server.social.StaffOrder.FilterWordsChanged o) {
        if (shared == null) {
            return;
        }
        Kind k = o.kind();
        if (o.version() <= versions.get(k)) {
            return;
        }
        if (o.version() > versions.get(k) + 1) {
            if (early.get(k).isEmpty()) {
                earlySince.put(k, wallTime.getAsLong());
            }
            early.get(k).put(o.version(), o);
            return;
        }
        take(o);
        while (!early.get(k).isEmpty() && early.get(k).firstKey() == versions.get(k) + 1) {
            take(early.get(k).pollFirstEntry().getValue());
        }
        if (early.get(k).isEmpty()) {
            earlySince.remove(k);
        }
    }

    private void take(fastrsc.server.social.StaffOrder.FilterWordsChanged o) {
        versions.put(o.kind(), o.version());
        if (o.world() == world) {
            return;
        }
        List<String> file = stored.get(o.kind());
        List<String> live = list(o.kind());
        for (String w : o.removed()) {
            file.remove(w);
            live.remove(w);
        }
        for (String w : o.added()) {
            file.add(w);
            live.add(w);
        }
    }

    /**
     * At each tick boundary, after the orders: a kind's changes held early past {@link #GAP_MS} for one that has not come,
     * which a bus that lost it never brings, are applied in their order, the missing ones logged as passed over, so
     * the world follows the store's later changes; a world's boot reads the whole store again.
     */
    public void boundary() {
        if (shared == null || earlySince.isEmpty()) {
            return;
        }
        long now = wallTime.getAsLong();
        for (Kind k : Kind.values()) {
            Long since = earlySince.get(k);
            if (since == null || now - since < GAP_MS) {
                continue;
            }
            java.util.TreeMap<Long, fastrsc.server.social.StaffOrder.FilterWordsChanged> held = early.get(k);
            log.accept("the " + k.key() + " words' changes " + (versions.get(k) + 1) + " to " + (held.firstKey() - 1)
                    + " never came; taking the " + held.size() + " after them, the list may lack what they changed until a boot");
            while (!held.isEmpty()) {
                take(held.pollFirstEntry().getValue());
            }
            earlySince.remove(k);
        }
    }

    /**
     * A sync's change the store could not take: this world's copy of the store's list is put back as it was, so the next
     * sync writes it again, as upstream's next sync writes its whole file again (MessageFilter.java:406-431).
     */
    public void unsynced(Kind kind, List<String> removed, List<String> added) {
        List<String> file = stored.get(kind);
        for (String w : added) {
            file.remove(w);
        }
        file.addAll(removed);
    }

    /** The kind's list as the filter reads it, in its order. */
    public List<String> words(Kind kind) {
        return List.copyOf(list(kind));
    }

    /** With a deployment, the kind's list as this world holds the store's, in its order; else empty. */
    public List<String> storedWords(Kind kind) {
        List<String> s = stored.get(kind);
        return s == null ? List.of() : List.copyOf(s);
    }

    /**
     * {@code filter} (MessageFilter.java:128-283): with {@code server_sided_word_filtering}, the format codes taken out,
     * alert words reported, good words held aside, bad words starred (and, with {@code server_sided_word_space_filtering},
     * spelt with fillers between their letters), then again under common leet spellings; the good words and the codes put
     * back, a code that holds a short bad word starred. What throws makes the line "Cabbage".
     */
    public String filter(Player sender, String message, String context) {
        if (!config.game().serverSidedWordFiltering()) {
            return message;
        }
        if (message.length() == 0) {
            return "Cabbage";
        }
        List<String> stringProblems = new ArrayList<>();
        String originalMessage = message;
        Map<Integer, String> formatCodes = new TreeMap<>();
        try {
            for (int i = 0; i < message.length() - 4; i++) {
                if (('@' == message.charAt(i) && '@' == message.charAt(i + 4)) || ('~' == message.charAt(i) && '~' == message.charAt(i + 4))) {
                    formatCodes.put(i, message.substring(i, i + 5));
                    i += 4;
                }
            }
            message = FORMAT_CODES.matcher(message).replaceAll("");
            String messageLowercase = message.toLowerCase();

            List<String> alertwordsTriggered = new ArrayList<>();
            for (String alertword : alertwords) {
                boolean exactMatch = alertword.charAt(0) == '"' && alertword.charAt(alertword.length() - 1) == '"';
                if (exactMatch) {
                    String alertwordExact = alertword.substring(1, alertword.length() - 1);
                    for (int charIndex = messageLowercase.indexOf(alertwordExact); charIndex > -1 && charIndex < message.length(); ) {
                        boolean preceding = charIndex < 1 || !messageLowercase.substring(charIndex - 1, charIndex).matches("[a-z]");
                        boolean proceeding = charIndex + alertwordExact.length() >= messageLowercase.length() || !messageLowercase
                                .substring(charIndex + alertwordExact.length(), charIndex + alertwordExact.length() + 1).matches("[a-z]");
                        if (preceding && proceeding) {
                            alertwordsTriggered.add(alertword);
                        }
                        charIndex = messageLowercase.indexOf(alertwordExact, charIndex + alertwordExact.length());
                    }
                } else if (messageLowercase.contains(alertword)) {
                    alertwordsTriggered.add(alertword);
                }
            }
            if (alertwordsTriggered.size() > 0) {
                if (discord()) {
                    events.accept(new fastrsc.server.ops.OpsEvent.AlertWords(java.time.Instant.now(), config.game().serverName(),
                            sender.username, sender.x, sender.y, context, originalMessage, List.copyOf(alertwordsTriggered)));
                } else {
                    log.accept("Alertword \"" + alertwordsTriggered.get(0) + "\" found in message sent by \"" + sender.username + "\": "
                            + originalMessage);
                }
            }

            Map<Integer, String> goodwordsReplacements = new HashMap<>();
            for (String goodword : goodwords) {
                while (messageLowercase.contains(goodword)) {
                    int goodwordIndex = messageLowercase.indexOf(goodword);
                    String original = message.substring(goodwordIndex, goodwordIndex + goodword.length());
                    goodwordsReplacements.put(goodwordIndex, original);
                    message = message.replaceFirst(original, padAsterisk(original.length()));
                    messageLowercase = message.toLowerCase();
                }
            }

            // alphaNumeric(messageLowercase) as it stands, worked out again only once it changes.
            String plainFrom = null;
            String plain = null;
            for (String badword : badwords) {
                while (messageLowercase.contains(badword)) {
                    stringProblems.add("badword: " + badword);
                    int badIndex = messageLowercase.indexOf(badword);
                    message = replaceAtIndexWithAsterisks(message, badIndex, badword.length());
                    messageLowercase = message.toLowerCase();
                }
                if (plainFrom != messageLowercase) {
                    plainFrom = messageLowercase;
                    plain = alphaNumeric(messageLowercase);
                }
                if (plain.contains(plainWords.computeIfAbsent(badword, WordFilter::alphaNumeric))) {
                    stringProblems.add("b a d w o r d: " + badword);
                    if (spaceFiltering.getAsBoolean()) {
                        message = filterSpaces(message, badword, false);
                    }
                }
            }

            String de1337edMessage = de1337(message);
            if (!de1337edMessage.equalsIgnoreCase(message)) {
                for (String goodword : goodwords) {
                    de1337edMessage = de1337edMessage.replaceAll(goodword, padAsterisk(goodword.length()));
                }
                // alphaNumeric(de1337(message)) as it stands, worked out again only once the message changes.
                String leetFrom = null;
                String leet = null;
                for (String badword : badwords) {
                    String de1337Badword = leetWords.computeIfAbsent(badword, WordFilter::de1337);
                    int badIndex = de1337edMessage.indexOf(de1337Badword);
                    while (badIndex != -1) {
                        stringProblems.add("1337 badword: " + badword);
                        message = replaceAtIndexWithAsterisks(message, badIndex, badword.length());
                        de1337edMessage = de1337(message);
                        badIndex = de1337edMessage.indexOf(de1337Badword);
                    }
                    if (leetFrom != message) {
                        leetFrom = message;
                        leet = alphaNumeric(de1337(message));
                    }
                    if (leet.contains(plainWords.computeIfAbsent(de1337Badword, WordFilter::alphaNumeric))) {
                        stringProblems.add("1 3 3 7   b a d w o r d: " + badword);
                        if (spaceFiltering.getAsBoolean()) {
                            message = filterSpaces(message, badword, true);
                        }
                    }
                }
            }

            for (int index : goodwordsReplacements.keySet()) {
                message = message.substring(0, index) + goodwordsReplacements.get(index)
                        + message.substring(index + goodwordsReplacements.get(index).length());
            }

            for (Map.Entry<Integer, String> pair : formatCodes.entrySet()) {
                String code = pair.getValue();
                for (String badword : badwords) {
                    if (badword.length() > 5) {
                        continue;
                    }
                    if (code.contains(badword) || de1337(code).contains(de1337(badword))) {
                        stringProblems.add("format code badword: " + badword);
                        code = code.startsWith("@") ? "@***@" : "~***~";
                    }
                }
                message = insertAtPosition(message, pair.getKey(), code);
            }

            if (stringProblems.size() > 0 && discord()) {
                filtered(sender, context, originalMessage, message, stringProblems);
            }
        } catch (Exception e) {
            StringWriter sw = new StringWriter();
            e.printStackTrace(new PrintWriter(sw));
            log.accept("error filtering " + context + " from " + sender.username + ": " + sw);
            if (discord()) {
                stringProblems.add("error filtering string: " + sw);
                filtered(sender, context, originalMessage, "Cabbage", stringProblems);
            }
            return "Cabbage";
        }
        return message;
    }

    /** MessageFilter.java:264-276. */
    private void filtered(Player sender, String context, String typed, String sent, List<String> problems) {
        events.accept(new fastrsc.server.ops.OpsEvent.FilteredMessage(java.time.Instant.now(), config.game().serverName(), sender.username,
                sender.x, sender.y, context, typed, sent, List.copyOf(problems)));
    }

    /**
     * {@code getDiscordService() != null} (Server.java:276-285): a world that wants any of Discord's webhooks or its bot
     * reports to its event sink what this filter otherwise logs or keeps to itself.
     */
    private boolean discord() {
        return fastrsc.server.ops.DiscordWebhooks.wanted(config.discord());
    }

    /** MessageFilter.java:285-290. */
    private static String insertAtPosition(String message, int index, String insertMe) {
        if (index >= message.length()) {
            return message + insertMe;
        }
        return message.substring(0, index) + insertMe + message.substring(index);
    }

    /**
     * {@code alphaNumericMessageContains} (MessageFilter.java:292-296) is {@code alphaNumeric(message)} holding
     * {@code alphaNumeric(search)}: here each side is worked out once and kept while it stands.
     */
    private static String alphaNumeric(String s) {
        return NOT_ALPHANUMERIC.matcher(s).replaceAll("");
    }

    private static final java.util.regex.Pattern FORMAT_CODES = java.util.regex.Pattern.compile("@...@|~...~");
    private static final java.util.regex.Pattern NOT_ALPHANUMERIC = java.util.regex.Pattern.compile("[^a-z0-9]");

    /** MessageFilter.java:298-300. */
    private static String replaceAtIndexWithAsterisks(String message, int index, int numberOfAsterisks) {
        return message.substring(0, index) + padAsterisk(numberOfAsterisks) + message.substring(index + numberOfAsterisks);
    }

    /** MessageFilter.java:302-353: each run of the word's letters with fillers between them starred, fillers too. */
    private static String filterSpaces(String message, String badword, boolean leetspeak) {
        String messageLowercase = message.toLowerCase();
        if (leetspeak) {
            messageLowercase = de1337(messageLowercase);
            badword = de1337(badword);
        }
        final int messageLength = message.length();
        final int badwordLength = badword.length();
        int badwordCharIndex = 0;
        String badwordChar = badword.substring(badwordCharIndex, badwordCharIndex + 1);
        int offset = 0;
        List<Integer> candidateIndexes = new ArrayList<>();
        while (messageLowercase.indexOf(badwordChar, offset) != -1 && offset < messageLength - 1) {
            int cand = messageLowercase.indexOf(badwordChar, offset);
            candidateIndexes.add(cand);
            offset = cand + 1;
        }
        for (int candidateIndex : candidateIndexes) {
            boolean candidateValid = true;
            int candidateLength = 0;
            char[] checkMe = messageLowercase.substring(candidateIndex).toCharArray();
            for (char character : checkMe) {
                try {
                    badwordChar = badword.substring(badwordCharIndex, badwordCharIndex + 1);
                } catch (StringIndexOutOfBoundsException ex) {
                    break;
                }
                String characterStr = "" + character;
                if (characterStr.matches("[^a-z0-9]")) {
                    ++candidateLength;
                    continue;
                }
                if (!characterStr.equalsIgnoreCase(badwordChar)) {
                    candidateValid = false;
                    break;
                }
                ++candidateLength;
                ++badwordCharIndex;
                if (badwordCharIndex > badwordLength) {
                    break;
                }
            }
            if (candidateValid) {
                message = replaceAtIndexWithAsterisks(message, candidateIndex, candidateLength);
            }
            badwordCharIndex = 0;
        }
        return message;
    }

    /** MessageFilter.java:355-361. */
    private static String padAsterisk(int length) {
        return "*".repeat(Math.max(0, length));
    }

    /** MessageFilter.java:363-394: common leet spellings to letters, in this order. */
    static String de1337(String message) {
        // Upstream's 24 replaceAll passes, in order, each a literal: the five two-character
        // ones as literal replaces, which match as the patterns do, left to right without overlap; then the single
        // characters, which no pass's output feeds, so they are one mapping in one pass.
        String s = message.toLowerCase().replace("13", " b").replace("()", "o ").replace(")(", "x ").replace("ph", " f")
                .replace("vv", "w ");
        char[] out = null;
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            char m = switch (c) {
                case '3' -> 'e';
                case '7' -> 't';
                case '4', '@' -> 'a';
                case '0' -> 'o';
                case 'y', 'l', 'j', '!', ':', ';', '1' -> 'i';
                case '5', 'z', '$' -> 's';
                case '(' -> 'c';
                case 'v' -> 'u';
                case '9', '6' -> 'g';
                default -> c;
            };
            if (m != c) {
                if (out == null) {
                    out = s.toCharArray();
                }
                out[i] = m;
            }
        }
        return out == null ? s : new String(out);
    }
}

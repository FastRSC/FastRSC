package fastrsc.content.api.util;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.player.WordFilter;
import org.apache.commons.lang3.tuple.Triple;

/**
 * Upstream's {@code MessageFilter} (com/openrsc/server/util/MessageFilter.java), as ported content reaches it: the world's
 * word lists ({@code WordFilter}). Upstream's are static, one per process; a command reaches the lists of the world its
 * plugin runs on, and a sync names the staff member whose command it is.
 */
public class MessageFilter {

    /** The lists of the world whose plugin calls. */
    private static WordFilter lists() {
        fastrsc.content.runtime.Script s = fastrsc.content.runtime.Script.running();
        if (s == null) {
            throw new IllegalStateException("MessageFilter's lists are reached from a plugin");
        }
        return s.getScriptContext().getWorld().engine().wordFilter;
    }

    /** MessageFilter.java:27-102: good, alert and bad words read again; their counts in that order. */
    public static Triple<Integer, Integer, Integer> loadGoodAndBadWordsFromDisk() {
        int[] counts = lists().load();
        return Triple.of(counts[0], counts[1], counts[2]);
    }

    /** MessageFilter.java:104-106. */
    public static boolean addBadWord(String badword) {
        return lists().add(WordFilter.Kind.BAD, badword);
    }

    /** MessageFilter.java:108-110. */
    public static boolean removeBadWord(String oldbadword) {
        return lists().remove(WordFilter.Kind.BAD, oldbadword);
    }

    /** MessageFilter.java:112-114. */
    public static boolean addGoodWord(String goodword) {
        return lists().add(WordFilter.Kind.GOOD, goodword);
    }

    /** MessageFilter.java:116-118. */
    public static boolean removeGoodWord(String oldgoodword) {
        return lists().remove(WordFilter.Kind.GOOD, oldgoodword);
    }

    /** MessageFilter.java:120-122. */
    public static boolean addAlertWord(String alertword) {
        return lists().add(WordFilter.Kind.ALERT, alertword);
    }

    /** MessageFilter.java:124-126. */
    public static boolean removeAlertWord(String oldalertword) {
        return lists().remove(WordFilter.Kind.ALERT, oldalertword);
    }

    /** MessageFilter.java:128-283, the engine's filter over the sender's world's lists. */
    public static String filter(Player sender, String message, String context) {
        return sender.getWorld().handlers().chat().filter(sender.engine(), message, context);
    }

    /** MessageFilter.java:396-398. */
    public static boolean badwordsContains(String newBadWord) {
        return lists().contains(WordFilter.Kind.BAD, newBadWord);
    }

    /** MessageFilter.java:399-401. */
    public static boolean goodwordsContains(String newGoodWord) {
        return lists().contains(WordFilter.Kind.GOOD, newGoodWord);
    }

    /** MessageFilter.java:402-404. */
    public static boolean alertwordsContains(String newAlertWord) {
        return lists().contains(WordFilter.Kind.ALERT, newAlertWord);
    }

    /** MessageFilter.java:406-413: {@code badwords.txt} in the data root, or a deployment's store. */
    public static void syncBadwordsToDisk() {
        lists().sync(WordFilter.Kind.BAD, issuer());
    }

    /** MessageFilter.java:415-422. */
    public static void syncGoodwordsToDisk() {
        lists().sync(WordFilter.Kind.GOOD, issuer());
    }

    /** MessageFilter.java:424-431. */
    public static void syncAlertwordsToDisk() {
        lists().sync(WordFilter.Kind.ALERT, issuer());
    }

    /** The staff member whose command syncs, for the store's staff row; null for none. */
    private static String issuer() {
        fastrsc.server.model.player.Player p = fastrsc.content.runtime.Script.acting();
        return p == null ? null : p.username;
    }
}

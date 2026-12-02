package fastrsc.backbone.admin;

import fastrsc.backbone.Deployment;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.store.WordLists;
import fastrsc.server.player.WordFilter;
import fastrsc.server.social.StaffOrder;
import fastrsc.server.staff.StaffRules;
import java.sql.Connection;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * The deployment's chat filter lists for the admin module ({@code filter_words}, D-filter-words-shared): read, and a word
 * put on or taken off, for a staff member's live session ({@link StaffActor}) whose group holds
 * {@link StaffRules.Capability#MANAGE_FILTER} under the deployment's rules ({@link StaffRuleRows}); below it refused
 * ({@link Accounts.Refusal#FORBIDDEN}). A read is a staff read, with its staff row ({@link StaffReads#filterWords}). A
 * change is the store's as a world's sync is: the list's version bumped, a staff row by the staff member's account with
 * the session and the address, and an order every running world applies at its next tick boundary.
 *
 * <p>A word is lower-cased, as the word commands put it on (MessageFilter.java:103-125), and is 3 to 255 characters
 * on one line; a bad word already bad or good is refused, a good word already bad or good, an alert word already bad or
 * alert, as the commands refuse them (Moderator.java:231-404).
 */
public final class FilterWords {

    /** The three lists, each in its order. */
    public record Lists(List<String> bad, List<String> good, List<String> alert) {}

    private final Deployment deployment;
    private final StaffReads reads;

    public FilterWords(Deployment deployment, StaffReads reads) {
        this.deployment = deployment;
        this.reads = reads;
    }

    /** The lists, for {@code staff}. */
    public Lists lists(StaffActor staff) {
        return reads.filterWords(staff);
    }

    /** {@code word} put on the {@code kind} list's end by {@code staff}; the list after. */
    public List<String> add(StaffActor staff, WordFilter.Kind kind, String word) {
        String w = word(word);
        return changed(staff, kind, (c, lists) -> {
            List<WordFilter.Kind> refusing = switch (kind) {
                case BAD, GOOD -> List.of(WordFilter.Kind.BAD, WordFilter.Kind.GOOD);
                case ALERT -> List.of(WordFilter.Kind.BAD, WordFilter.Kind.ALERT);
            };
            for (WordFilter.Kind k : refusing) {
                if (WordLists.words(c, k).contains(w)) {
                    throw new Accounts.Refused(Accounts.Refusal.RULES, k.key() + "words already contains the word: " + w);
                }
            }
            return new Change(List.of(), List.of(w));
        });
    }

    /** {@code word} taken off the {@code kind} list by {@code staff}, the first of it; the list after. */
    public List<String> remove(StaffActor staff, WordFilter.Kind kind, String word) {
        String w = word.strip().toLowerCase(Locale.ROOT);
        return changed(staff, kind, (c, lists) -> {
            if (!lists.contains(w)) {
                throw new Accounts.Refused(Accounts.Refusal.NOT_FOUND, kind.key() + "words already lacked the word: " + w);
            }
            return new Change(List.of(w), List.of());
        });
    }

    private record Change(List<String> removed, List<String> added) {}

    @FunctionalInterface
    private interface Check {
        Change run(Connection c, List<String> list) throws SQLException;
    }

    /**
     * {@code check}'s change of the {@code kind} list in one transaction, which locks the list's version first so the check
     * and the change see one list; the order on the bus inside the transaction when the bus is the database's, else after
     * it commits.
     */
    private List<String> changed(StaffActor staff, WordFilter.Kind kind, Check check) {
        List<Message> after = new ArrayList<>();
        List<String> out = deployment.db().tx(c -> {
            after.clear();
            if (!StaffRuleRows.read(c).allows(staff.group(), StaffRules.Capability.MANAGE_FILTER)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "the chat filter's lists are managed from "
                        + StaffRules.Capability.MANAGE_FILTER.key() + "'s least group up");
            }
            long version = WordLists.bump(c, kind);
            Change ch = check.run(c, WordLists.words(c, kind));
            WordLists.change(c, 0, kind, ch.removed(), ch.added(), staff.name(), staff.issuerAccount(), staff.userId(),
                    java.util.Map.of("session", staff.session(), "peer", staff.peer()));
            Message m = WordLists.order(new StaffOrder.FilterWordsChanged(kind, ch.removed(), ch.added(), version, 0));
            if (!deployment.bus().announceWithin(c, m)) {
                after.add(m);
            }
            return WordLists.words(c, kind);
        });
        after.forEach(deployment.bus()::announce);
        return out;
    }

    private static final int MAX_WORD = 255;

    /** A word as the lists hold it: lower-cased, three characters or more, on one line. */
    private static String word(String word) {
        String w = word.strip();
        if (w.length() < 3 || w.length() > MAX_WORD) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a word is 3 to " + MAX_WORD + " characters long");
        }
        if (w.indexOf('\n') >= 0 || w.indexOf('\r') >= 0) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a word is on one line");
        }
        return w.toLowerCase(Locale.ROOT);
    }
}

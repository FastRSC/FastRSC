package fastrsc.server.persist;

import fastrsc.server.CheckResult;
import fastrsc.server.player.WordFilter;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * A deployment's chat filter lists in its store: what upstream's one world keeps in its memory and in
 * {@code badwords.txt}, {@code goodwords.txt} and {@code alertwords.txt} (MessageFilter.java:27-126, :406-431); the
 * deviation is {@code WordFilter.Shared}'s.
 */
public interface WordListStore {

    /** The kind's list as a booting world takes it, and the kind's version it is as of. Blocks. */
    WordFilter.Stored held(WordFilter.Kind kind);

    /**
     * A sync's change on a world: each word of {@code removed} taken off the kind's list once, the first of it, and each
     * of {@code added} put on at its end; a staff row by {@code issuer}; and the change, with the kind's version it took,
     * sent to every world, this one among them, as it commits. Off the calling thread; done once the store has it.
     * Changes are made, and their futures done, in the order asked for.
     */
    @CheckResult
    CompletableFuture<Void> change(WordFilter.Kind kind, List<String> removed, List<String> added, String issuer);
}

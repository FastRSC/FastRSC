package fastrsc.backbone.store;

import fastrsc.backbone.Database;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.Message;
import fastrsc.backbone.social.Wire;
import fastrsc.server.persist.WordListStore;
import fastrsc.server.player.WordFilter;
import fastrsc.server.social.StaffOrder;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

/**
 * The deployment's chat filter lists ({@code filter_words}), every world's where upstream keeps one world's in its memory
 * and three files (MessageFilter.java:27-126, :406-431), a deliberate deviation (design §2, D-filter-words-shared). A
 * world reads them as it boots and writes each sync's change, in the order its syncs ask, on a thread of its own; the
 * admin module writes them too ({@code admin.FilterWords}). Every change writes a staff row ({@link #ACTION}).
 *
 * <p>Every change of a list (a sync's, the admin module's, a data root's file's words) locks the list's row of
 * {@code filter_word_versions} and bumps its version, so the list's changes are ordered by their commits, and sends its
 * order, with that version, to every world, the one that made it among them, inside its transaction, as
 * {@code IpSanctions} sends its own. A world applies an order only past the last version of its list it holds; a world
 * that boots holds the version its load read.
 */
public final class WordLists implements WordListStore, AutoCloseable {

    /** The staff row's action of a list's change: {@code {"list", "removed", "added"}}, and {@code "file"} for an import. */
    public static final String ACTION = "filter_words";

    private final Database db;
    private final Endpoint bus;
    private final int world;
    private final ExecutorService writer = Executors.newSingleThreadExecutor(Thread.ofPlatform().name("word lists").daemon().factory());

    /**
     * @param bus where every change's order goes, to every world
     * @param world the world whose changes these are
     */
    public WordLists(Database db, Endpoint bus, int world) {
        this.db = db;
        this.bus = bus;
        this.world = world;
    }

    /** The list's next version, its row locked until the transaction ends, so the list's changes commit one at a time. */
    public static long bump(Connection c, WordFilter.Kind kind) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE filter_word_versions SET version = version + 1 WHERE kind = ? RETURNING version")) {
            p.setString(1, kind.key());
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        }
    }

    /** The list's version, its row share locked until the transaction ends, so no change of the list commits meanwhile. */
    static long version(Connection c, WordFilter.Kind kind) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT version FROM filter_word_versions WHERE kind = ? FOR SHARE")) {
            p.setString(1, kind.key());
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                return rs.getLong(1);
            }
        }
    }

    /** The list's words, a file's lines, in their order. */
    public static List<String> words(Connection c, WordFilter.Kind kind) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT word FROM filter_words WHERE kind = ? ORDER BY position")) {
            p.setString(1, kind.key());
            try (ResultSet rs = p.executeQuery()) {
                List<String> out = new ArrayList<>();
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
                return out;
            }
        }
    }

    /**
     * Each of {@code removed} taken off the list once, the first of it, as {@code List.remove} takes it (none where the list
     * lacks it), and each of {@code added} put on at the end, in order; and the staff row of the change, by
     * {@code issuer}, whose account is {@code issuerId} where the caller knows it (else found by name for a world's
     * change), with {@code more} in its detail: an import's file, the admin module's session and address.
     */
    public static void change(Connection c, int world, WordFilter.Kind kind, List<String> removed, List<String> added, String issuer,
            Long issuerId, Map<String, String> more) throws SQLException {
        change(c, world, kind, removed, added, issuer, issuerId, null, more);
    }

    /** {@link #change}, by the user {@code issuerUser} where the caller knows it (a website session's). */
    public static void change(Connection c, int world, WordFilter.Kind kind, List<String> removed, List<String> added, String issuer,
            Long issuerId, Long issuerUser, Map<String, String> more) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM filter_words WHERE kind = ? AND position ="
                + " (SELECT min(position) FROM filter_words WHERE kind = ? AND word = ?)")) {
            for (String w : removed) {
                p.setString(1, kind.key());
                p.setString(2, kind.key());
                p.setString(3, w);
                p.executeUpdate();
            }
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO filter_words (kind, word) VALUES (?, ?)")) {
            for (String w : added) {
                p.setString(1, kind.key());
                p.setString(2, w);
                p.executeUpdate();
            }
        }
        StringBuilder d = new StringBuilder("{\"list\": ").append(json(kind.key()));
        d.append(", \"removed\": ").append(json(removed)).append(", \"added\": ").append(json(added));
        for (Map.Entry<String, String> e : new java.util.TreeMap<>(more).entrySet()) {
            d.append(", ").append(json(e.getKey())).append(": ").append(json(e.getValue()));
        }
        String detail = d.append('}').toString();
        if (issuerUser != null) {
            AccountRows.staffRow(c, world, null, issuer, issuerId, issuerUser, null, ACTION, detail);
        } else if (issuerId != null) {
            AccountRows.staffRow(c, world, null, issuer, issuerId, ACTION, detail);
        } else {
            AccountRows.staffRow(c, world, null, null, issuer, ACTION, detail);
        }
    }

    /** The bus message of a list's change, for every world. */
    public static Message order(StaffOrder.FilterWordsChanged o) {
        return Message.of(Message.ALL_WORLDS, Wire.STAFF, Wire.staff(new Wire.Staff("", o)));
    }

    /** {@code o} to every world as {@code c}'s transaction commits, or, on a bus outside the database, into {@code after}. */
    private void send(Connection c, List<Message> after, StaffOrder.FilterWordsChanged o) throws SQLException {
        Message m = order(o);
        if (!bus.postWithin(c, m)) {
            after.add(m);
        }
    }

    @FunctionalInterface
    private interface Orders<T> {
        T run(Connection c, List<Message> after) throws SQLException;
    }

    /**
     * {@code work} in one transaction ({@link Database#tx}, which may run it again), and the orders it sent on a bus
     * outside the database posted once it has committed: an attempt that failed sends none.
     */
    private <T> T ordered(Orders<T> work) {
        List<Message> after = new ArrayList<>();
        T t = db.tx(c -> {
            after.clear();
            return work.run(c, after);
        });
        after.forEach(bus::post);
        return t;
    }

    @Override
    public WordFilter.Stored held(WordFilter.Kind kind) {
        return db.tx(c -> {
            long version = version(c, kind);
            return new WordFilter.Stored(words(c, kind), version);
        });
    }

    @Override
    public CompletableFuture<Void> change(WordFilter.Kind kind, List<String> removed, List<String> added, String issuer) {
        List<String> r = List.copyOf(removed);
        List<String> a = List.copyOf(added);
        return CompletableFuture.runAsync(() -> ordered((c, after) -> {
            long version = bump(c, kind);
            change(c, world, kind, r, a, issuer, null, Map.of());
            send(c, after, new StaffOrder.FilterWordsChanged(kind, r, a, version, world));
            return null;
        }), writer);
    }

    /**
     * A data root's {@code badwords.txt}, {@code goodwords.txt} and {@code alertwords.txt}, an upstream world's or a world
     * on its own's, taken into the store: each line a word as upstream's load keeps it, lower-cased and of three
     * characters or more (MessageFilter.java:40-92). Each word of a file is taken once ({@code filter_word_imports}): a
     * word a staff member has taken off since, or one the operator takes off the file, stays as the store has it, and a
     * word added to the file is taken at the next boot. A word taken is put on the list's end as many times as the file
     * holds it, less those the list holds, in the file's order, and every world told as of a change. The files are left as they are, and a world of a deployment writes none. A file that cannot be read is
     * logged and passed over.
     */
    public void importFiles(Path dataRoot, Consumer<String> log) {
        for (WordFilter.Kind kind : WordFilter.Kind.values()) {
            importFile(dataRoot.resolve(kind.file()), kind, log);
        }
    }

    private static final int IMPORT_CHANGE = 1_000;

    private void importFile(Path file, WordFilter.Kind kind, Consumer<String> log) {
        if (!Files.isRegularFile(file)) {
            return;
        }
        List<String> lines;
        try {
            lines = Files.readAllLines(file);
        } catch (IOException e) {
            log.accept("could not read " + file + ": " + e);
            return;
        }
        List<String> words = new ArrayList<>();
        for (String line : lines) {
            String w = line.toLowerCase();
            if (w.length() >= 3) {
                words.add(w);
            }
        }
        if (words.isEmpty()) {
            return;
        }
        Set<String> distinct = new LinkedHashSet<>(words);
        List<String> fresh = new ArrayList<>();
        List<String> added = ordered((c, after) -> {
            fresh.clear();
            // How many more of each word new to the imports the list takes: as many as the file holds, less those it has.
            Map<String, Integer> more = new HashMap<>();
            try (PreparedStatement taken = c.prepareStatement("INSERT INTO filter_word_imports (kind, word) VALUES (?, ?) ON CONFLICT DO NOTHING");
                    PreparedStatement held = c.prepareStatement("SELECT count(*) FROM filter_words WHERE kind = ? AND word = ?")) {
                for (String w : distinct) {
                    taken.setString(1, kind.key());
                    taken.setString(2, w);
                    if (taken.executeUpdate() == 1) {
                        fresh.add(w);
                        held.setString(1, kind.key());
                        held.setString(2, w);
                        try (ResultSet rs = held.executeQuery()) {
                            rs.next();
                            more.put(w, -rs.getInt(1));
                        }
                    }
                }
            }
            for (String w : words) {
                more.computeIfPresent(w, (k, n) -> n + 1);
            }
            List<String> n = new ArrayList<>();
            for (String w : words) {
                Integer left = more.get(w);
                if (left != null && left > 0) {
                    n.add(w);
                    more.put(w, left - 1);
                }
            }
            // A change a thousand words at most, so an order's list stays well inside the wire's count of its words.
            for (int from = 0; from < n.size(); from += IMPORT_CHANGE) {
                List<String> part = List.copyOf(n.subList(from, Math.min(n.size(), from + IMPORT_CHANGE)));
                long version = bump(c, kind);
                change(c, world, kind, List.of(), part, null, null, Map.of("file", file.toAbsolutePath().toString()));
                send(c, after, new StaffOrder.FilterWordsChanged(kind, List.of(), part, version, world));
            }
            return n;
        });
        if (!fresh.isEmpty()) {
            String name = kind.file().substring(0, kind.file().length() - 5);
            log.accept("Took the " + fresh.size() + " " + name + (fresh.size() == 1 ? "" : "s") + " of " + file.toAbsolutePath()
                    + " not taken before into the deployment's store, putting " + added.size() + " line" + (added.size() == 1 ? "" : "s")
                    + " on its list; the file is left as it is");
        }
    }

    private static String json(List<String> words) {
        StringBuilder b = new StringBuilder("[");
        for (int i = 0; i < words.size(); i++) {
            b.append(i == 0 ? "" : ", ").append(json(words.get(i)));
        }
        return b.append(']').toString();
    }

    private static String json(String s) {
        StringBuilder b = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char ch = s.charAt(i);
            switch (ch) {
                case '"' -> b.append("\\\"");
                case '\\' -> b.append("\\\\");
                default -> {
                    if (ch < 0x20) {
                        b.append(String.format("\\u%04x", (int) ch));
                    } else {
                        b.append(ch);
                    }
                }
            }
        }
        return b.append('"').toString();
    }

    /** No more changes are taken; those asked for are made first. */
    @Override
    public void close() {
        writer.close();
    }
}

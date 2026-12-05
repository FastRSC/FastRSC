package fastrsc.server.player;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigException;
import java.nio.file.Path;
import java.util.List;
import java.util.Locale;
import java.util.Optional;

/**
 * How a world makes the sleep words it generates, which it does when no prerendered word is loaded
 * (CaptchaGenerator.java:49-88). Every key unset is upstream's: the custom client's colourful picture of a word of
 * {@code words.list}, an authentic client's fixed "asleep", no answer checked, nothing kept.
 *
 * @param customStrategy {@code sleepword_strategy}: the custom client's {@link SleepwordStrategy}; empty for
 *     {@code colourful}, upstream's and the default
 * @param authenticStrategy {@code sleepword_authentic_strategy}: an authentic client's, {@code plain} or {@code noisy};
 *     empty for {@code asleep}, upstream's fixed picture and the default
 * @param words {@code sleepword_words}: the word list, relative to the data root or absolute ({@link SleepwordList});
 *     empty for upstream's {@code conf/server/words.list}
 * @param checkGenerated {@code sleepword_check_generated}: a generated word's answer is checked against it; upstream
 *     takes any answer (SleepHandler.java:46-50, :64). Off unless set
 * @param cache {@code sleepword_cache}: the directory generated pictures are kept in and taken again from, relative to
 *     the data root or absolute, never under its {@code conf/} ({@link SleepwordCache}); empty, the default, for none
 * @param cacheVariants {@code sleepword_cache_variants}: the pictures kept of each word, 1 to 64, 8 unless set
 * @param cacheFiles {@code sleepword_cache_files}: the most files the cache holds, 1 or more, 100,000 unless set
 * @param intervalTicks {@code sleepword_interval_ticks}: the fewest ticks between two words a sleeping player is sent for
 *     "-null-" or a wrong answer, {@value #INTERVAL_TICKS} unless set, 0 for none; and never a second such word waiting.
 *     Upstream sends one for every such answer, at once on a world without fatigue (SleepHandler.java:25-36, :102-109). A
 *     deliberate deviation (design §2, D-sleepword-rate), so not upstream's when unset
 */
public record SleepwordSettings(Optional<String> customStrategy, Optional<String> authenticStrategy, Optional<String> words,
        boolean checkGenerated, Optional<String> cache, int cacheVariants, int cacheFiles, int intervalTicks) {

    public static final String ASLEEP = "asleep";
    public static final int MAX_VARIANTS = 64;
    /** {@code sleepword_interval_ticks}' default: a client that waits for its word before it answers again never meets it. */
    public static final int INTERVAL_TICKS = 2;

    /** Every key unset: upstream's words and pictures, and {@link #INTERVAL_TICKS}. */
    public static final SleepwordSettings UPSTREAM = new SleepwordSettings(Optional.empty(), Optional.empty(), Optional.empty(), false,
            Optional.empty(), 8, 100_000, INTERVAL_TICKS);

    /** @throws ConfigException for a strategy that is not one, or a bound out of range */
    public static SleepwordSettings read(ConfSettings raw) {
        String custom = text(raw, "sleepword_strategy").orElse(SleepwordStrategy.COLOURFUL).toLowerCase(Locale.ROOT);
        if (!SleepwordStrategy.NAMES.contains(custom)) {
            throw new ConfigException("sleepword_strategy is one of " + String.join(", ", SleepwordStrategy.NAMES) + ", not " + custom);
        }
        String authentic = text(raw, "sleepword_authentic_strategy").orElse(ASLEEP).toLowerCase(Locale.ROOT);
        List<String> authentics = List.of(ASLEEP, SleepwordStrategy.PLAIN, SleepwordStrategy.NOISY);
        if (!authentics.contains(authentic)) {
            throw new ConfigException("sleepword_authentic_strategy is one of " + String.join(", ", authentics) + ", not " + authentic
                    + (authentic.equals(SleepwordStrategy.COLOURFUL) ? ": an authentic client is shown only a colourful picture's white letters"
                            : ""));
        }
        int variants = integer(raw, "sleepword_cache_variants", UPSTREAM.cacheVariants());
        if (variants < 1 || variants > MAX_VARIANTS) {
            throw new ConfigException("sleepword_cache_variants is 1 to " + MAX_VARIANTS + ", not " + variants);
        }
        int files = integer(raw, "sleepword_cache_files", UPSTREAM.cacheFiles());
        if (files < 1) {
            throw new ConfigException("sleepword_cache_files is 1 or more, not " + files);
        }
        int interval = integer(raw, "sleepword_interval_ticks", INTERVAL_TICKS);
        if (interval < 0) {
            throw new ConfigException("sleepword_interval_ticks is 0 or more, not " + interval);
        }
        return new SleepwordSettings(Optional.of(custom).filter(n -> !n.equals(SleepwordStrategy.COLOURFUL)),
                Optional.of(authentic).filter(n -> !n.equals(ASLEEP)), text(raw, "sleepword_words"),
                bool(raw, "sleepword_check_generated"), text(raw, "sleepword_cache"), variants, files, interval);
    }

    /** The word list's file: {@code sleepword_words}'s, else upstream's. */
    public Path wordsFile(Path dataRoot) {
        return words.map(dataRoot::resolve).orElse(dataRoot.resolve("conf").resolve("server").resolve("words.list"));
    }

    /** The cache's directory; {@link #cache} must be set. */
    public Path cacheDir(Path dataRoot) {
        return dataRoot.resolve(cache.orElseThrow());
    }

    /**
     * What a boot of a world on {@code dataRoot} would refuse: an operator's word list that is not one; a cache under the
     * data root's {@code conf/}, whose every file its manifest lists (DataRootManifest.LISTED), or where no directory can
     * be made or written; a cache on a world with the test capability, whose replays need the same bytes from the same
     * inbound log whatever is on disk.
     *
     * @throws ConfigException naming the key and why
     */
    public void check(Path dataRoot, boolean testCapability) {
        if (words.isPresent()) {
            SleepwordList.read(wordsFile(dataRoot));
        }
        if (cache.isPresent()) {
            if (testCapability) {
                throw new ConfigException("sleepword_cache needs a world without test_capability: what it sends depends on what is on disk");
            }
            Path dir = cacheDir(dataRoot).toAbsolutePath().normalize();
            if (dir.startsWith(dataRoot.toAbsolutePath().normalize().resolve("conf"))) {
                throw new ConfigException("sleepword_cache " + cache.get() + " is under the data root's conf/, every file of which its manifest"
                        + " lists; name a directory elsewhere");
            }
            Path existing = dir;
            while (existing != null && !java.nio.file.Files.exists(existing)) {
                existing = existing.getParent();
            }
            if (existing == null || !java.nio.file.Files.isDirectory(existing) || !java.nio.file.Files.isWritable(existing)) {
                throw new ConfigException("sleepword_cache " + cache.get() + ": " + (existing == null ? dir : existing)
                        + " is not a directory this server can write in");
            }
        }
    }

    private static boolean bool(ConfSettings raw, String key) {
        String v = text(raw, key).orElse("false").toLowerCase(Locale.ROOT);
        if (!v.equals("true") && !v.equals("false")) {
            throw new ConfigException(key + " is true or false, not " + v);
        }
        return v.equals("true");
    }

    private static Optional<String> text(ConfSettings raw, String key) {
        return raw.get(key).map(String::trim).filter(v -> !v.isEmpty());
    }

    private static int integer(ConfSettings raw, String key, int otherwise) {
        String v = text(raw, key).orElse(null);
        if (v == null) {
            return otherwise;
        }
        try {
            return Integer.parseInt(v);
        } catch (NumberFormatException e) {
            throw new ConfigException(key + " is a number, not " + v);
        }
    }
}

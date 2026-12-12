package fastrsc.server.player;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Stream;
import fastrsc.world.config.ConfigException;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * Sleep words on a platform without AWT: {@link Captcha}'s every draw and every word in its order, so the world goes
 * on as it would, and where Captcha paints a custom client's word, an empty black picture of the same size. What would
 * need a picture read or painted before the first sleeper is refused at boot: prerendered images in a data root whose
 * conf loads them, a strategy other than upstream's, a cache.
 */
public final class UnpaintedSleepWords implements SleepWords {

    /** The custom client's picture: {@code makeColourfulRSCLCaptcha}'s 245 by 40 (CaptchaGenerator.java:337-361), all black. */
    private static final byte[] BLANK = new Captcha.Png().encode(new int[245 * 40], 245, 40);

    private final GameWorld world;
    private final List<String> words;
    private final int fonts;
    private final SleepwordSettings settings;
    private boolean sized;
    private int sizedGeneration;

    /** @throws ConfigException for what only a painting platform can make */
    public UnpaintedSleepWords(GameWorld world, Path dataRoot, SleepwordSettings sleepwords) {
        this.world = world;
        this.settings = sleepwords;
        Path server = dataRoot.resolve("conf").resolve("server");
        this.words = sleepwords.words().isPresent() ? SleepwordList.read(sleepwords.wordsFile(dataRoot))
                : SleepDraws.readWords(server.resolve("words.list"));
        String[] names = SleepDraws.fontNames(server.resolve("fonts"));
        this.fonts = names == null ? 0 : names.length;
        if (sleepwords.customStrategy().isPresent() || sleepwords.authenticStrategy().isPresent() || sleepwords.cache().isPresent()) {
            throw new ConfigException("sleepword_strategy, sleepword_authentic_strategy and sleepword_cache need a platform that paints"
                    + " pictures; this one draws none");
        }
        refuseImages(world.config.game().loadPrerenderedSleepwords(), server.resolve("data").resolve("sleepwords"));
        refuseImages(world.config.game().loadSpecialPrerenderedSleepwords(), server.resolve("data").resolve("specialsleepwords"));
    }

    private static void refuseImages(boolean loaded, Path dir) {
        String[] files = loaded ? dir.toFile().list() : null;
        if (files != null && files.length > 0) {
            throw new ConfigException(dir + " holds prerendered sleep words, which this platform cannot read: it reads no pictures");
        }
    }

    @Override
    public boolean usingPrerendered() {
        return false;
    }

    @Override
    public boolean usingSpecial() {
        return false;
    }

    @Override
    public Captcha.Prerendered prerendered(int index) {
        throw new IndexOutOfBoundsException("no prerendered sleep words: " + index);
    }

    @Override
    public List<Captcha.Prerendered> prerendered() {
        return List.of();
    }

    @Override
    public List<Captcha.Prerendered> special() {
        return List.of();
    }

    /** {@link Captcha#generateLater} with no image loaded and upstream's strategies. */
    @Override
    public CompletableFuture<byte[]> generateLater(Player p) {
        Stream rng = world.streams.stream("sleepword", p.usernameHash);
        if (!p.profile.customSleepCaptcha()) {
            p.sleepword = "asleep";
            return CompletableFuture.completedFuture(SleepDraws.ASLEEP.clone());
        }
        String word = words.get(SleepDraws.wordIndex(rng, words.size()));
        p.sleepword = word;
        int generation = world.streams.generation();
        if (!sized || sizedGeneration != generation) {
            SleepDraws.fontSizes(world.streams, fonts);
            sized = true;
            sizedGeneration = generation;
        }
        SleepDraws.draw(word, rng, fonts);
        return CompletableFuture.completedFuture(BLANK.clone());
    }

    @Override
    public boolean checksGenerated() {
        return settings.checkGenerated();
    }
}

package fastrsc.server.player;

import fastrsc.server.model.player.Player;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * A world's sleep words ({@code CaptchaGenerator}): what {@link Sleep} sends a sleeper and checks the answer against,
 * and the prerendered lists content reads. {@link Captcha} draws a generated word's picture with AWT;
 * {@link UnpaintedSleepWords} makes every draw it makes and no picture.
 */
public interface SleepWords {

    /** {@code usingPrerenderedSleepwords}: the data root held at least one image. */
    boolean usingPrerendered();

    /** {@code usingPrerenderedSleepwordsSpecial}: the data root held at least one special image. */
    boolean usingSpecial();

    Captcha.Prerendered prerendered(int index);

    /** {@code prerenderedSleepwords}, in the order their indices count. */
    List<Captcha.Prerendered> prerendered();

    /** {@code prerenderedSleepwordsSpecial}, in the order their indices count. */
    List<Captcha.Prerendered> special();

    /**
     * {@code CaptchaGenerator.generateCaptcha} (CaptchaGenerator.java:49-88): the image's bytes to come, every draw
     * made before this returns.
     */
    CompletableFuture<byte[]> generateLater(Player p);

    /** {@link #generateLater}, waited for. */
    default byte[] generate(Player p) {
        return generateLater(p).join();
    }

    /**
     * Whether a generated word's answer is checked against it; upstream checks only a prerendered or queued word's
     * (SleepHandler.java:46-50, :53-64).
     */
    boolean checksGenerated();
}

package fastrsc.content.api.util.rsc;

import fastrsc.server.player.Captcha;

/**
 * Upstream's {@code PrerenderedSleepword} (com/openrsc/server/util/rsc/PrerenderedSleepword.java), as ported content
 * reaches it: the name and word of one of the engine's sleep words, which holds the images.
 */
public class PrerenderedSleepword {

    public String filename;

    public String correctWord;

    public boolean knowTheCorrectWord;

    /** The engine's word this is, which a sleep sends. */
    public final Captcha.Prerendered engine;

    PrerenderedSleepword(Captcha.Prerendered engine) {
        this.filename = engine.filename();
        this.correctWord = engine.correctWord();
        this.knowTheCorrectWord = engine.knowTheCorrectWord();
        this.engine = engine;
    }
}

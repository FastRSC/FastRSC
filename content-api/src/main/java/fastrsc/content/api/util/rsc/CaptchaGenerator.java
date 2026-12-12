package fastrsc.content.api.util.rsc;

import fastrsc.content.api.model.world.World;
import fastrsc.content.runtime.Script;
import fastrsc.server.player.Captcha;
import java.util.ArrayList;
import java.util.List;

/**
 * Upstream's {@code CaptchaGenerator} (com/openrsc/server/util/rsc/CaptchaGenerator.java), as ported content reaches
 * it: the lists of prerendered sleep words and whether each is in use (CaptchaGenerator.java:29-34). Upstream's are
 * static fields, a process's and so one world's; one JVM holds several worlds here, so each is a call under the
 * field's name (the codemod's {@code WORLD_STATICS}), answered from the engine's sleep words of the world whose
 * plugin is running.
 */
public class CaptchaGenerator {

    private final List<PrerenderedSleepword> ordinary;
    private final List<PrerenderedSleepword> special;

    /** One world's lists as upstream's boot leaves them (Server.java:391-401, CaptchaGenerator.java:133-139, :179-185). */
    public CaptchaGenerator(fastrsc.server.player.SleepWords captcha) {
        this.ordinary = views(captcha.prerendered());
        this.special = views(captcha.special());
    }

    private static List<PrerenderedSleepword> views(List<Captcha.Prerendered> words) {
        List<PrerenderedSleepword> out = new ArrayList<PrerenderedSleepword>();
        for (Captcha.Prerendered word : words) {
            out.add(new PrerenderedSleepword(word));
        }
        return out;
    }

    private static CaptchaGenerator running() {
        Script script = Script.running();
        if (script == null) {
            throw new IllegalStateException("the sleep words read outside a plugin: no world to read them of");
        }
        World world = script.getScriptContext().getWorld();
        return world.sleepwords();
    }

    public static int prerenderedSleepwordsSize() {
        return running().ordinary.size();
    }

    public static int prerenderedSleepwordsSpecialSize() {
        return running().special.size();
    }

    public static boolean usingPrerenderedSleepwords() {
        return !running().ordinary.isEmpty();
    }

    public static boolean usingPrerenderedSleepwordsSpecial() {
        return !running().special.isEmpty();
    }

    public static List<PrerenderedSleepword> prerenderedSleepwords() {
        return running().ordinary;
    }

    public static List<PrerenderedSleepword> prerenderedSleepwordsSpecial() {
        return running().special;
    }
}

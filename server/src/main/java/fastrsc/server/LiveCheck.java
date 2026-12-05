package fastrsc.server;

import fastrsc.world.config.ConfigParser;
import java.io.IOException;
import java.nio.file.Path;
import java.util.Map;

/**
 * What a live boot checks of each world before any of them boots (design §2, §5): a world that serves players runs
 * without the test capability, contains a "not built" refusal instead of stopping its tick on it, asks for no setting
 * this server does not support ({@link UnsupportedSettings}), and serves a login RSA
 * pair of its own, of at least upstream's 512 bits, that no list of public pairs holds ({@code RsaKeys.knownPublic}). Lockstep,
 * {@code boot_seed}, {@code clock_origin}, scratch stores and auto-created accounts already need the test capability
 * ({@link Settings#read}), so a world that passes has none of them. The test commands ({@code ::testreset},
 * {@code ::setcachekey}, {@code ::setbank}, {@code ::follow}, {@code hit_debug}) are gated on the test capability, and the
 * content's gate is one flag for the whole JVM, the last world booted's: a JVM with one world under test would open them
 * on all. Each data root the worlds read is checked once, against the manifest {@link DataRootTool} wrote into it
 * ({@link #dataRoot}). Hosts that drive worlds (tests, replays, the harness) boot through {@link GameServer#boot} and never
 * come here.
 */
public final class LiveCheck {

    private LiveCheck() {}

    /** A world a live boot refuses, and why. */
    public static final class Refused extends RuntimeException {
        private static final long serialVersionUID = 1L;

        Refused(String message) {
            super(message);
        }
    }

    /**
     * The settings world {@code world} will boot with, read as {@link GameServer#boot} reads them; refused with the test
     * capability on, {@code not_built=stop} or an unsupported setting.
     *
     * @param world how the refusal names the world
     * @param hostedStore the world's host makes its store ({@link WorldHost#hostsStore})
     * @throws Refused for any of those settings, or a login RSA pair that is public or too small
     * @throws IOException for a data root without a readable pair
     * @throws fastrsc.world.config.ConfigException for a setting the boot itself would refuse, a sleep word list among them
     */
    public static Settings check(String world, Path dataRoot, String conf, Map<String, String> overrides, boolean hostedStore)
            throws IOException {
        var raw = GameServer.confs(dataRoot, conf, overrides);
        fastrsc.world.config.ServerConfig config = ConfigParser.parse(raw, dataRoot, conf);
        Settings s = Settings.read(raw, config.game().gameTick(), hostedStore);
        fastrsc.server.net.BotSettings.checkOverrides(overrides, s.botTransport());
        s.sleepwords().check(dataRoot, s.testCapability());
        if (s.testCapability()) {
            throw new Refused(world + ": a live world boots without test_capability; lockstep, the seed and clock injection, the"
                    + " digest and the test commands exist only for a host that drives its worlds");
        }
        if (s.notBuilt() == NotBuilt.Mode.STOP) {
            throw new Refused(world + ": a live world boots with not_built=contain (or unset): not_built=stop would stop its tick"
                    + " at the first action fastrsc has not built");
        }
        java.util.List<String> unsupported = UnsupportedSettings.refusals(config, dataRoot);
        if (!unsupported.isEmpty()) {
            throw new Refused(world + ": " + String.join("; ", unsupported));
        }
        // A published or short login pair is refused, a deliberate deviation (design §2, D-public-rsa-key).
        fastrsc.server.login.RsaKeys keys = fastrsc.server.login.RsaKeys.load(dataRoot);
        String known = fastrsc.server.login.RsaKeys.knownPublic(keys.modulus());
        if (known != null) {
            throw new Refused(world + ": the data root's login RSA pair is " + known + "; make a fresh one with"
                    + " fastrsc.server.login.RsaKeyTool generate (docs/deploy.md)");
        }
        if (keys.modulus().bitLength() < fastrsc.server.login.RsaKeyTool.BITS) {
            throw new Refused(world + ": the data root's login RSA key has " + keys.modulus().bitLength() + " bits, fewer than upstream's "
                    + fastrsc.server.login.RsaKeyTool.BITS + " (Crypto.java:105)");
        }
        return s;
    }

    /** How many of a data root's differences a refusal names. */
    static final int NAMED = 20;

    /**
     * Refuses a data root without the manifest {@link DataRootTool} writes, with one from another reference than the
     * corpora's, or that differs from it: a file it lists missing or changed, or a file under {@code conf/} it does not
     * list, each named. The files at the top of the data root that it does not list are the deployment's and change in
     * place: the IP ban and mute files an operator edits, the word files staff's commands rewrite, a world on its own's
     * logs, a conf kept there.
     *
     * @throws IOException for a data root whose files cannot be read
     */
    public static void dataRoot(Path root) throws IOException {
        // A data root other than the one assembled is refused, a deliberate deviation (design §2, D-data-root-manifest):
        // upstream boots on whatever its working directory holds (ServerConfiguration.java:86, PluginJarLoader.java:32).
        DataRootManifest m;
        try {
            m = DataRootManifest.read(root);
        } catch (IllegalArgumentException e) {
            throw new Refused(root + ": " + DataRootManifest.FILE + " " + e.getMessage());
        }
        String again = "; assemble it again with fastrsc.server.DataRootTool (docs/deploy.md)";
        if (m == null) {
            throw new Refused(root + ": no " + DataRootManifest.FILE + "; assemble the data root with fastrsc.server.DataRootTool"
                    + " (docs/deploy.md)");
        }
        if (!m.source().equals(DataRootManifest.SOURCE) || !m.jar().equals(DataRootManifest.JAR)) {
            throw new Refused(root + ": the data root is the reference's at " + m.source() + " (jar " + m.jar() + "), not at "
                    + DataRootManifest.SOURCE + " (jar " + DataRootManifest.JAR + "), which the corpora were recorded on" + again);
        }
        java.util.List<String> differences;
        try {
            differences = m.differences(root);
        } catch (java.io.UncheckedIOException e) {
            throw e.getCause();
        }
        if (!differences.isEmpty()) {
            String named = String.join(", ", differences.subList(0, Math.min(NAMED, differences.size())));
            int more = differences.size() - NAMED;
            throw new Refused(root + ": the data root differs from its manifest: " + named + (more > 0 ? ", and " + more + " more" : "")
                    + again);
        }
    }
}

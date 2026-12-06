package fastrsc.launcher;

import java.util.List;
import openrsc.botlink.BotLink;

/**
 * The headless {@code tunnel} for a local run over {@code wss://} (docs/launcher.md §14): its links take any
 * certificate, a local server's self-signed one, and offer zstd even to this machine; it never updates. A test's, never in
 * the jar.
 *
 * <pre>
 * java -cp &lt;the launcher's test runtime classpath&gt; fastrsc.launcher.TrustingTunnel --site &lt;url&gt; --home &lt;dir&gt;
 * </pre>
 */
final class TrustingTunnel {

    private TrustingTunnel() {}

    public static void main(String[] args) throws Exception {
        System.setProperty("java.awt.headless", "true");
        Main.Options o = Main.options(args);
        Places places = Places.current(o.home());
        MachineToken token = MachineToken.load(MachineToken.file(System.getenv(), places.folders()));
        BotLink.Options links = Tunnel.linkOptions().trustAnyCertificate(true).compression(BotLink.Compression.ON);
        System.exit(new Headless(new SiteApi(o.site(), o.release()), places, o.trusted(), token, MachineLabel.of(true), Main.VERSION, links,
                java.util.OptionalInt::empty).run("tunnel", List.of("--no-update")));
    }
}

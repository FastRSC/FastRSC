package fastrsc.launcher;

import java.io.IOException;
import java.net.URI;
import java.time.Duration;
import java.util.function.Consumer;

/**
 * The launcher's sign-in (docs/launcher.md §4.3): a device code (RFC 8628). The launcher asks the website for one, shows
 * its user code and the website's {@code /link} page, where the user types that code and approves, and polls until the approval gives it its session's token. No address carries the code, so no approval is a click
 * alone.
 */
public final class SignIn {

    private SignIn() {}

    /** The sign-in refused on the website: nothing to say, the launcher is just not signed in. */
    public static final class Denied extends IOException {
        Denied() {
            super("the sign-in was refused");
        }
    }

    /** The code lapsed, or the sign-in was not approved in time: a new code is the way on. */
    public static final class Lapsed extends IOException {
        Lapsed(String message) {
            super(message);
        }
    }

    /** A machine signed in: its token and its label. */
    public record Result(String token, String label) {}

    /** {@link #run} against the website at {@code site}, for a caller outside the launcher (its tests). */
    public static Result signIn(URI site, String label, Consumer<String> code, Consumer<URI> browser, Duration timeout)
            throws IOException {
        MachineStore.Machine m = run(new SiteApi(site, URI.create(Main.RELEASE)), label, code, browser, timeout);
        return new Result(m.token(), m.label());
    }

    /**
     * A sign-in with {@code site} for a machine called {@code label}: {@code code} is handed the user code to show, then
     * {@code browser} the page to type it on; the answer is the machine signed in, or a failure once the code lapses or
     * {@code timeout} passes ({@link Lapsed}), and {@link Denied} at once when the user refuses it.
     */
    static MachineStore.Machine run(SiteApi site, String label, Consumer<String> code, Consumer<URI> browser, Duration timeout)
            throws IOException {
        SiteApi.Device d = site.device(label);
        code.accept(d.userCode());
        browser.accept(site.at("/link"));
        long deadline = System.nanoTime() + Math.min(timeout.toNanos(), Duration.ofSeconds(d.expiresIn()).toNanos());
        long interval = Math.max(1, d.interval()) * 1000L;
        while (true) {
            try {
                Thread.sleep(interval);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("the sign-in was stopped", e);
            }
            try {
                return site.poll(d.deviceCode());
            } catch (SiteApi.Failed f) {
                switch (f.code) {
                    case "authorization_pending" -> {
                        // not approved yet
                    }
                    case "slow_down" -> interval += 5000;
                    case "expired_token" -> throw new Lapsed("the code lapsed: sign in again");
                    case "access_denied" -> throw new Denied();
                    default -> throw f;
                }
            }
            if (System.nanoTime() > deadline) {
                throw new Lapsed("the sign-in was not approved in time");
            }
        }
    }
}

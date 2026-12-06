package fastrsc.launcher;

import java.awt.Desktop;
import java.io.IOException;
import java.lang.ProcessBuilder.Redirect;
import java.net.URI;
import java.util.List;
import java.util.concurrent.TimeUnit;
import javax.swing.SwingUtilities;

/**
 * A page in the browser or a folder in the file manager. On Linux {@code xdg-open} first, which inside the Flatpak is
 * flatpak-xdg-utils' portal helper, then Java's {@link Desktop}; elsewhere {@link Desktop} first, then the system's
 * opener. Never on Swing's thread: an opener may take seconds.
 */
final class Opener {

    /** A command started, its output thrown away. */
    interface Starter {
        Process start(List<String> command) throws IOException;
    }

    /** Java's {@link Desktop#browse}: an {@link UnsupportedOperationException} where there is none. */
    interface Browser {
        void browse(URI uri) throws IOException;
    }

    /** How long {@code xdg-open} is waited for; one still running then is an opener in the foreground, taken as opened. */
    static final long WAIT_MS = 5_000;

    private final String os;
    private final Starter starter;
    private final Browser browser;

    Opener(String os, Starter starter, Browser browser) {
        this.os = os;
        this.starter = starter;
        this.browser = browser;
    }

    /** The system's: {@code os} as {@link Places#os} names it. */
    static Opener of(String os) {
        return new Opener(os, command -> {
            Process p = new ProcessBuilder(command).redirectOutput(Redirect.DISCARD).redirectError(Redirect.DISCARD).start();
            p.getOutputStream().close();
            return p;
        }, uri -> {
            if (!Desktop.isDesktopSupported() || !Desktop.getDesktop().isSupported(Desktop.Action.BROWSE)) {
                throw new UnsupportedOperationException("no desktop browse");
            }
            Desktop.getDesktop().browse(uri);
        });
    }

    /** {@code uri} opened: whether something took it. */
    boolean open(URI uri) {
        if (SwingUtilities.isEventDispatchThread()) {
            throw new IllegalStateException("an opener waited for on Swing's thread");
        }
        return switch (os) {
            case "windows" -> desktop(uri) || started(List.of("rundll32", "url.dll,FileProtocolHandler", uri.toString()));
            case "macos" -> desktop(uri) || started(List.of("open", uri.toString()));
            default -> xdgOpen(uri) || desktop(uri);
        };
    }

    /** {@code xdg-open} exited 0, or is still opening once {@link #WAIT_MS} is up. */
    private boolean xdgOpen(URI uri) {
        Process p;
        try {
            p = starter.start(List.of("xdg-open", uri.toString()));
        } catch (IOException e) {
            return false;
        }
        try {
            return !p.waitFor(WAIT_MS, TimeUnit.MILLISECONDS) || p.exitValue() == 0;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return true;
        }
    }

    private boolean desktop(URI uri) {
        try {
            browser.browse(uri);
            return true;
        } catch (IOException | UnsupportedOperationException e) {
            return false;
        }
    }

    private boolean started(List<String> command) {
        try {
            starter.start(command);
            return true;
        } catch (IOException e) {
            return false;
        }
    }
}

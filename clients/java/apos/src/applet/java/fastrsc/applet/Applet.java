package fastrsc.applet;

import java.awt.Dimension;
import java.awt.Image;
import java.awt.Panel;
import java.net.MalformedURLException;
import java.net.URL;
import java.util.Locale;

/**
 * {@code java.applet.Applet} as Java 8 to 25 had it, for the classes that extend or call it: Jagex's client in APOS's
 * {@code rsclassic.jar} and APOS's own. The package is gone from Java 26, so the build rewrites every reference to
 * {@code java.applet} in those classes to this package (the build's {@code RemapApplet}), and they run on any Java from
 * 8. What it does is the JDK's own, less the security manager's checks, which no Java from 24 has.
 */
public class Applet extends Panel {
    private static final long serialVersionUID = 1L;

    private transient AppletStub stub;

    public final void setStub(AppletStub stub) {
        this.stub = stub;
    }

    public boolean isActive() {
        return stub != null && stub.isActive();
    }

    public URL getDocumentBase() {
        return stub.getDocumentBase();
    }

    public URL getCodeBase() {
        return stub.getCodeBase();
    }

    public String getParameter(String name) {
        return stub.getParameter(name);
    }

    public AppletContext getAppletContext() {
        return stub.getAppletContext();
    }

    @SuppressWarnings("deprecation")
    @Override
    public void resize(int width, int height) {
        Dimension d = size();
        if (d.width != width || d.height != height) {
            super.resize(width, height);
            if (stub != null) {
                stub.appletResize(width, height);
            }
        }
    }

    @SuppressWarnings("deprecation")
    @Override
    public void resize(Dimension d) {
        resize(d.width, d.height);
    }

    @Override
    public boolean isValidateRoot() {
        return true;
    }

    public void showStatus(String msg) {
        getAppletContext().showStatus(msg);
    }

    public Image getImage(URL url) {
        return getAppletContext().getImage(url);
    }

    public Image getImage(URL url, String name) {
        try {
            return getImage(new URL(url, name));
        } catch (MalformedURLException e) {
            return null;
        }
    }

    public AudioClip getAudioClip(URL url) {
        return getAppletContext().getAudioClip(url);
    }

    public AudioClip getAudioClip(URL url, String name) {
        try {
            return getAudioClip(new URL(url, name));
        } catch (MalformedURLException e) {
            return null;
        }
    }

    public void play(URL url) {
        AudioClip clip = getAudioClip(url);
        if (clip != null) {
            clip.play();
        }
    }

    public void play(URL url, String name) {
        AudioClip clip = getAudioClip(url, name);
        if (clip != null) {
            clip.play();
        }
    }

    public String getAppletInfo() {
        return null;
    }

    @Override
    public Locale getLocale() {
        Locale locale = super.getLocale();
        return locale == null ? Locale.getDefault() : locale;
    }

    public String[][] getParameterInfo() {
        return null;
    }

    public void init() {}

    public void start() {}

    public void stop() {}

    public void destroy() {}
}

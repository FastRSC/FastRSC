package fastrsc.applet;

import java.net.URL;

/** {@code java.applet.AppletStub} as Java 8 to 25 had it ({@link Applet}). */
public interface AppletStub {
    boolean isActive();

    URL getDocumentBase();

    URL getCodeBase();

    String getParameter(String name);

    AppletContext getAppletContext();

    void appletResize(int width, int height);
}

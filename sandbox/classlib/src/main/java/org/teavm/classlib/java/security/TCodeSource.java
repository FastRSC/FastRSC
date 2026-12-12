package org.teavm.classlib.java.security;

import java.net.URL;

/** {@code java.security.CodeSource}: where code came from. */
public class TCodeSource {
    private final URL location;

    public TCodeSource(URL location) {
        this.location = location;
    }

    public final URL getLocation() {
        return location;
    }
}

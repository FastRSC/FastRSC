package org.teavm.classlib.java.security;

/** {@code java.security.ProtectionDomain}: its code source, which may be none. */
public class TProtectionDomain {
    private final TCodeSource codeSource;

    public TProtectionDomain(TCodeSource codeSource) {
        this.codeSource = codeSource;
    }

    public final TCodeSource getCodeSource() {
        return codeSource;
    }
}

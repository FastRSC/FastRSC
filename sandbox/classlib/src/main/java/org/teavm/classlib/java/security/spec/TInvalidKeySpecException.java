// Added for fastrsc's WebAssembly world: RSA keys read from DER, the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.security.spec;

public class TInvalidKeySpecException extends org.teavm.classlib.java.security.TGeneralSecurityException {
    public TInvalidKeySpecException(String message) {
        super(message);
    }
}

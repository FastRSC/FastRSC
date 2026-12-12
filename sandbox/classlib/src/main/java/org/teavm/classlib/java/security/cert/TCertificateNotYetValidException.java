// Added for fastrsc's WebAssembly world: a type fastrsc catches, so the catch compiles.
package org.teavm.classlib.java.security.cert;

public class TCertificateNotYetValidException extends TCertificateException {
    public TCertificateNotYetValidException(String m) {
        super(m);
    }
}

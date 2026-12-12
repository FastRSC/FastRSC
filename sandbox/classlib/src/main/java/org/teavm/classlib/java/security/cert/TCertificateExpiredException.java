// Added for fastrsc's WebAssembly world: a type fastrsc catches, so the catch compiles.
package org.teavm.classlib.java.security.cert;

public class TCertificateExpiredException extends TCertificateException {
    public TCertificateExpiredException(String m) {
        super(m);
    }
}

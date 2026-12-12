// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
// No TLS in the browser sandbox: there is no X.509 parser.
package org.teavm.classlib.java.security.cert;

public final class TCertificateFactory {
    private TCertificateFactory() {
    }

    public static TCertificateFactory getInstance(String type) throws TCertificateException {
        throw new TCertificateException("no certificates in the browser sandbox");
    }

    public java.util.Collection<? extends TCertificate> generateCertificates(java.io.InputStream in) throws TCertificateException {
        throw new TCertificateException("no certificates in the browser sandbox");
    }
}

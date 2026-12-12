// Added for fastrsc's WebAssembly world: RSA keys read from DER, the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.security.spec;

public class TPKCS8EncodedKeySpec implements TKeySpec {
    final byte[] encoded;

    public TPKCS8EncodedKeySpec(byte[] encoded) {
        this.encoded = encoded.clone();
    }

    public byte[] getEncoded() {
        return encoded.clone();
    }
}

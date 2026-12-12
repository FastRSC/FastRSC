// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.javax.crypto.spec;

public class TSecretKeySpec implements org.teavm.classlib.java.security.TKey {
    final byte[] key;
    private final String algorithm;

    public TSecretKeySpec(byte[] key, String algorithm) {
        this.key = key.clone();
        this.algorithm = algorithm;
    }

    @Override
    public String getAlgorithm() {
        return algorithm;
    }

    public byte[] getEncoded() {
        return key.clone();
    }
}

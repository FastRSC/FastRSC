// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
// HMAC (RFC 2104) over the sandbox's MessageDigest.
package org.teavm.classlib.javax.crypto;

import org.teavm.classlib.java.security.TKey;
import org.teavm.classlib.java.security.TMessageDigest;
import org.teavm.classlib.java.security.TNoSuchAlgorithmException;

public final class TMac {
    private final String digest;
    private final int block;
    private byte[] key;
    private final java.io.ByteArrayOutputStream data = new java.io.ByteArrayOutputStream();

    private TMac(String digest, int block) {
        this.digest = digest;
        this.block = block;
    }

    public static TMac getInstance(String algorithm) throws TNoSuchAlgorithmException {
        switch (algorithm) {
            case "HmacSHA256":
                return new TMac("SHA-256", 64);
            case "HmacSHA1":
                return new TMac("SHA-1", 64);
            case "HmacSHA512":
                return new TMac("SHA-512", 128);
            default:
                throw new TNoSuchAlgorithmException(algorithm);
        }
    }

    public void init(TKey k) {
        key = ((org.teavm.classlib.javax.crypto.spec.TSecretKeySpec) k).getEncoded();
        data.reset();
    }

    public void update(byte[] b) {
        data.write(b, 0, b.length);
    }

    public byte[] doFinal(byte[] b) {
        update(b);
        return doFinal();
    }

    public byte[] doFinal() {
        try {
            byte[] k = key;
            if (k.length > block) {
                k = TMessageDigest.getInstance(digest).digest(k);
            }
            byte[] ipad = new byte[block];
            byte[] opad = new byte[block];
            for (int i = 0; i < block; i++) {
                byte kb = i < k.length ? k[i] : 0;
                ipad[i] = (byte) (kb ^ 0x36);
                opad[i] = (byte) (kb ^ 0x5c);
            }
            TMessageDigest inner = TMessageDigest.getInstance(digest);
            inner.update(ipad);
            inner.update(data.toByteArray());
            byte[] ih = inner.digest();
            TMessageDigest outer = TMessageDigest.getInstance(digest);
            outer.update(opad);
            data.reset();
            return outer.digest(ih);
        } catch (TNoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}

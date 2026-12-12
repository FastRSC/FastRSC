// Added for fastrsc's WebAssembly world: RSA keys read from DER, the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.security;

import java.math.BigInteger;
import java.util.ArrayList;
import java.util.List;
import org.teavm.classlib.java.security.interfaces.TRSAPrivateCrtKey;
import org.teavm.classlib.java.security.interfaces.TRSAPublicKey;
import org.teavm.classlib.java.security.spec.TInvalidKeySpecException;
import org.teavm.classlib.java.security.spec.TKeySpec;
import org.teavm.classlib.java.security.spec.TPKCS8EncodedKeySpec;
import org.teavm.classlib.java.security.spec.TX509EncodedKeySpec;

public final class TKeyFactory {
    private TKeyFactory() {
    }

    public static TKeyFactory getInstance(String algorithm) throws TNoSuchAlgorithmException {
        if (!algorithm.equals("RSA")) {
            throw new TNoSuchAlgorithmException(algorithm + " KeyFactory not available");
        }
        return new TKeyFactory();
    }

    public TPublicKey generatePublic(TKeySpec spec) throws TInvalidKeySpecException {
        if (!(spec instanceof TX509EncodedKeySpec x)) {
            throw new TInvalidKeySpecException("only X.509 RSA public keys");
        }
        // SubjectPublicKeyInfo: SEQUENCE { AlgorithmIdentifier, BIT STRING { RSAPublicKey } }.
        Der top = Der.read(x.getEncoded(), 0).children().get(1);
        byte[] bits = top.value();
        byte[] key = java.util.Arrays.copyOfRange(bits, 1, bits.length);
        List<Der> ints = Der.read(key, 0).children();
        BigInteger n = ints.get(0).integer();
        BigInteger e = ints.get(1).integer();
        return new TRSAPublicKey() {
            @Override
            public BigInteger getModulus() {
                return n;
            }

            @Override
            public BigInteger getPublicExponent() {
                return e;
            }
        };
    }

    public TPrivateKey generatePrivate(TKeySpec spec) throws TInvalidKeySpecException {
        if (!(spec instanceof TPKCS8EncodedKeySpec p)) {
            throw new TInvalidKeySpecException("only PKCS#8 RSA private keys");
        }
        // PrivateKeyInfo: SEQUENCE { version, AlgorithmIdentifier, OCTET STRING { RSAPrivateKey } }.
        byte[] inner = Der.read(p.getEncoded(), 0).children().get(2).value();
        List<Der> f = Der.read(inner, 0).children();
        BigInteger[] v = new BigInteger[9];
        for (int i = 0; i < 9; i++) {
            v[i] = f.get(i).integer();
        }
        return new TRSAPrivateCrtKey() {
            @Override
            public BigInteger getModulus() {
                return v[1];
            }

            @Override
            public BigInteger getPublicExponent() {
                return v[2];
            }

            @Override
            public BigInteger getPrivateExponent() {
                return v[3];
            }

            @Override
            public BigInteger getPrimeP() {
                return v[4];
            }

            @Override
            public BigInteger getPrimeQ() {
                return v[5];
            }

            @Override
            public BigInteger getPrimeExponentP() {
                return v[6];
            }

            @Override
            public BigInteger getPrimeExponentQ() {
                return v[7];
            }

            @Override
            public BigInteger getCrtCoefficient() {
                return v[8];
            }
        };
    }

    record Der(byte[] data, int tag, int start, int length, int end) {
        static Der read(byte[] d, int at) {
            int tag = d[at] & 0xFF;
            int len = d[at + 1] & 0xFF;
            int start = at + 2;
            if (len >= 0x80) {
                int n = len & 0x7F;
                len = 0;
                for (int i = 0; i < n; i++) {
                    len = (len << 8) | (d[start + i] & 0xFF);
                }
                start += n;
            }
            return new Der(d, tag, start, len, start + len);
        }

        List<Der> children() {
            List<Der> out = new ArrayList<>();
            for (int at = start; at < end;) {
                Der c = read(data, at);
                out.add(c);
                at = c.end;
            }
            return out;
        }

        byte[] value() {
            return java.util.Arrays.copyOfRange(data, start, end);
        }

        BigInteger integer() {
            return new BigInteger(value());
        }
    }
}

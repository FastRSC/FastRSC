// Added for fastrsc's WebAssembly world: RSA keys read from DER, the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.security.interfaces;

import java.math.BigInteger;

public interface TRSAPrivateCrtKey extends TRSAPrivateKey {
    BigInteger getPublicExponent();

    BigInteger getPrimeP();

    BigInteger getPrimeQ();

    BigInteger getPrimeExponentP();

    BigInteger getPrimeExponentQ();

    BigInteger getCrtCoefficient();
}

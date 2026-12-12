// Added for fastrsc's WebAssembly world: RSA keys read from DER, the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.security.interfaces;

import java.math.BigInteger;

public interface TRSAPrivateKey extends org.teavm.classlib.java.security.TPrivateKey, TRSAKey {
    BigInteger getPrivateExponent();
}

// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.security;

public class TInvalidParameterException extends IllegalArgumentException {
    public TInvalidParameterException() {
    }

    public TInvalidParameterException(String message) {
        super(message);
    }
}

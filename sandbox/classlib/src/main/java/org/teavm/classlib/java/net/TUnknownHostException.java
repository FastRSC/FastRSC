// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls; a browser has no JVM to manage.
package org.teavm.classlib.java.net;

public class TUnknownHostException extends java.io.IOException {
    public TUnknownHostException(String message) {
        super(message);
    }
}

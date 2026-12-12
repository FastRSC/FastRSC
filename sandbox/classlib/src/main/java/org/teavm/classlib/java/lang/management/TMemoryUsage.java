// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls; a browser has no JVM to manage.
package org.teavm.classlib.java.lang.management;

public class TMemoryUsage {
    public long getUsed() {
        return 0;
    }

    public long getCommitted() {
        return 0;
    }

    public long getMax() {
        return -1;
    }
}

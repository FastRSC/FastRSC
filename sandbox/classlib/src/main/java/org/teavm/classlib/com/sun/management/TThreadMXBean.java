// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls; a browser has no JVM to manage.
package org.teavm.classlib.com.sun.management;

public interface TThreadMXBean extends org.teavm.classlib.java.lang.management.TThreadMXBean {
    long getCurrentThreadAllocatedBytes();
}

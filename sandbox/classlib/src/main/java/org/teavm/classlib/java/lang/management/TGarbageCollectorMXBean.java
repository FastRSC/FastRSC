// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls; a browser has no JVM to manage.
package org.teavm.classlib.java.lang.management;

public interface TGarbageCollectorMXBean extends TPlatformManagedObject {
    String getName();

    long getCollectionCount();

    long getCollectionTime();
}

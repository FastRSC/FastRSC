// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
package org.teavm.classlib.java.util.concurrent;

public class TConcurrentSkipListMap<K, V> extends java.util.TreeMap<K, V> {
    public TConcurrentSkipListMap() {
    }

    public TConcurrentSkipListMap(java.util.Comparator<? super K> comparator) {
        super(comparator);
    }
}

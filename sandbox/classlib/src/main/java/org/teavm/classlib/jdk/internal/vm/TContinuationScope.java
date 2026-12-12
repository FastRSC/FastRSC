package org.teavm.classlib.jdk.internal.vm;

/** {@code jdk.internal.vm.ContinuationScope}: a name continuations are yielded by. */
public class TContinuationScope {
    final String name;

    public TContinuationScope(String name) {
        this.name = name;
    }
}
